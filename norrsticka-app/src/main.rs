mod backend;
mod flow;
mod sim;

use backend::{InstallError, InstallMode, InstallerBackend, Progress, StickKind, StickVersion};
use flow::{Dialog, Model, ViewState as FlowView};
use sim::SimulatedBackend;
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::env;
use std::rc::Rc;
use std::time::Duration;

slint::include_modules!();

pub fn version() -> &'static str {
    env!("NORR_VERSION")
}

fn stick_version_text(stick: &StickKind, english: bool) -> (String, String, bool) {
    match stick {
        StickKind::None => (
            "–".into(),
            if english {
                "No device selected".into()
            } else {
                "Ingen enhet vald".into()
            },
            true,
        ),
        StickKind::Empty => (
            "–".into(),
            if english {
                "No Norrsticka installed".into()
            } else {
                "Ingen Norrsticka installerad".into()
            },
            true,
        ),
        StickKind::Installed { version } => match version {
            StickVersion::Semver(v) => (v.clone(), String::new(), false),
            StickVersion::Legacy => (
                if english {
                    "r21 or older".into()
                } else {
                    "r21 eller äldre".into()
                },
                String::new(),
                false,
            ),
            StickVersion::Unknown => (
                "–".into(),
                if english {
                    "Version is unknown".into()
                } else {
                    "Versionen är okänd".into()
                },
                true,
            ),
        },
    }
}

fn error_text(error: &InstallError, english: bool) -> (String, String, String) {
    let (a, b) = match (error, english) {
        (InstallError::Busy, false) => (
            "Stickan används av ett annat program.",
            "Stäng programmet och försök igen.",
        ),
        (InstallError::Busy, true) => (
            "The stick is in use by another program.",
            "Close that program and try again.",
        ),
        (InstallError::Removed, false) => {
            ("Stickan kopplades bort.", "Anslut stickan och försök igen.")
        }
        (InstallError::Removed, true) => (
            "The stick was disconnected.",
            "Connect the stick and try again.",
        ),
        (InstallError::Permission, false) => (
            "Du saknar behörighet att skriva till stickan.",
            "Kontrollera behörigheterna och försök igen.",
        ),
        (InstallError::Permission, true) => (
            "You do not have permission to write to the stick.",
            "Check the permissions and try again.",
        ),
        (InstallError::WriteProtect, false) => (
            "Stickan är skrivskyddad.",
            "Ta bort skrivskyddet eller välj en annan sticka.",
        ),
        (InstallError::WriteProtect, true) => (
            "The stick is write-protected.",
            "Remove the write protection or choose another stick.",
        ),
        (InstallError::Failed | InstallError::FailedAfterWrite, false) => (
            "Installationen misslyckades.",
            "Uppdatera enhetslistan och försök igen.",
        ),
        (InstallError::Failed | InstallError::FailedAfterWrite, true) => (
            "The installation failed.",
            "Refresh the device list and try again.",
        ),
    };
    let prefix = if english { "Error: " } else { "Fel: " };
    (a.into(), b.into(), format!("{prefix}{a} {b}"))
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
    backend: SimulatedBackend,
    devices: Vec<backend::Device>,
}

impl App {
    fn new(screenshot: bool) -> Self {
        let mut backend = if screenshot {
            SimulatedBackend::screenshot_sticks()
        } else {
            SimulatedBackend::new()
        };
        let devices = backend.list_devices();
        Self {
            model: Model::default(),
            backend,
            devices,
        }
    }

    fn selected_device(&self) -> Option<&backend::Device> {
        let id = self.model.selected_id.as_ref()?;
        self.devices.iter().find(|d| &d.id == id)
    }

