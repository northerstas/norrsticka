//! Device and install interface. The window talks only to this trait.
//! A later build can replace the simulated backend with norrsticka-core.

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Device {
    pub id: String,
    pub name: String,
    pub size_label: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StickKind {
    /// No device selected.
    None,
    /// Device selected, Norrsticka is not installed.
    Empty,
    /// Device selected, Norrsticka is present.
    Installed { version: StickVersion },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StickVersion {
    Semver(String),
    /// Shown as "r21 eller aldre" / "r21 or older".
    Legacy,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InstallMode {
    KeepFiles,
    Erase,
}

#[allow(dead_code)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InstallError {
    Busy,
    Removed,
    Permission,
    WriteProtect,
    Failed,
    FailedAfterWrite,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Progress {
    Idle,
    Running { percent: u8, wrote: bool },
    Done,
    Failed { error: InstallError, wrote: bool },
}

#[allow(dead_code)]
pub trait InstallerBackend {
    fn list_devices(&mut self) -> Vec<Device>;
    fn inspect(&mut self, id: &str) -> StickKind;
    fn start_install(&mut self, id: &str, mode: InstallMode) -> Result<(), InstallError>;
    fn poll_progress(&mut self) -> Progress;
    fn cancel_work(&mut self);
}
