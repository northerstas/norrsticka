//! Linux disk listing, unmount, and identity. USB only unless the test switch is on.

use crate::backend::InstallError;
use crate::target::{is_image_file, Identity};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

pub fn list_identities(allow_virtual: bool) -> Vec<Identity> {
    let mut out = Vec::new();
    if allow_virtual {
        if let Ok(entries) = fs::read_dir("/sys/block") {
            for ent in entries.flatten() {
                let name = ent.file_name().to_string_lossy().to_string();
                if name.starts_with("loop") {
                    if let Some(id) = identity_for_block(&name) {
                        if id.loop_dev {
                            out.push(id);
                        }
                    }
                }
            }
        }
    }
    if let Ok(entries) = fs::read_dir("/sys/block") {
        for ent in entries.flatten() {
            let name = ent.file_name().to_string_lossy().to_string();
            if skip_name(&name) {
                continue;
            }
            if let Some(id) = identity_for_block(&name) {
                if id.usb && !id.system {
                    out.push(id);
                }
            }
        }
    }
    out
}

pub fn identity_for_path(path: &Path) -> Result<Identity, InstallError> {
    if is_image_file(path) {
        let size = fs::metadata(path).map_err(|_| InstallError::Removed)?.len();
        return Ok(Identity {
            path: path.to_path_buf(),
            size,
            serial: String::new(),
            model: "image".into(),
            usb: false,
            system: false,
            loop_dev: false,
            image_file: true,
        });
    }
    let name = path
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .ok_or(InstallError::NotAllowed)?;
    identity_for_block(&name).ok_or(InstallError::Removed)
}

fn skip_name(name: &str) -> bool {
    name.starts_with("loop")
        || name.starts_with("ram")
        || name.starts_with("sr")
        || name.starts_with("dm-")
        || name.starts_with("md")
        || name.starts_with("zram")
        || name.starts_with("nbd")
}

fn identity_for_block(name: &str) -> Option<Identity> {
    let sys = PathBuf::from("/sys/block").join(name);
    if !sys.exists() {
        return None;
    }
    if sys.join("partition").exists() {
        return None;
    }
    let size = read_u64(sys.join("size")).unwrap_or(0) * 512;
    let model = read_trim(sys.join("device/model")).unwrap_or_default();
    let serial = read_trim(sys.join("device/serial"))
        .or_else(|| read_trim(sys.join("device/wwid")))
        .unwrap_or_default();
    let loop_dev = name.starts_with("loop");
    let usb = !loop_dev && is_usb(&sys);
    let path = PathBuf::from("/dev").join(name);
    let system = is_system_disk(name);
    let mut serial = serial;
    let mut model = model;
    if loop_dev {
        if let Some(back) = loop_backing(name) {
            serial = back;
            model = "loop".into();
        } else {
            return None;
        }
    }
    Some(Identity {
        path,
        size,
        serial,
        model,
        usb,
        system,
        loop_dev,
        image_file: false,
    })
}

fn is_usb(sys: &Path) -> bool {
    let device = sys.join("device");
    let real = fs::canonicalize(&device).unwrap_or(device);
    let text = real.to_string_lossy();
    if text.contains("/usb") {
        return true;
    }
    if let Ok(rem) = fs::read_to_string(sys.join("removable")) {
        if rem.trim() == "1" && text.contains("/usb") {
            return true;
        }
    }
    false
}

fn loop_backing(name: &str) -> Option<String> {
    let p = PathBuf::from("/sys/block").join(name).join("loop/backing_file");
    let s = fs::read_to_string(p).ok()?;
    let s = s.trim().to_string();
    if s.is_empty() {
        None
    } else {
        Some(s)
    }
}

fn is_system_disk(name: &str) -> bool {
    let mounts = fs::read_to_string("/proc/mounts").unwrap_or_default();
    for line in mounts.lines() {
        let mut parts = line.split_whitespace();
        let Some(dev) = parts.next() else { continue };
        let Some(mnt) = parts.next() else { continue };
        if mnt != "/" && mnt != "/boot" && mnt != "/boot/efi" && mnt != "/usr" {
            continue;
        }
        if disk_of(dev).as_deref() == Some(name) {
            return true;
        }
    }
    false
}

fn disk_of(dev: &str) -> Option<String> {
    let path = Path::new(dev);
    let name = path.file_name()?.to_string_lossy().to_string();
    if PathBuf::from("/sys/block").join(&name).exists() {
        return Some(name);
    }
    // partition: look up parent
    let sys = PathBuf::from("/sys/class/block").join(&name);
    let parent = fs::canonicalize(sys.join("..")).ok()?;
    let parent_name = parent.file_name()?.to_string_lossy().to_string();
    if PathBuf::from("/sys/block").join(&parent_name).exists() {
        Some(parent_name)
    } else {
        None
    }
}

pub fn prepare_write(id: &Identity) -> Result<(), InstallError> {
    if id.image_file {
        return Ok(());
    }
    unmount_children(&id.path)?;
    Ok(())
}

fn unmount_children(disk: &Path) -> Result<(), InstallError> {
    let name = disk
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .ok_or(InstallError::NotAllowed)?;
    let mounts = fs::read_to_string("/proc/mounts").unwrap_or_default();
    for line in mounts.lines() {
        let mut parts = line.split_whitespace();
        let Some(dev) = parts.next() else { continue };
        if disk_of(dev).as_deref() != Some(name.as_str()) {
            continue;
        }
        let status = Command::new("umount").arg(dev).status();
        match status {
            Ok(s) if s.success() => {}
            _ => return Err(InstallError::Busy),
        }
    }
    Ok(())
}

pub fn reread_partition_table(path: &Path) {
    let _ = Command::new("blockdev")
        .args(["--rereadpt"])
        .arg(path)
        .stderr(std::process::Stdio::null())
        .status();
}

fn read_trim(path: PathBuf) -> Option<String> {
    let s = fs::read_to_string(path).ok()?;
    let t = s.trim().to_string();
    if t.is_empty() {
        None
    } else {
        Some(t)
    }
}

fn read_u64(path: PathBuf) -> Option<u64> {
    read_trim(path)?.parse().ok()
}

pub fn is_root() -> bool {
    unsafe { libc::geteuid() == 0 }
}
