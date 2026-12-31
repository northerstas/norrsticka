#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use norrsticka::backend::{InstallError, InstallerBackend, Progress, StickKind};
use norrsticka::flow::{Dialog, Model, ViewState as FlowView};
use norrsticka::real::RealBackend;
use norrsticka::session;
use norrsticka::sim::SimulatedBackend;
use norrsticka::{cli, helper, hotplug, logfile, messages, payload, settings};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::env;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

slint::include_modules!();

pub fn version() -> &'static str {
    norrsticka::display_version()
}

fn view_to_ui(view: FlowView) -> crate::ViewState {
    match view {
        FlowView::Idle => crate::ViewState::Idle,
        FlowView::Selected => crate::ViewState::Selected,
        FlowView::Installing => crate::ViewState::Installing,
        FlowView::Done => crate::ViewState::Done,
        FlowView::Error => crate::ViewState::Error,
    }
}

fn dialog_to_ui(dialog: Dialog) -> crate::DialogKind {
    match dialog {
        Dialog::None => crate::DialogKind::None,
        Dialog::Update => crate::DialogKind::Update,
        Dialog::Erase => crate::DialogKind::Erase,
    }
}

struct App {
    model: Model,
    backend: Box<dyn InstallerBackend>,
    devices: Vec<norrsticka::backend::Device>,
}

impl App {
    fn new(simulate: bool) -> Self {
        let mut backend: Box<dyn InstallerBackend> = if simulate {
            Box::new(SimulatedBackend::new())
        } else {
            Box::new(RealBackend::new(false))
        };
        let mut model = Model::default();
        model.english = settings::load_english();
        let mut devices = Vec::new();
        session::refresh_devices(&mut model, backend.as_mut(), &mut devices);
        Self {
            model,
            backend,
            devices,
        }
    }

    fn screenshot(kind: &str) -> Self {
        let mut backend: Box<dyn InstallerBackend> = if kind == "none" {
            Box::new(SimulatedBackend::empty())
        } else {
            Box::new(SimulatedBackend::screenshot_sticks())
        };
        let mut model = Model::default();
        let mut devices = Vec::new();
        session::refresh_devices(&mut model, backend.as_mut(), &mut devices);
        Self {
            model,
            backend,
            devices,
        }
    }

    fn selected_device(&self) -> Option<&norrsticka::backend::Device> {
        let id = self.model.selected_id.as_ref()?;
        self.devices.iter().find(|d| &d.id == id)
    }

    fn apply(&self, ui: &AppWindow) {
        ui.set_app_version(norrsticka::version().into());
        ui.set_display_version(version().into());
        ui.set_about_text(format!("Norrsticka {} {}", version(), norrsticka::commit()).into());
        ui.set_english(self.model.english);
        ui.set_view(view_to_ui(self.model.view));
        ui.set_dialog(dialog_to_ui(self.model.dialog));
        ui.set_progress(self.model.percent as i32);
        ui.set_gpt(self.model.gpt);
        ui.set_table_locked(self.model.table_locked);
        if let Some(dev) = self.selected_device() {
            ui.set_device_chosen(true);
            let table = if self.model.gpt { "GPT" } else { "MBR" };
            let shown = if self.model.dialog == Dialog::Erase {
                if dev.name.contains(&dev.size_label) {
                    format!("{} · {table}", dev.name)
                } else {
                    format!("{} · {} · {table}", dev.name, dev.size_label)
                }
            } else {
                dev.name.clone()
            };
            ui.set_device_name(shown.into());
            ui.set_device_size(dev.size_label.clone().into());
        } else {
            ui.set_device_chosen(false);
            ui.set_device_name(SharedString::new());
            ui.set_device_size(SharedString::new());
        }
        let (ver, info, info_vis) = messages::stick_version_text(&self.model.stick, self.model.english);
        ui.set_stick_version(ver.into());
        ui.set_stick_info(info.into());
        ui.set_stick_info_visible(info_vis);
        if let Some(err) = &self.model.error {
            let (a, b, acc) = messages::error_text(err, self.model.english);
            ui.set_error_line1(a.into());
            ui.set_error_line2(b.into());
            ui.set_error_accessible(acc.into());
        }
        ui.set_update_body1(
            messages::update_confirm_text(&self.model.stick, version(), self.model.english).into(),
        );

        let names: Vec<SharedString> = self.devices.iter().map(|d| d.name.clone().into()).collect();
        let sizes: Vec<SharedString> = self
            .devices
            .iter()
            .map(|d| d.size_label.clone().into())
            .collect();
        ui.set_device_names(ModelRc::new(VecModel::from(names)));
        ui.set_device_sizes(ModelRc::new(VecModel::from(sizes)));
    }

