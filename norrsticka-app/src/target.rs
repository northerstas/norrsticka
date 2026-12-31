//! Disk identity and allow rules. Any doubt refuses the write.

use crate::backend::InstallError;
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::Read;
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
    pub virtual_disk: bool,
    pub location: String,
    pub fingerprint: String,
    /// Bus vendor string. Used only for the display name.
    pub vendor: String,
    /// Drive letters on Windows, or a volume label on Linux. Display only.
    pub place: String,
}

impl Identity {
    pub fn same_device(&self, other: &Identity) -> bool {
        if self.path != other.path || self.size != other.size || self.model != other.model {
            return false;
        }
        if self.serial != other.serial {
            return false;
        }
        if self.usb && self.serial.trim().is_empty() {
            // No serial: size and model are not enough. Location and content must match.
            if self.location.trim().is_empty()
                || other.location.trim().is_empty()
                || self.location != other.location
            {
                return false;
            }
            if !self.fingerprint.is_empty()
                && !other.fingerprint.is_empty()
                && self.fingerprint != other.fingerprint
            {
                return false;
            }
        }
        true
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
        if !id.serial.trim().is_empty() {
            return Ok(());
        }
        // Cheap sticks often have no serial. Allow them only when model and
        // location can be read. The write path then binds a content fingerprint.
        if id.model.trim().is_empty() || id.location.trim().is_empty() {
            return Err(InstallError::NotAllowed);
        }
        return Ok(());
    }
    if allow_virtual && (id.loop_dev || id.image_file) && !id.system {
        return Ok(());
    }
    // File-backed virtual disks are accepted only by the CI test binary.
    #[cfg(feature = "vhd-test")]
    if allow_virtual && id.virtual_disk && !id.system {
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

pub fn fingerprint_path(path: &Path) -> Result<String, InstallError> {
    let mut file = File::open(path).map_err(|_| InstallError::Permission)?;
    let mut buf = vec![0u8; 1024 * 1024];
    let mut filled = 0usize;
    while filled < buf.len() {
        match file.read(&mut buf[filled..]) {
            Ok(0) => break,
            Ok(n) => filled += n,
            Err(_) => return Err(InstallError::Unreadable),
        }
    }
    if filled == 0 {
        return Err(InstallError::Unreadable);
    }
    let mut hasher = Sha256::new();
    hasher.update(&buf[..filled]);
    Ok(hex(&hasher.finalize()))
}

pub fn bind_fingerprint(id: &mut Identity) -> Result<(), InstallError> {
    if !id.usb || id.loop_dev || id.image_file || !id.serial.trim().is_empty() {
        return Ok(());
    }
    if id.model.trim().is_empty() || id.location.trim().is_empty() {
        return Err(InstallError::NotAllowed);
    }
    let now = fingerprint_path(&id.path)?;
    if !id.fingerprint.is_empty() && id.fingerprint != now {
        return Err(InstallError::IdentityChanged);
    }
    id.fingerprint = now;
    Ok(())
}

fn hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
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
            virtual_disk: false,
            location: "usb-1".into(),
            fingerprint: String::new(),
            vendor: String::new(),
            place: String::new(),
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
        let mut vhd = usb();
        vhd.usb = false;
        vhd.virtual_disk = true;
        vhd.serial.clear();
        assert_eq!(allow_write(&vhd, false), Err(InstallError::NotAllowed));
        // The shipped program never writes a virtual disk. The CI test binary is separate.
        #[cfg(not(feature = "vhd-test"))]
        assert_eq!(allow_write(&vhd, true), Err(InstallError::NotAllowed));
        #[cfg(feature = "vhd-test")]
        assert!(allow_write(&vhd, true).is_ok());
    }

    #[test]
    fn empty_usb_serial_needs_model_and_location() {
        let mut stick = usb();
        stick.serial.clear();
        assert!(allow_write(&stick, false).is_ok());
        stick.location.clear();
        assert_eq!(allow_write(&stick, false), Err(InstallError::NotAllowed));
        stick.location = "usb-1".into();
        stick.model.clear();
        assert_eq!(allow_write(&stick, false), Err(InstallError::NotAllowed));
    }

    #[test]
    fn empty_serial_fingerprint_mismatch_refuses() {
        let mut a = usb();
        a.serial.clear();
        a.fingerprint = "aaa".into();
        let mut b = a.clone();
        b.fingerprint = "bbb".into();
        assert_eq!(reverify(&a, &b, false), Err(InstallError::IdentityChanged));
        b.fingerprint = "aaa".into();
        b.location = "usb-2".into();
        assert_eq!(reverify(&a, &b, false), Err(InstallError::IdentityChanged));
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
