//! Refuse a block device unless it is a USB stick and not the system disk.
//! Image files are left to the caller. The default core CLI still refuses device paths.

use crate::error::{Error, Result};
use std::path::Path;

pub fn allow_block_target(path: &Path, allow_virtual: bool) -> Result<()> {
    if path.is_file() {
        return Ok(());
    }
    if !is_block_path(path) {
        return Err(Error::msg("target is not a regular image file or a block device"));
    }
    #[cfg(target_os = "linux")]
    {
        return linux_allow(path, allow_virtual);
    }
    #[cfg(windows)]
    {
        return windows_allow(path, allow_virtual);
    }
    #[cfg(not(any(target_os = "linux", windows)))]
    {
        let _ = allow_virtual;
        Err(Error::msg("block devices are not supported on this system"))
    }
}

fn is_block_path(path: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::FileTypeExt;
        if let Ok(meta) = std::fs::metadata(path) {
            return meta.file_type().is_block_device();
        }
    }
    let lower = path.to_string_lossy().to_ascii_lowercase();
    lower.starts_with("/dev/") || lower.starts_with("\\\\.\\physicaldrive")
}

#[cfg(target_os = "linux")]
fn linux_allow(path: &Path, allow_virtual: bool) -> Result<()> {
    let raw_name = path
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .ok_or_else(|| Error::msg("device path is missing a name"))?;
    let mut resolved = linux_whole_disks(path.to_string_lossy().as_ref());
    if resolved.is_empty() {
        resolved = linux_whole_disks(&raw_name);
    }
    let name = resolved.first().cloned().unwrap_or(raw_name);
    match linux_system_disks() {
        None => return Err(Error::msg("refusing write: the system disk could not be identified")),
        Some(disks) if disks.iter().any(|d| d == &name) || resolved.iter().any(|d| disks.iter().any(|s| s == d)) => {
            return Err(Error::msg("refusing the system disk"));
        }
        Some(_) => {}
    }
    if name.starts_with("loop") {
        if allow_virtual && linux_loop_has_backing(&name) {
            return Ok(());
        }
        return Err(Error::msg("refusing a loop device"));
    }
    if !linux_is_usb(&name) {
        return Err(Error::msg("refusing a disk that is not USB"));
    }
    // Empty serial is allowed here. The app re-checks size, model, location,
    // and a content fingerprint before writing.
    let _ = linux_serial(&name);
    Ok(())
}

#[cfg(target_os = "linux")]
pub fn linux_is_usb(name: &str) -> bool {
    let device = std::path::PathBuf::from("/sys/block").join(name).join("device");
    let real = std::fs::canonicalize(&device).unwrap_or(device);
    real.components().any(|c| c.as_os_str() == "usb")
}

#[cfg(target_os = "linux")]
pub fn linux_is_system_disk(name: &str) -> bool {
    match linux_system_disks() {
        None => true,
        Some(disks) => {
            if disks.iter().any(|d| d == name) {
                return true;
            }
            let mut resolved = linux_whole_disks(name);
            if resolved.is_empty() {
                resolved = linux_whole_disks(&format!("/dev/{name}"));
            }
            resolved.iter().any(|d| disks.iter().any(|s| s == d))
        }
    }
}

#[cfg(target_os = "linux")]
pub fn linux_system_disks() -> Option<Vec<String>> {
    let mounts = std::fs::read_to_string("/proc/mounts").ok()?;
    let mut found_root = false;
    let mut out = Vec::new();
    for line in mounts.lines() {
        let mut parts = line.split_whitespace();
        let Some(dev) = parts.next() else { continue };
        let Some(mnt) = parts.next() else { continue };
        if mnt != "/" && mnt != "/boot" && mnt != "/boot/efi" && mnt != "/usr" {
            continue;
        }
        if mnt == "/" {
            found_root = true;
        }
        let mut disks = linux_whole_disks(dev);
        if disks.is_empty() {
            disks = linux_whole_disks_for_mount(mnt);
        }
        if disks.is_empty() {
            return None;
        }
        for disk in disks {
            if !out.iter().any(|d| d == &disk) {
                out.push(disk);
            }
        }
    }
    if !found_root || out.is_empty() {
        None
    } else {
        Some(out)
    }
}

