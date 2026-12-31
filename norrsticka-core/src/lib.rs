//! OS-independent Norrsticka installer core.
//! The default install and inspect paths accept image files only.
//! Device backends open a validated target through install_target and inspect_target.

mod aligned_io;
mod detect;
mod device_guard;
mod error;
mod exfat;
mod fat16;
mod gpt;
mod image;
mod layout;
mod mbr;
mod p2;
mod progress;

pub use device_guard::allow_block_target;
#[cfg(target_os = "linux")]
pub use device_guard::{linux_is_system_disk, linux_is_usb, linux_system_disks, linux_whole_disks};

pub use detect::{inspect, inspect_target, StickInfo, VersionKind};
pub use error::Error;
pub use install::{install, install_target, InstallMode, InstallRequest, InstallResult};
pub use p2::{load_payload, verify_and_unpack};
pub use progress::{Progress, ProgressSink, Stage};

mod install;

pub const SECTOR: u64 = 512;
pub const P1_START: u32 = 2048;
pub const P2_SECTORS: u32 = 65536;
pub const P2_BYTES: u64 = 32 * 1024 * 1024;
pub const P1_LABEL: &str = "Norrsticka";
pub const P2_LABEL: &str = "NORREFI";
pub const P2_SERIAL: u32 = 0x4E4F_5252;
pub const P2_XZ_SHA256: &str = "56a26fc0755089061ab4a256e2f8ce35a275bd99144596db71319fd311152d20";
pub const P2_RAW_SHA256: &str = "ff4efb459b692cba7d90ca03a302a81dbaea8f11f2e4bed08a4ac2ca550a5427";
pub const EXFAT_SERIAL: u32 = 0x4E21_0000; // FatFs FF_NORTC 2019-01-01
