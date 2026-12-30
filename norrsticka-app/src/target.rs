//! Disk identity and allow rules. Any doubt refuses the write.

use crate::backend::InstallError;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Identity {
    pub path: PathBuf,
    pub size: u64,
    pub serial: String,
    pub model: String,
    pub usb: bool,
    pub system: bool,
    pub loop_dev: bool,
    pub image_file: bool,
}

impl Identity {
    pub fn same_device(&self, other: &Identity) -> bool {
        self.path == other.path
            && self.size == other.size
            && self.serial == other.serial
            && self.model == other.model
    }
}

pub fn allow_write(id: &Identity, allow_virtual: bool) -> Result<(), InstallError> {
    if id.system {
        return Err(InstallError::NotAllowed);
    }
    if id.size < 64 * 1024 * 1024 {
        return Err(InstallError::TooSmall);
    }
    if id.usb && !id.loop_dev && !id.image_file {
        if id.serial.trim().is_empty() {
            return Err(InstallError::NotAllowed);
        }
        return Ok(());
    }
    if allow_virtual && (id.loop_dev || id.image_file) && !id.system {
        return Ok(());
    }
    Err(InstallError::NotAllowed)
}

pub fn reverify(expected: &Identity, now: &Identity, allow_virtual: bool) -> Result<(), InstallError> {
    allow_write(now, allow_virtual)?;
    if !expected.same_device(now) {
        return Err(InstallError::IdentityChanged);
    }
    Ok(())
}

pub fn size_label(bytes: u64) -> String {
    let gb = (bytes as f64) / 1_000_000_000.0;
    if gb >= 10.0 {
        format!("{:.0} GB", gb)
    } else {
        format!("{:.1} GB", gb)
    }
}

pub fn is_image_file(path: &Path) -> bool {
    path.is_file()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn usb() -> Identity {
        Identity {
            path: PathBuf::from("/dev/sdb"),
            size: 64_000_000_000,
            serial: "ABC".into(),
            model: "Stick".into(),
            usb: true,
            system: false,
            loop_dev: false,
            image_file: false,
        }
    }

    #[test]
    fn usb_is_allowed_internal_is_not() {
        assert!(allow_write(&usb(), false).is_ok());
        let mut internal = usb();
        internal.usb = false;
        assert_eq!(allow_write(&internal, false), Err(InstallError::NotAllowed));
        assert_eq!(allow_write(&internal, true), Err(InstallError::NotAllowed));
    }

    #[test]
    fn system_disk_is_never_allowed() {
        let mut sys = usb();
        sys.system = true;
        assert_eq!(allow_write(&sys, false), Err(InstallError::NotAllowed));
        sys.usb = false;
        sys.loop_dev = true;
        assert_eq!(allow_write(&sys, true), Err(InstallError::NotAllowed));
    }

    #[test]
    fn virtual_needs_the_test_switch() {
        let mut loop_id = usb();
        loop_id.usb = false;
        loop_id.loop_dev = true;
        loop_id.path = PathBuf::from("/dev/loop0");
        assert_eq!(allow_write(&loop_id, false), Err(InstallError::NotAllowed));
        assert!(allow_write(&loop_id, true).is_ok());
    }

    #[test]
    #[test]
    fn empty_usb_serial_refuses() {
        let mut stick = usb();
        stick.serial.clear();
        assert_eq!(allow_write(&stick, false), Err(InstallError::NotAllowed));
    }

    #[test]
    fn identity_mismatch_refuses() {
        let a = usb();
        let mut b = usb();
        b.serial = "OTHER".into();
        assert_eq!(
            reverify(&a, &b, false),
            Err(InstallError::IdentityChanged)
        );
        b = usb();
        b.size += 512;
        assert_eq!(
            reverify(&a, &b, false),
            Err(InstallError::IdentityChanged)
        );
    }
}