#[cfg(target_os = "linux")]
pub fn linux_whole_disks(dev: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut seen = Vec::new();
    collect_whole_disks(dev, &mut out, &mut seen);
    out
}

#[cfg(target_os = "linux")]
fn collect_whole_disks(dev: &str, out: &mut Vec<String>, seen: &mut Vec<String>) {
    let Some(name) = block_name(dev) else { return };
    if seen.iter().any(|s| s == &name) {
        return;
    }
    seen.push(name.clone());
    let sys = std::path::PathBuf::from("/sys/class/block").join(&name);
    if !sys.exists() {
        return;
    }
    // Whole disks also expose an empty slaves directory. Only a non-empty
    // slaves list means a stacked device such as device-mapper or LUKS.
    let slaves = sys.join("slaves");
    if slaves.is_dir() {
        let children: Vec<String> = std::fs::read_dir(&slaves)
            .map(|entries| {
                entries
                    .flatten()
                    .map(|ent| ent.file_name().to_string_lossy().to_string())
                    .collect()
            })
            .unwrap_or_default();
        if !children.is_empty() {
            for child in children {
                collect_whole_disks(&child, out, seen);
            }
            return;
        }
    }
    if sys.join("partition").exists() {
        if let Ok(parent) = std::fs::canonicalize(sys.join("..")) {
            if let Some(parent_name) = parent.file_name() {
                collect_whole_disks(&parent_name.to_string_lossy(), out, seen);
            }
        }
        return;
    }
    if std::path::PathBuf::from("/sys/block").join(&name).exists() && !out.iter().any(|d| d == &name) {
        out.push(name);
    }
}

#[cfg(target_os = "linux")]
fn linux_whole_disks_for_mount(mnt: &str) -> Vec<String> {
    use std::os::unix::fs::MetadataExt;
    let Ok(meta) = std::fs::metadata(mnt) else {
        return Vec::new();
    };
    let Some(name) = sysfs_name_for_dev(meta.dev()) else {
        return Vec::new();
    };
    linux_whole_disks(&name)
}

#[cfg(target_os = "linux")]
fn sysfs_name_for_dev(dev: u64) -> Option<String> {
    let maj = libc::major(dev);
    let min = libc::minor(dev);
    let link = std::path::PathBuf::from(format!("/sys/dev/block/{maj}:{min}"));
    let real = std::fs::canonicalize(link).ok()?;
    Some(real.file_name()?.to_string_lossy().to_string())
}

#[cfg(target_os = "linux")]
fn block_name(dev: &str) -> Option<String> {
    use std::os::unix::fs::{FileTypeExt, MetadataExt};
    let path = Path::new(dev);
    if let Ok(meta) = std::fs::metadata(path) {
        if meta.file_type().is_block_device() {
            if let Some(name) = sysfs_name_for_dev(meta.rdev()) {
                return Some(name);
            }
        }
    }
    let canon = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let name = canon.file_name()?.to_string_lossy().to_string();
    if std::path::PathBuf::from("/sys/class/block").join(&name).exists() {
        return Some(name);
    }
    // GitHub runners and some initramfs systems mount / from /dev/root.
    if dev == "/dev/root" || dev == "root" || name == "root" {
        return mount_block_name("/");
    }
    None
}

#[cfg(target_os = "linux")]
fn mount_block_name(mnt: &str) -> Option<String> {
    use std::os::unix::fs::MetadataExt;
    let meta = std::fs::metadata(mnt).ok()?;
    sysfs_name_for_dev(meta.dev())
}

#[cfg(target_os = "linux")]
fn linux_loop_has_backing(name: &str) -> bool {
    std::fs::read_to_string(format!("/sys/block/{name}/loop/backing_file"))
        .map(|s| !s.trim().is_empty())
        .unwrap_or(false)
}

#[cfg(target_os = "linux")]
fn linux_serial(name: &str) -> String {
    for rel in ["device/serial", "device/wwid"] {
        if let Ok(s) = std::fs::read_to_string(format!("/sys/block/{name}/{rel}")) {
            let t = s.trim().to_string();
            if !t.is_empty() {
                return t;
            }
        }
    }
    String::new()
}

