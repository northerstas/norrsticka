//! Window state machine. Independent of Slint so the flows can be tested.

use crate::backend::{InstallError, InstallMode, Progress, StickKind, StickVersion};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViewState {
    Idle,
    Selected,
    Installing,
    Done,
    Error,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dialog {
    None,
    Update,
    Erase,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Model {
    pub view: ViewState,
    pub dialog: Dialog,
    pub selected_id: Option<String>,
    pub stick: StickKind,
    pub stick_before_install: StickKind,
    pub percent: u8,
    pub wrote: bool,
    pub error: Option<InstallError>,
    pub english: bool,
    pub gpt: bool,
    pub table_locked: bool,
}

impl Default for Model {
    fn default() -> Self {
        Self {
            view: ViewState::Idle,
            dialog: Dialog::None,
            selected_id: None,
            stick: StickKind::None,
            stick_before_install: StickKind::None,
            percent: 0,
            wrote: false,
            error: None,
            english: false,
            gpt: false,
            table_locked: false,
        }
    }
}

impl Model {
    pub fn select_device(&mut self, id: String, stick: StickKind) {
        self.select_device_table(id, stick, false);
    }

    pub fn select_device_table(&mut self, id: String, stick: StickKind, gpt: bool) {
        if self.view == ViewState::Installing {
            return;
        }
        let same = self.selected_id.as_deref() == Some(id.as_str());
        let keep_gpt = self.gpt;
        self.selected_id = Some(id);
        self.stick = stick.clone();
        self.view = ViewState::Selected;
        self.dialog = Dialog::None;
        self.percent = 0;
        self.wrote = false;
        self.error = None;
        if matches!(stick, StickKind::Installed { .. }) {
            self.gpt = gpt;
            self.table_locked = true;
        } else {
            self.table_locked = false;
            self.gpt = if same { keep_gpt } else { false };
        }
    }

    pub fn set_gpt(&mut self, gpt: bool) {
        if self.table_locked || self.view == ViewState::Installing {
            return;
        }
        self.gpt = gpt;
    }

    pub fn refresh(&mut self, still_present: Option<(String, StickKind)>) {
        self.refresh_table(still_present.map(|(id, stick)| (id, stick, false)));
    }

    pub fn refresh_table(&mut self, still_present: Option<(String, StickKind, bool)>) {
        if self.view == ViewState::Installing {
            return;
        }
        match still_present {
            Some((id, stick, gpt)) => self.select_device_table(id, stick, gpt),
            None => {
                *self = Model {
                    english: self.english,
                    ..Model::default()
                };
            }
        }
    }

    pub fn inspect_failed(&mut self, error: crate::backend::InstallError) {
        if self.view == ViewState::Installing {
            return;
        }
        self.view = ViewState::Error;
        self.dialog = Dialog::None;
        self.percent = 0;
        self.wrote = false;
        self.error = Some(error);
        self.stick = StickKind::None;
    }

    pub fn click_install(&mut self) {
        if self.view == ViewState::Installing || self.dialog != Dialog::None {
            return;
        }
        if self.selected_id.is_none() {
            return;
        }
        self.dialog = match &self.stick {
            StickKind::Installed { .. } => Dialog::Update,
            StickKind::Empty | StickKind::None => Dialog::Erase,
        };
    }

    pub fn confirm_keep(&mut self) -> Option<InstallMode> {
        if self.dialog != Dialog::Update {
            return None;
        }
        self.begin_install()
    }

    pub fn request_erase_from_update(&mut self) {
        if self.dialog == Dialog::Update {
            self.dialog = Dialog::Erase;
        }
    }

    pub fn confirm_erase(&mut self) -> Option<InstallMode> {
        if self.dialog != Dialog::Erase {
            return None;
        }
        self.begin_install_erase()
    }

    fn begin_install(&mut self) -> Option<InstallMode> {
        self.dialog = Dialog::None;
        self.view = ViewState::Installing;
        self.stick_before_install = self.stick.clone();
        self.percent = 0;
        self.wrote = false;
        self.error = None;
        Some(InstallMode::KeepFiles)
    }

    fn begin_install_erase(&mut self) -> Option<InstallMode> {
        self.dialog = Dialog::None;
        self.view = ViewState::Installing;
        self.stick_before_install = self.stick.clone();
        self.percent = 0;
        self.wrote = false;
        self.error = None;
        Some(InstallMode::Erase)
    }

    pub fn cancel_dialog(&mut self) {
        if self.dialog != Dialog::None {
            self.dialog = Dialog::None;
        }
    }

    pub fn device_removed(&mut self) {
        if self.dialog != Dialog::None {
            self.dialog = Dialog::None;
        }
        if self.view == ViewState::Installing {
            self.view = ViewState::Error;
            self.error = Some(InstallError::Removed);
            self.percent = 0;
            if self.wrote {
                self.stick = StickKind::Installed {
                    version: StickVersion::Unknown,
                };
            }
        } else {
            let english = self.english;
            *self = Model {
                english,
                ..Model::default()
            };
        }
    }

    pub fn apply_progress(&mut self, progress: Progress, current_version: &str) {
        if self.view != ViewState::Installing {
            return;
        }
        match progress {
            Progress::Idle => {}
            Progress::Running { percent, wrote } => {
                self.percent = percent.min(100);
                self.wrote = wrote;
            }
            Progress::Done => {
                self.view = ViewState::Done;
                self.percent = 100;
                self.wrote = true;
                self.stick = StickKind::Installed {
                    version: StickVersion::Semver(current_version.to_string()),
                };
                self.error = None;
            }
            Progress::Failed { error, wrote } => {
                self.view = ViewState::Error;
                self.percent = 0;
                self.wrote = wrote;
                if wrote {
                    self.stick = StickKind::Installed {
                        version: StickVersion::Unknown,
                    };
                } else {
                    self.stick = self.stick_before_install.clone();
                }
                self.error = Some(error);
            }
        }
    }

    pub fn toggle_language(&mut self) {
        self.english = !self.english;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn installed() -> StickKind {
        StickKind::Installed {
            version: StickVersion::Semver("1.0.0".into()),
        }
    }

    #[test]
    fn idle_to_selected_to_update_dialog() {
        let mut m = Model::default();
        assert_eq!(m.view, ViewState::Idle);
        m.select_device("sim-generic-64".into(), installed());
        assert_eq!(m.view, ViewState::Selected);
        m.click_install();
        assert_eq!(m.dialog, Dialog::Update);
        m.cancel_dialog();
        assert_eq!(m.dialog, Dialog::None);
        assert_eq!(m.view, ViewState::Selected);
    }

    #[test]
    fn empty_stick_opens_erase_dialog() {
        let mut m = Model::default();
        m.select_device("sim-new-32".into(), StickKind::Empty);
        m.click_install();
        assert_eq!(m.dialog, Dialog::Erase);
    }

    #[test]
    fn update_start_over_opens_erase_without_writing() {
        let mut m = Model::default();
        m.select_device("sim-generic-64".into(), installed());
        m.click_install();
        m.request_erase_from_update();
        assert_eq!(m.dialog, Dialog::Erase);
        assert_eq!(m.view, ViewState::Selected);
        assert_eq!(m.percent, 0);
    }

    #[test]
    fn keep_files_runs_to_done() {
        let mut m = Model::default();
        m.select_device("sim-generic-64".into(), installed());
        m.click_install();
        assert_eq!(m.confirm_keep(), Some(InstallMode::KeepFiles));
        assert_eq!(m.view, ViewState::Installing);
        m.apply_progress(
            Progress::Running {
                percent: 64,
                wrote: true,
            },
            "1.0.1",
        );
        assert_eq!(m.percent, 64);
        m.apply_progress(Progress::Done, "1.0.1");
        assert_eq!(m.view, ViewState::Done);
        assert_eq!(
            m.stick,
            StickKind::Installed {
                version: StickVersion::Semver("1.0.1".into())
            }
        );
    }

    #[test]
    fn busy_error_keeps_previous_version() {
        let mut m = Model::default();
        m.select_device("sim-busy-64".into(), installed());
        m.click_install();
        m.confirm_keep();
        m.apply_progress(
            Progress::Failed {
                error: InstallError::Busy,
                wrote: false,
            },
            "1.0.1",
        );
        assert_eq!(m.view, ViewState::Error);
        assert_eq!(m.stick, installed());
        assert_eq!(m.percent, 0);
    }

    #[test]
    fn write_failure_marks_version_unknown() {
        let mut m = Model::default();
        m.select_device("sim-generic-64".into(), installed());
        m.click_install();
        m.confirm_keep();
        m.apply_progress(
            Progress::Failed {
                error: InstallError::FailedAfterWrite,
                wrote: true,
            },
            "1.0.1",
        );
        assert_eq!(
            m.stick,
            StickKind::Installed {
                version: StickVersion::Unknown
            }
        );
    }

    #[test]
    fn refresh_returns_to_selected_ready() {
        let mut m = Model::default();
        m.select_device("sim-generic-64".into(), installed());
        m.click_install();
        m.confirm_keep();
        m.apply_progress(Progress::Done, "1.0.1");
        m.refresh(Some(("sim-generic-64".into(), installed())));
        assert_eq!(m.view, ViewState::Selected);
        assert_eq!(m.dialog, Dialog::None);
    }

    #[test]
    fn removed_device_closes_dialog() {
        let mut m = Model::default();
        m.select_device("sim-generic-64".into(), installed());
        m.click_install();
        m.device_removed();
        assert_eq!(m.dialog, Dialog::None);
        assert_eq!(m.view, ViewState::Idle);
    }
}