    fn apply_screenshot_state(&mut self, state: &str, english: bool) {
        self.model.english = english;
        match state {
            "00" | "none" => {
                self.model = Model {
                    english,
                    ..Model::default()
                };
                if state == "none" {
                    self.devices.clear();
                }
            }
            "auto" => {
                session::refresh_devices(&mut self.model, self.backend.as_mut(), &mut self.devices);
            }
            "radio" => {
                self.model
                    .select_device("sim-new-32".into(), StickKind::Empty);
            }
            "locked" => {
                self.model.select_device_table(
                    "sim-generic-64".into(),
                    StickKind::Installed {
                        version: norrsticka::backend::StickVersion::Semver("1.0.0".into()),
                    },
                    false,
                );
            }
            "erase-gpt" => {
                self.model
                    .select_device("sim-new-32".into(), StickKind::Empty);
                self.model.set_gpt(true);
                self.model.click_install();
            }
            "01" => {
                self.model.select_device(
                    "sim-generic-64".into(),
                    StickKind::Installed {
                        version: norrsticka::backend::StickVersion::Semver("1.0.0".into()),
                    },
                );
            }
            "02" => {
                self.model.select_device(
                    "sim-generic-64".into(),
                    StickKind::Installed {
                        version: norrsticka::backend::StickVersion::Semver("1.0.0".into()),
                    },
                );
                self.model.click_install();
            }
            "03" => {
                self.model
                    .select_device("sim-generic-64".into(), StickKind::Empty);
                self.model.click_install();
            }
            "04" => {
                self.model.select_device(
                    "sim-generic-64".into(),
                    StickKind::Installed {
                        version: norrsticka::backend::StickVersion::Semver("1.0.0".into()),
                    },
                );
                self.model.click_install();
                self.model.confirm_keep();
                self.model.apply_progress(
                    Progress::Running {
                        percent: 64,
                        wrote: true,
                    },
                    version(),
                );
            }
            "05" => {
                self.model.select_device(
                    "sim-generic-64".into(),
                    StickKind::Installed {
                        version: norrsticka::backend::StickVersion::Semver("1.0.0".into()),
                    },
                );
                self.model.click_install();
                self.model.confirm_keep();
                self.model.apply_progress(Progress::Done, version());
            }
            "06" => {
                self.model.select_device(
                    "sim-generic-64".into(),
                    StickKind::Installed {
                        version: norrsticka::backend::StickVersion::Semver("1.0.0".into()),
                    },
                );
                self.model.click_install();
                self.model.confirm_keep();
                self.model.apply_progress(
                    Progress::Failed {
                        error: InstallError::Busy,
                        wrote: false,
                    },
                    version(),
                );
            }
            other => panic!("unknown screenshot state {other}"),
        }
    }
}

fn save_png(path: &str, buf: &slint::SharedPixelBuffer<slint::Rgba8Pixel>) {
    let file = std::fs::File::create(path).expect("create screenshot");
    let mut encoder = png::Encoder::new(file, buf.width(), buf.height());
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().expect("png header");
    writer.write_image_data(buf.as_bytes()).expect("png pixels");
}