#[cfg(windows)]
fn windows_allow(path: &Path, allow_virtual: bool) -> Result<()> {
    let Some(number) = windows_drive_number(path) else {
        return Err(Error::msg("refusing a path that is not a physical drive"));
    };
    let system = windows_system_disks();
    if system.is_empty() {
        return Err(Error::msg("refusing write: the system disk could not be identified"));
    }
    if system.contains(&number) {
        return Err(Error::msg("refusing the system disk"));
    }
    let (bus, serial) = windows_bus_and_serial(path)?;
    if number == 0 {
        return Err(Error::msg("refusing the system disk"));
    }
    if bus != 7 {
        // 14 = virtual, 15 = file-backed virtual. Compiled only into the CI test binary.
        #[cfg(feature = "vhd-test")]
        if allow_virtual && (bus == 14 || bus == 15) {
            return Ok(());
        }
        let _ = allow_virtual;
        return Err(Error::msg("refusing a disk that is not USB"));
    }
    let _ = serial;
    Ok(())
}

#[cfg(windows)]
fn windows_drive_number(path: &Path) -> Option<u32> {
    let lower = path.to_string_lossy().to_ascii_lowercase();
    lower.strip_prefix("\\\\.\\physicaldrive")?.parse().ok()
}

#[cfg(windows)]
fn windows_system_disks() -> Vec<u32> {
    let mut out = Vec::new();
    if let Some(nums) = windows_volume_disks("\\\\.\\C:") {
        out.extend(nums);
    }
    if let Ok(windir) = std::env::var("SystemRoot") {
        if let Some(letter) = windir.chars().next() {
            let vol = format!("\\\\.\\{}:", letter.to_ascii_uppercase());
            if let Some(nums) = windows_volume_disks(&vol) {
                for n in nums {
                    if !out.contains(&n) {
                        out.push(n);
                    }
                }
            }
        }
    }
    out
}

#[cfg(windows)]
fn windows_volume_disks(vol: &str) -> Option<Vec<u32>> {
    use std::os::windows::fs::OpenOptionsExt;
    use std::os::windows::io::AsRawHandle;
    let file = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(1 | 2)
        .open(vol)
        .ok()?;
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct DiskExtent {
        disk_number: u32,
        starting_offset: i64,
        extent_length: i64,
    }
    #[repr(C)]
    struct VolumeDiskExtents {
        number_of_disk_extents: u32,
        extents: [DiskExtent; 16],
    }
    let mut extents = VolumeDiskExtents {
        number_of_disk_extents: 0,
        extents: [DiskExtent {
            disk_number: 0,
            starting_offset: 0,
            extent_length: 0,
        }; 16],
    };
    let mut returned = 0u32;
    let ok = unsafe {
        windows_sys::Win32::System::IO::DeviceIoControl(
            file.as_raw_handle() as _,
            0x0056_0000,
            std::ptr::null(),
            0,
            &mut extents as *mut _ as *mut _,
            std::mem::size_of::<VolumeDiskExtents>() as u32,
            &mut returned,
            std::ptr::null_mut(),
        )
    };
    if ok == 0 || extents.number_of_disk_extents == 0 {
        return None;
    }
    let n = (extents.number_of_disk_extents as usize).min(16);
    Some(extents.extents[..n].iter().map(|e| e.disk_number).collect())
}

