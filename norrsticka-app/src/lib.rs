//! Shared installer modules. The window binary and the CI-only VHD test binary both use these.

pub fn version() -> &'static str {
    env!("NORR_VERSION")
}

pub fn display_version() -> &'static str {
    env!("NORR_DISPLAY_VERSION")
}

pub fn commit() -> &'static str {
    env!("NORR_COMMIT")
}

pub mod backend;
pub mod cli;
pub mod engine;
pub mod flow;
pub mod helper;
pub mod hotplug;
pub mod logfile;
pub mod messages;
pub mod names;
pub mod payload;
pub mod real;
pub mod session;
pub mod settings;
pub mod sim;
pub mod target;

#[cfg(target_os = "linux")]
pub mod linux;
#[cfg(windows)]
pub mod windows;