fn parse_gui_args() -> (Option<String>, Option<String>, bool, bool) {
    let mut shot = None;
    let mut out = None;
    let mut english = false;
    let mut simulate = false;
    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--screenshot" => shot = args.next(),
            "--out" => out = args.next(),
            "--simulate" => simulate = true,
            "--lang" => {
                if args.next().as_deref() == Some("en") {
                    english = true;
                }
            }
            "--help" => {
                eprintln!("Norrsticka {}", version());
                eprintln!("  --screenshot 00..06|none|auto|radio|locked|erase-gpt --out FILE [--lang en]");
                eprintln!("  list | install DEVICE | update DEVICE");
                std::process::exit(0);
            }
            other => {
                eprintln!("unknown argument {other}");
                std::process::exit(2);
            }
        }
    }
    (shot, out, english, simulate)
}

#[cfg(windows)]
fn attach_parent_console() {
    unsafe {
        windows_sys::Win32::System::Console::AttachConsole(0xFFFF_FFFF);
    }
}

fn main() {
    let raw: Vec<String> = env::args().skip(1).collect();
    if raw.first().map(|s| s.as_str()) == Some("--helper") {
        std::process::exit(helper::run(&raw[1..]));
    }
    if raw.iter().any(|a| a == "list" || a == "install" || a == "update")
        && !raw.iter().any(|a| a == "--screenshot")
    {
        #[cfg(windows)]
        attach_parent_console();
        std::process::exit(cli::run(&raw));
    }

    if payload::check_embedded().is_err() {
        logfile::write("embedded payload hash check failed");
        eprintln!("embedded payload hash check failed");
        std::process::exit(1);
    }

    let (shot, out, english_flag, simulate_flag) = parse_gui_args();
    let screenshot = shot.is_some();
    let simulate = screenshot || simulate_flag;
    slint::BackendSelector::new()
        .backend_name("winit".into())
        .renderer_name("femtovg".into())
        .select()
        .expect("femtovg renderer");
    let ui = AppWindow::new().expect("window");
    logfile::write(&format!(
        "start version={} commit={} renderer=femtovg",
        version(),
        norrsticka::commit()
    ));
    let app = Rc::new(std::cell::RefCell::new(if screenshot {
        App::screenshot(shot.as_deref().unwrap_or("00"))
    } else {
        App::new(simulate)
    }));

    if english_flag {
        app.borrow_mut().model.english = true;
    }
    if let Some(state) = shot.as_deref() {
        let english = english_flag || app.borrow().model.english;
        app.borrow_mut().apply_screenshot_state(state, english);
    }
    app.borrow().apply(&ui);
    if screenshot {
        if matches!(app.borrow().model.dialog, Dialog::Update | Dialog::Erase) {
            ui.invoke_open_dialog_focus();
        } else if app.borrow().model.view == FlowView::Installing {
            ui.invoke_focus_status();
        } else {
            ui.invoke_focus_device();
        }
    } else {
        ui.invoke_focus_device();
    }

    {
        let ui_weak = ui.as_weak();
        let app = app.clone();
        ui.on_select_device(move |index| {
            let ui = ui_weak.unwrap();
            let mut app = app.borrow_mut();
            if let Some(dev) = app.devices.get(index as usize).cloned() {
                let App { model, backend, .. } = &mut *app;
                session::select_device(model, backend.as_mut(), &dev.id);
            }
            app.apply(&ui);
            ui.invoke_focus_device();
        });
    }
    {
        let ui_weak = ui.as_weak();
        let app = app.clone();
        ui.on_install_clicked(move || {
            let ui = ui_weak.unwrap();
            let mut app = app.borrow_mut();
            let App { model, backend, .. } = &mut *app;
            session::click_install(model, backend.as_mut());
            app.apply(&ui);
            if app.model.dialog != Dialog::None {
                ui.invoke_open_dialog_focus();
            }
        });
    }
    {
        let ui_weak = ui.as_weak();
        let app = app.clone();
        ui.on_set_gpt(move |gpt| {
            let ui = ui_weak.unwrap();
            let mut app = app.borrow_mut();
            app.model.set_gpt(gpt);
            app.apply(&ui);
        });
    }
    {
        let ui_weak = ui.as_weak();
        let app = app.clone();
        ui.on_toggle_language(move || {
            let ui = ui_weak.unwrap();
            let mut app = app.borrow_mut();
            app.model.toggle_language();
            settings::save_english(app.model.english);
            app.apply(&ui);
        });
    }
    {
        let ui_weak = ui.as_weak();
        let app = app.clone();
        ui.on_cancel_dialog(move || {
            let ui = ui_weak.unwrap();
            let mut app = app.borrow_mut();
            app.model.cancel_dialog();
            app.apply(&ui);
            ui.invoke_focus_install();
        });
    }
    {
        let ui_weak = ui.as_weak();
        let app = app.clone();
        ui.on_start_over(move || {
            let ui = ui_weak.unwrap();
            let mut app = app.borrow_mut();
            app.model.request_erase_from_update();
            app.apply(&ui);
            ui.invoke_open_dialog_focus();
        });
    }

    {
        let ui_weak = ui.as_weak();
        let app = app.clone();
        ui.on_keep_files(move || {
            let ui = ui_weak.unwrap();
            let mut app = app.borrow_mut();
            let devices = app.devices.clone();
            let App { model, backend, .. } = &mut *app;
            let _ = session::keep_files(model, backend.as_mut(), &devices);
            app.apply(&ui);
            if app.model.view == FlowView::Installing {
                ui.invoke_focus_status();
            }
        });
    }
    {
        let ui_weak = ui.as_weak();
        let app = app.clone();
        ui.on_erase_install(move || {
            let ui = ui_weak.unwrap();
            let mut app = app.borrow_mut();
            let devices = app.devices.clone();
            let App { model, backend, .. } = &mut *app;
            let _ = session::erase_install(model, backend.as_mut(), &devices);
            app.apply(&ui);
            if app.model.view == FlowView::Installing {
                ui.invoke_focus_status();
            }
        });
    }

    let hotplug = if screenshot {
        Arc::new(AtomicBool::new(false))
    } else {
        hotplug::start()
    };
    let timer = slint::Timer::default();
    if !screenshot {
        let ui_weak = ui.as_weak();
        let app = app.clone();
        let mut pending: Option<Instant> = None;
        timer.start(
            slint::TimerMode::Repeated,
            Duration::from_millis(80),
            move || {
                let Some(ui) = ui_weak.upgrade() else { return };
                let mut app = app.borrow_mut();
                if hotplug.swap(false, Ordering::SeqCst) {
                    pending = Some(Instant::now());
                }
                if let Some(at) = pending {
                    if at.elapsed() >= Duration::from_millis(400) {
                        pending = None;
                        let App {
                            model,
                            backend,
                            devices,
                        } = &mut *app;
                        session::refresh_devices(model, backend.as_mut(), devices);
                        app.apply(&ui);
                    }
                }
                if app.model.view != FlowView::Installing {
                    return;
                }
                if let Some(id) = app.model.selected_id.clone() {
                    let still = app.backend.list_devices();
                    if still.iter().all(|d| d.id != id) {
                        logfile::write("device disappeared during write");
                        app.model.device_removed();
                        app.devices = still;
                        app.apply(&ui);
                        return;
                    }
                }
                let progress = app.backend.poll_progress();
                app.model.apply_progress(progress, norrsticka::version());
                app.apply(&ui);
            },
        );
    }

    if let (Some(_), Some(path)) = (shot, out) {
        ui.show().expect("show");
        ui.window().set_size(slint::LogicalSize::new(440.0, 464.0));
        let ui_weak = ui.as_weak();
        slint::Timer::single_shot(Duration::from_millis(250), move || {
            let ui = ui_weak.unwrap();
            let buf = ui.window().take_snapshot().expect("snapshot");
            save_png(&path, &buf);
            slint::quit_event_loop().ok();
        });
        ui.run().expect("run");
        return;
    }

    ui.show().expect("show");
    ui.window().set_size(slint::LogicalSize::new(440.0, 464.0));
    ui.run().expect("run");
}

#[cfg(test)]
mod tests {
    #[test]
    fn version_comes_from_cargo_package() {
        assert_eq!(norrsticka::version(), env!("CARGO_PKG_VERSION"));
        assert_eq!(norrsticka::version(), "2.0.0");
        assert!(super::version() == "2.0.0" || super::version() == "2.0.0-dev");
    }
}