#[cfg(windows)]
fn windows_bus_and_serial(path: &Path) -> Result<(u32, String)> {
    use std::os::windows::fs::OpenOptionsExt;
    use std::os::windows::io::AsRawHandle;
    let file = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(1 | 2)
        .open(path)
        .map_err(|e| {
            if std::env::var_os("NORR_DIAG").is_some() {
                eprintln!(
                    "diag open {} for bus query failed: win32={} {e}",
                    path.display(),
                    e.raw_os_error().unwrap_or(-1)
                );
            }
            Error::from(e)
        })?;
    #[repr(C)]
    struct StoragePropertyQuery {
        property_id: u32,
        query_type: u32,
        additional: [u8; 1],
    }
    let query = StoragePropertyQuery {
        property_id: 0,
        query_type: 0,
        additional: [0],
    };
    let mut buf = vec![0u8; 1024];
    let mut returned = 0u32;
    let ok = unsafe {
        windows_sys::Win32::System::IO::DeviceIoControl(
            file.as_raw_handle() as _,
            0x002D_1400,
            &query as *const _ as *const _,
            std::mem::size_of::<StoragePropertyQuery>() as u32,
            buf.as_mut_ptr() as *mut _,
            buf.len() as u32,
            &mut returned,
            std::ptr::null_mut(),
        )
    };
    if ok == 0 || returned < 32 {
        return Err(Error::msg("could not read the disk identity"));
    }
    let bus = u32::from_le_bytes(buf[28..32].try_into().unwrap());
    let serial_off = u32::from_le_bytes(buf[24..28].try_into().unwrap());
    let serial = if serial_off == 0 || serial_off as usize >= buf.len() {
        String::new()
    } else {
        let slice = &buf[serial_off as usize..];
        let end = slice.iter().position(|&b| b == 0).unwrap_or(slice.len());
        String::from_utf8_lossy(&slice[..end]).trim().to_string()
    };
    Ok((bus, serial))
}

/// Re-check the handle that will be written. Size, device number, bus, model, and serial must still match.
#[cfg(windows)]
pub fn verify_windows_write_handle(
    img: &crate::image::Image,
    path: &Path,
    req: &crate::install::InstallRequest<'_>,
) -> Result<()> {
    if path.is_file() {
        return Ok(());
    }
    let Some(number) = windows_drive_number(path) else {
        return Err(Error::msg("refusing a path that is not a physical drive"));
    };
    let file = img.file();
    let (device_type, device_number, partition) = storage_device_number(file)?;
    // FILE_DEVICE_DISK is 7. A whole-disk handle reports partition -1; some stacks report 0.
    // Partition numbers 1 and up are refused. FILE_DEVICE_VIRTUAL_DISK is test-only.
    let disk_type_ok = device_type == 7
        || (cfg!(feature = "vhd-test") && req.allow_virtual && device_type == 0x24);
    let whole_disk = partition == u32::MAX || partition == 0;
    if !disk_type_ok || device_number != number || !whole_disk {
        return Err(Error::msg(format!(
            "refusing write: device number mismatch type={device_type} number={device_number} partition={partition} selected={number}"
        )));
    }
    let size = disk_length_handle(file)?;
    let (bus, model, serial) = storage_ids_handle(file)?;
    let model = normalize_id(&model);
    let serial = normalize_id(&serial);
    if let Some(expected) = req.expected_size {
        if size != expected {
            return Err(Error::msg(format!(
                "refusing write: size mismatch handle={size} selected={expected}"
            )));
        }
    }
    if let Some(expected) = req.expected_model.as_deref() {
        let expected = normalize_id(expected);
        if model != expected {
            return Err(Error::msg(format!(
                "refusing write: model mismatch handle={model:?} selected={expected:?}"
            )));
        }
    }
    if let Some(expected) = req.expected_serial.as_deref() {
        let expected = normalize_id(expected);
        if serial != expected {
            return Err(Error::msg(format!(
                "refusing write: serial mismatch handle={serial:?} selected={expected:?}"
            )));
        }
    }
    if bus != 7 {
        #[cfg(feature = "vhd-test")]
        if req.allow_virtual && (bus == 14 || bus == 15) && number != 0 {
            return Ok(());
        }
        return Err(Error::msg(format!(
            "refusing a disk that is not USB: bus type {bus}"
        )));
    }
    let _ = img.size;
    Ok(())
}

#[cfg(windows)]
fn normalize_id(value: &str) -> String {
    value.trim_matches(|c: char| c == '\0' || c.is_whitespace()).to_string()
}

#[cfg(windows)]
fn storage_device_number(file: &std::fs::File) -> Result<(u32, u32, u32)> {
    use std::os::windows::io::AsRawHandle;
    #[repr(C)]
    struct StorageDeviceNumber {
        device_type: u32,
        device_number: u32,
        partition_number: u32,
    }
    let mut info = StorageDeviceNumber {
        device_type: 0,
        device_number: 0,
        partition_number: 0,
    };
    let mut returned = 0u32;
    let ok = unsafe {
        windows_sys::Win32::System::IO::DeviceIoControl(
            file.as_raw_handle() as _,
            0x002D_1080,
            std::ptr::null(),
            0,
            &mut info as *mut _ as *mut _,
            std::mem::size_of::<StorageDeviceNumber>() as u32,
            &mut returned,
            std::ptr::null_mut(),
        )
    };
    if ok == 0 || returned < 12 {
        return Err(Error::msg("could not read the disk device number"));
    }
    Ok((info.device_type, info.device_number, info.partition_number))
}

