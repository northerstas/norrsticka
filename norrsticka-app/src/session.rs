//! GUI actions that the window and the tests share.

use crate::backend::{Device, InstallError, InstallMode, InstallerBackend};
use crate::flow::{Dialog, Model, ViewState};
use crate::logfile;
use crate::messages::error_text;

pub fn refresh_devices(
    model: &mut Model,
    backend: &mut dyn InstallerBackend,
    devices: &mut Vec<Device>,
) {
    *devices = backend.list_devices();
    let selected = model.selected_id.clone();
    if model.view == ViewState::Installing {
        if let Some(id) = selected {
            if devices.iter().all(|d| d.id != id) {
                logfile::write("selected device disappeared during write");
                model.device_removed();
            }
        }
        return;
    }
    if let Some(id) = selected {
        if devices.iter().any(|d| d.id == id) {
            match backend.inspect(&id) {
                Ok(stick) => {
                    let gpt = backend.table_gpt(&id);
                    model.refresh_table(Some((id, stick, gpt)));
                }
                Err(err) => {
                    show_error(model, &err);
                    model.inspect_failed(err);
                }
            }
            return;
        }
        logfile::write("selected device disappeared");
        if model.dialog != Dialog::None {
            model.device_removed();
        } else {
            model.refresh(None);
        }
    }
    if devices.len() == 1 {
        select_device(model, backend, &devices[0].id);
    }
}

pub fn select_device(model: &mut Model, backend: &mut dyn InstallerBackend, id: &str) {
    match backend.inspect(id) {
        Ok(stick) => {
            let gpt = backend.table_gpt(id);
            model.select_device_table(id.to_string(), stick, gpt);
        }
        Err(err) => {
            show_error(model, &err);
            model.inspect_failed(err);
        }
    }
}

pub fn click_install(model: &mut Model, backend: &mut dyn InstallerBackend) {
    if let Some(id) = model.selected_id.clone() {
        match backend.inspect(&id) {
            Ok(stick) => model.stick = stick,
            Err(err) => {
                show_error(model, &err);
                model.inspect_failed(err);
                return;
            }
        }
    } else {
        logfile::write("install clicked with no device selected");
        return;
    }
    model.click_install();
}

pub fn erase_install(
    model: &mut Model,
    backend: &mut dyn InstallerBackend,
    devices: &[Device],
) -> Result<(), InstallError> {
    let Some(mode) = model.confirm_erase() else {
        let err = InstallError::Failed;
        logfile::write("erase confirm did nothing: dialog was not the erase dialog");
        show_error(model, &err);
        model.apply_progress(
            crate::backend::Progress::Failed {
                error: err.clone(),
                wrote: false,
            },
            crate::version(),
        );
        // apply_progress only changes an installing view. Force the error view.
        model.view = ViewState::Error;
        model.error = Some(err.clone());
        return Err(err);
    };
    start_install(model, backend, devices, mode)
}

pub fn keep_files(
    model: &mut Model,
    backend: &mut dyn InstallerBackend,
    devices: &[Device],
) -> Result<(), InstallError> {
    let Some(mode) = model.confirm_keep() else {
        let err = InstallError::Failed;
        logfile::write("keep-files confirm did nothing");
        model.view = ViewState::Error;
        model.error = Some(err.clone());
        show_error(model, &err);
        return Err(err);
    };
    start_install(model, backend, devices, mode)
}

pub fn start_install(
    model: &mut Model,
    backend: &mut dyn InstallerBackend,
    devices: &[Device],
    mode: InstallMode,
) -> Result<(), InstallError> {
    let Some(id) = model.selected_id.clone() else {
        let err = InstallError::Removed;
        logfile::write("install start with no selected device");
        model.view = ViewState::Error;
        model.dialog = Dialog::None;
        model.error = Some(err.clone());
        show_error(model, &err);
        return Err(err);
    };
    if devices.iter().all(|d| d.id != id) {
        logfile::write("install start: selected device is gone");
        model.device_removed();
        show_error(model, &InstallError::Removed);
        return Err(InstallError::Removed);
    }
    match backend.start_install(&id, mode, model.gpt) {
        Ok(()) => Ok(()),
        Err(err) => {
            show_error(model, &err);
            model.apply_progress(
                crate::backend::Progress::Failed {
                    error: err.clone(),
                    wrote: false,
                },
                crate::version(),
            );
            Err(err)
        }
    }
}

fn show_error(model: &Model, err: &InstallError) {
    let (a, b, _) = error_text(err, model.english);
    logfile::write(&format!("{err:?}: {a} {b}"));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::{Progress, StickKind};
    use crate::sim::SimulatedBackend;

    fn one_empty() -> SimulatedBackend {
        SimulatedBackend::one_empty_stick()
    }

    #[test]
    fn erase_action_reaches_the_backend() {
        let mut backend = one_empty();
        let mut model = Model::default();
        let mut devices = Vec::new();
        refresh_devices(&mut model, &mut backend, &mut devices);
        assert_eq!(devices.len(), 1);
        assert_eq!(model.selected_id.as_deref(), Some("sim-new-32"));
        click_install(&mut model, &mut backend);
        assert_eq!(model.dialog, Dialog::Erase);
        erase_install(&mut model, &mut backend, &devices).expect("erase should start");
        assert_eq!(model.view, ViewState::Installing);
        assert_eq!(backend.last_mode(), Some(InstallMode::Erase));
        match backend.poll_progress() {
            Progress::Running { .. } | Progress::Done => {}
            other => panic!("backend was not started: {other:?}"),
        }
    }

    #[test]
    fn missing_device_during_erase_is_an_error() {
        let mut backend = one_empty();
        let mut model = Model::default();
        let mut devices = Vec::new();
        refresh_devices(&mut model, &mut backend, &mut devices);
        click_install(&mut model, &mut backend);
        backend.remove_all();
        devices.clear();
        let err = erase_install(&mut model, &mut backend, &devices).unwrap_err();
        assert_eq!(err, InstallError::Removed);
        assert_eq!(model.view, ViewState::Error);
    }

    #[test]
    fn one_device_is_selected_and_kept() {
        let mut backend = one_empty();
        let mut model = Model::default();
        let mut devices = Vec::new();
        refresh_devices(&mut model, &mut backend, &mut devices);
        let first = model.selected_id.clone();
        refresh_devices(&mut model, &mut backend, &mut devices);
        assert_eq!(model.selected_id, first);
        assert!(matches!(model.stick, StickKind::Empty));
    }
}
