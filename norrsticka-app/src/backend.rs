//! Device and install interface. The window talks only to this trait.

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Device {
    pub id: String,
    pub name: String,
    pub size_label: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StickKind {
    None,
    Empty,
    Installed { version: StickVersion },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StickVersion {
    Semver(String),
    Legacy,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InstallMode {
    KeepFiles,
    Erase,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InstallError {
    Busy,
    Removed,
    Permission,
    WriteProtect,
    IdentityChanged,
    NotAllowed,
    Payload,
    TooSmall,
    Helper,
    Unreadable,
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

pub trait InstallerBackend {
    fn list_devices(&mut self) -> Vec<Device>;
    fn inspect(&mut self, id: &str) -> Result<StickKind, InstallError>;
    fn start_install(&mut self, id: &str, mode: InstallMode, gpt: bool) -> Result<(), InstallError>;
    fn table_gpt(&mut self, id: &str) -> bool {
        let _ = id;
        false
    }
    fn poll_progress(&mut self) -> Progress;
    fn cancel_work(&mut self);
}