#[cfg(windows)]
fn disk_length_handle(file: &std::fs::File) -> Result<u64> {
    use std::os::windows::io::AsRawHandle;
    #[repr(C)]
    struct GetLengthInformation {
        length: i64,
    }
    let mut info = GetLengthInformation { length: 0 };
    let mut returned = 0u32;
    let ok = unsafe {
        windows_sys::Win32::System::IO::DeviceIoControl(
            file.as_raw_handle() as _,
            0x0007_405C,
            std::ptr::null(),
            0,
            &mut info as *mut _ as *mut _,
            std::mem::size_of::<GetLengthInformation>() as u32,
            &mut returned,
            std::ptr::null_mut(),
        )
    };
    if ok == 0 || info.length < 0 {
        return Err(Error::msg("could not read the disk size"));
    }
    Ok(info.length as u64)
}

#[cfg(windows)]
fn storage_ids_handle(file: &std::fs::File) -> Result<(u32, String, String)> {
    use std::os::windows::io::AsRawHandle;
    #[repr(C)]
    struct StoragePropertyQuery {
        property_id: u32,
        query_type: u32,
        additional: [u8; 1],
    }
    let query = StoragePropertyQuery {
        property_id: 0,
        query_type: 0,
        additional: [0],
    };
    let mut buf = vec![0u8; 1024];
    let mut returned = 0u32;
    let ok = unsafe {
        windows_sys::Win32::System::IO::DeviceIoControl(
            file.as_raw_handle() as _,
            0x002D_1400,
            &query as *const _ as *const _,
            std::mem::size_of::<StoragePropertyQuery>() as u32,
            buf.as_mut_ptr() as *mut _,
            buf.len() as u32,
            &mut returned,
            std::ptr::null_mut(),
        )
    };
    if ok == 0 || returned < 32 {
        return Err(Error::msg("could not read the disk identity"));
    }
    let bus = u32::from_le_bytes(buf[28..32].try_into().unwrap());
    let model = descriptor_string(&buf, 16);
    let serial = descriptor_string(&buf, 24);
    Ok((bus, model, serial))
}

#[cfg(windows)]
fn descriptor_string(buf: &[u8], offset_at: usize) -> String {
    if buf.len() < offset_at + 4 {
        return String::new();
    }
    let off = u32::from_le_bytes(buf[offset_at..offset_at + 4].try_into().unwrap()) as usize;
    if off == 0 || off >= buf.len() {
        return String::new();
    }
    let slice = &buf[off..];
    let end = slice.iter().position(|&b| b == 0).unwrap_or(slice.len());
    String::from_utf8_lossy(&slice[..end]).trim().to_string()
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    #[test]
    fn whole_disk_root_is_marked_system() {
        let mounts = std::fs::read_to_string("/proc/mounts").expect("read /proc/mounts");
        let root = mounts
            .lines()
            .find(|line| line.split_whitespace().nth(1) == Some("/"))
            .expect("root mount");
        let dev = root.split_whitespace().next().expect("root device");
        let mut disks = linux_whole_disks(dev);
        if disks.is_empty() {
            disks = linux_whole_disks("/dev/root");
        }
        if disks.is_empty() {
            disks = linux_whole_disks_for_mount("/");
        }
        assert!(
            !disks.is_empty(),
            "whole-disk root {dev} resolved to {disks:?}"
        );
        let root_alias = linux_whole_disks("/dev/root");
        assert!(
            !root_alias.is_empty(),
            "/dev/root resolved to {root_alias:?}"
        );
        assert_eq!(root_alias, disks);
        let system = linux_system_disks().expect("system disks must be identifiable");
        for disk in &disks {
            assert!(
                linux_is_system_disk(disk),
                "{disk} holds / and must be the system disk"
            );
            assert!(system.iter().any(|d| d == disk));
        }
    }
}