    fn apply(&self, ui: &AppWindow) {
        ui.set_app_version(version().into());
        ui.set_english(self.model.english);
        ui.set_view(view_to_ui(self.model.view));
        ui.set_dialog(dialog_to_ui(self.model.dialog));
        ui.set_progress(self.model.percent as i32);
        if let Some(dev) = self.selected_device() {
            ui.set_device_chosen(true);
            ui.set_device_name(dev.name.clone().into());
            ui.set_device_size(dev.size_label.clone().into());
        } else {
            ui.set_device_chosen(false);
            ui.set_device_name(SharedString::new());
            ui.set_device_size(SharedString::new());
        }
        let (ver, info, info_vis) = stick_version_text(&self.model.stick, self.model.english);
        ui.set_stick_version(ver.into());
        ui.set_stick_info(info.into());
        ui.set_stick_info_visible(info_vis);
        if let Some(err) = &self.model.error {
            let (a, b, acc) = error_text(err, self.model.english);
            ui.set_error_line1(a.into());
            ui.set_error_line2(b.into());
            ui.set_error_accessible(acc.into());
        }
        let from = match &self.model.stick {
            StickKind::Installed {
                version: StickVersion::Semver(v),
            } => v.clone(),
            StickKind::Installed {
                version: StickVersion::Legacy,
            } => {
                if self.model.english {
                    "r21 or older".into()
                } else {
                    "r21 eller äldre".into()
                }
            }
            _ => "–".into(),
        };
        let body = if self.model.english {
            format!("Version {from} will be updated to {}.", version())
        } else {
            format!("Version {from} uppdateras till {}.", version())
        };
        ui.set_update_body1(body.into());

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
            "00" => {}
            "01" => {
                self.model.select_device(
                    "sim-generic-64".into(),
                    StickKind::Installed {
                        version: StickVersion::Semver("1.0.0".into()),
                    },
                );
            }
            "02" => {
                self.model.select_device(
                    "sim-generic-64".into(),
                    StickKind::Installed {
                        version: StickVersion::Semver("1.0.0".into()),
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
                        version: StickVersion::Semver("1.0.0".into()),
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
                        version: StickVersion::Semver("1.0.0".into()),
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
                        version: StickVersion::Semver("1.0.0".into()),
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

fn parse_args() -> (Option<String>, Option<String>, bool) {
    let mut shot = None;
    let mut out = None;
    let mut english = false;
    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--screenshot" => shot = args.next(),
            "--out" => out = args.next(),
            "--lang" => {
                if args.next().as_deref() == Some("en") {
                    english = true;
                }
            }
            "--help" => {
                eprintln!("Norrsticka {}", version());
                eprintln!("  --screenshot 00..06 --out FILE [--lang en]");
                std::process::exit(0);
            }
            other => {
                eprintln!("unknown argument {other}");
                std::process::exit(2);
            }
        }
    }
    (shot, out, english)
}

fn main() {
    let (shot, out, english) = parse_args();
    let screenshot = shot.is_some();
    let ui = AppWindow::new().expect("window");
    let app = Rc::new(std::cell::RefCell::new(App::new(screenshot)));

    if let Some(state) = shot.as_deref() {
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
                let stick = app.backend.inspect(&dev.id);
                app.model.select_device(dev.id, stick);
            }
            app.apply(&ui);
            ui.invoke_focus_device();
        });
    }
    {
        let ui_weak = ui.as_weak();
        let app = app.clone();
        ui.on_refresh_list(move || {
            let ui = ui_weak.unwrap();
            let mut app = app.borrow_mut();
            app.devices = app.backend.list_devices();
            let still = app.model.selected_id.clone().and_then(|id| {
                if app.devices.iter().any(|d| d.id == id) {
                    let stick = app.backend.inspect(&id);
                    Some((id, stick))
                } else {
                    None
                }
            });
            app.model.refresh(still);
            app.apply(&ui);
        });
    }
    {
        let ui_weak = ui.as_weak();
        let app = app.clone();
        ui.on_install_clicked(move || {
            let ui = ui_weak.unwrap();
            let mut app = app.borrow_mut();
            if let Some(id) = app.model.selected_id.clone() {
                let stick = app.backend.inspect(&id);
                app.model.stick = stick;
            }
            app.model.click_install();
            app.apply(&ui);
            if app.model.dialog != Dialog::None {
                ui.invoke_open_dialog_focus();
            }
        });
    }
    {
        let ui_weak = ui.as_weak();
        let app = app.clone();
        ui.on_toggle_language(move || {
            let ui = ui_weak.unwrap();
            let mut app = app.borrow_mut();
            app.model.toggle_language();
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

    let start_install = {
        let ui_weak = ui.as_weak();
        let app = app.clone();
        move |mode: InstallMode| {
            let ui = ui_weak.unwrap();
            let mut app = app.borrow_mut();
            let Some(id) = app.model.selected_id.clone() else {
                return;
            };
            if app.devices.iter().all(|d| d.id != id) {
                app.model.device_removed();
                app.apply(&ui);
                return;
            }
            match app.backend.start_install(&id, mode) {
                Ok(()) => {
                    app.apply(&ui);
                    ui.invoke_focus_status();
                }
                Err(err) => {
                    app.model.apply_progress(
                        Progress::Failed {
                            error: err,
                            wrote: false,
                        },
                        version(),
                    );
                    app.apply(&ui);
                }
            }
        }
    };
    {
        let start_install = start_install.clone();
        let ui_weak = ui.as_weak();
        let app = app.clone();
        ui.on_keep_files(move || {
            let ui = ui_weak.unwrap();
            let mode = app.borrow_mut().model.confirm_keep();
            app.borrow().apply(&ui);
            if let Some(mode) = mode {
                start_install(mode);
            }
        });
    }
    {
        let start_install = start_install.clone();
        let ui_weak = ui.as_weak();
        let app = app.clone();
        ui.on_erase_install(move || {
            let ui = ui_weak.unwrap();
            let mode = app.borrow_mut().model.confirm_erase();
            app.borrow().apply(&ui);
            if let Some(mode) = mode {
                start_install(mode);
            }
        });
    }

    let timer = slint::Timer::default();
    if !screenshot {
        let ui_weak = ui.as_weak();
        let app = app.clone();
        timer.start(
            slint::TimerMode::Repeated,
            Duration::from_millis(80),
            move || {
                let Some(ui) = ui_weak.upgrade() else { return };
                let mut app = app.borrow_mut();
                if app.model.view != FlowView::Installing {
                    return;
                }
                let progress = app.backend.poll_progress();
                app.model.apply_progress(progress, version());
                app.apply(&ui);
            },
        );
    }

    if let (Some(_), Some(path)) = (shot, out) {
        ui.show().expect("show");
        ui.window().set_size(slint::LogicalSize::new(440.0, 432.0));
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
    ui.window().set_size(slint::LogicalSize::new(440.0, 432.0));
    ui.run().expect("run");
}

#[cfg(test)]
mod tests {
    #[test]
    fn version_comes_from_cargo_package() {
        assert_eq!(super::version(), env!("CARGO_PKG_VERSION"));
        assert_eq!(super::version(), "1.0.1");
    }
}
