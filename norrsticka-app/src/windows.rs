//! Windows disk listing, lock, and identity. USB only.

use crate::backend::InstallError;
use crate::target::{is_image_file, Identity};
use std::fs::OpenOptions;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::path::{Path, PathBuf};

const FILE_SHARE_READ: u32 = 1;
const FILE_SHARE_WRITE: u32 = 2;
const OPEN_EXISTING: u32 = 3;
const GENERIC_READ: u32 = 0x8000_0000;
const GENERIC_WRITE: u32 = 0x4000_0000;
const IOCTL_STORAGE_QUERY_PROPERTY: u32 = 0x002D_1400;
const IOCTL_DISK_GET_LENGTH_INFO: u32 = 0x0007_405C;
const IOCTL_VOLUME_GET_VOLUME_DISK_EXTENTS: u32 = 0x0056_0000;
const FSCTL_LOCK_VOLUME: u32 = 0x0009_0018;
const FSCTL_DISMOUNT_VOLUME: u32 = 0x0009_0020;
const BUS_TYPE_USB: u32 = 7;
const BUS_TYPE_VIRTUAL: u32 = 14;
const BUS_TYPE_FILE_BACKED_VIRTUAL: u32 = 15;

#[repr(C)]
struct StoragePropertyQuery {
    property_id: u32,
    query_type: u32,
    additional: [u8; 1],
}

#[repr(C)]
struct StorageDeviceDescriptor {
    version: u32,
    size: u32,
    device_type: u8,
    device_type_modifier: u8,
    removable_media: u8,
    command_queueing: u8,
    vendor_id_offset: u32,
    product_id_offset: u32,
    product_revision_offset: u32,
    serial_number_offset: u32,
    bus_type: u32,
    raw_properties_length: u32,
    raw_device_properties: [u8; 1],
}

#[repr(C)]
struct GetLengthInformation {
    length: i64,
}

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
    extents: [DiskExtent; 8],
}

pub fn list_identities(allow_virtual: bool) -> Vec<Identity> {
    let mut out = Vec::new();
    let system = system_disk_numbers();
    if system.is_empty() {
        return out;
    }
    for n in 0..64u32 {
        let path = PathBuf::from(format!("\\\\.\\PhysicalDrive{n}"));
        if let Some(id) = identity_for_drive(&path, n, &system) {
            if id.usb && !id.system && crate::target::allow_write(&id, false).is_ok() {
                out.push(id);
            } else if cfg!(feature = "vhd-test") && allow_virtual && id.virtual_disk && !id.system && n != 0 {
                out.push(id);
            }
        }
    }
    out
}

pub fn identity_for_path(path: &Path) -> Result<Identity, InstallError> {
    if is_image_file(path) {
        let size = std::fs::metadata(path)
            .map_err(|_| InstallError::Removed)?
            .len();
        return Ok(Identity {
            path: path.to_path_buf(),
            size,
            serial: String::new(),
            model: "image".into(),
            usb: false,
            system: false,
            loop_dev: false,
            image_file: true,
            virtual_disk: false,
            location: String::new(),
            fingerprint: String::new(),
            vendor: String::new(),
            place: String::new(),
        });
    }
    let system = system_disk_numbers();
    if system.is_empty() {
        return Err(InstallError::NotAllowed);
    }
    let n = drive_number(path).ok_or(InstallError::NotAllowed)?;
    identity_for_drive(path, n, &system).ok_or(InstallError::Removed)
}

fn drive_number(path: &Path) -> Option<u32> {
    let s = path.to_string_lossy();
    let lower = s.to_ascii_lowercase();
    let rest = lower.strip_prefix("\\\\.\\physicaldrive")?;
    rest.parse().ok()
}

fn identity_for_drive(path: &Path, number: u32, system: &[u32]) -> Option<Identity> {
    let file = OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
        .open(path)
        .ok()?;
    let size = disk_length(&file)?;
    let (vendor, model, serial, bus) = storage_ids(&file)?;
    let fingerprint = crate::target::fingerprint_path(path).unwrap_or_default();
    Some(Identity {
        path: path.to_path_buf(),
        size,
        serial,
        model,
        usb: bus == BUS_TYPE_USB,
        system: system.contains(&number) || number == 0,
        loop_dev: false,
        image_file: false,
        virtual_disk: bus == BUS_TYPE_VIRTUAL || bus == BUS_TYPE_FILE_BACKED_VIRTUAL,
        location: format!("PhysicalDrive{number}"),
        fingerprint,
        vendor,
        place: letters_for_disk(number),
    })
}

fn letters_for_disk(number: u32) -> String {
    let mut letters = Vec::new();
    for letter in b'A'..=b'Z' {
        let vol = format!("\\\\.\\{}:", letter as char);
        if disk_number_of_volume(&vol) == Some(number) {
            letters.push(format!("{}:", letter as char));
        }
    }
    letters.join(", ")
}

fn disk_length(file: &std::fs::File) -> Option<u64> {
    let mut info = GetLengthInformation { length: 0 };
    let mut returned = 0u32;
    let ok = unsafe {
        windows_sys::Win32::System::IO::DeviceIoControl(
            file.as_raw_handle() as _,
            IOCTL_DISK_GET_LENGTH_INFO,
            std::ptr::null(),
            0,
            &mut info as *mut _ as *mut _,
            std::mem::size_of::<GetLengthInformation>() as u32,
            &mut returned,
            std::ptr::null_mut(),
        )
    };
    if ok == 0 || info.length < 0 {
        None
    } else {
        Some(info.length as u64)
    }
}

fn storage_ids(file: &std::fs::File) -> Option<(String, String, String, u32)> {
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
            IOCTL_STORAGE_QUERY_PROPERTY,
            &query as *const _ as *const _,
            std::mem::size_of::<StoragePropertyQuery>() as u32,
            buf.as_mut_ptr() as *mut _,
            buf.len() as u32,
            &mut returned,
            std::ptr::null_mut(),
        )
    };
    if ok == 0 || (returned as usize) < std::mem::size_of::<StorageDeviceDescriptor>() {
        return None;
    }
    let desc = unsafe { &*(buf.as_ptr() as *const StorageDeviceDescriptor) };
    let vendor = normalize_id(&cstr_at(&buf, desc.vendor_id_offset));
    let model = normalize_id(&cstr_at(&buf, desc.product_id_offset));
    let serial = normalize_id(&cstr_at(&buf, desc.serial_number_offset));
    Some((vendor, model, serial, desc.bus_type))
}

fn normalize_id(value: &str) -> String {
    value
        .trim_matches(|c: char| c == '\0' || c.is_whitespace())
        .to_string()
}

fn cstr_at(buf: &[u8], offset: u32) -> String {
    if offset == 0 || offset as usize >= buf.len() {
        return String::new();
    }
    let slice = &buf[offset as usize..];
    let end = slice.iter().position(|&b| b == 0).unwrap_or(slice.len());
    String::from_utf8_lossy(&slice[..end]).trim().to_string()
}

fn system_disk_numbers() -> Vec<u32> {
    let mut out = Vec::new();
    if let Some(nums) = volume_disk_numbers("\\\\.\\C:") {
        out.extend(nums);
    }
    if let Ok(windir) = std::env::var("SystemRoot") {
        if let Some(letter) = windir.chars().next() {
            let vol = format!("\\\\.\\{}:", letter.to_ascii_uppercase());
            if let Some(nums) = volume_disk_numbers(&vol) {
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

fn disk_number_of_volume(vol: &str) -> Option<u32> {
    volume_disk_numbers(vol).and_then(|n| n.into_iter().next())
}

fn volume_disk_numbers(vol: &str) -> Option<Vec<u32>> {
    let file = OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
        .open(vol)
        .ok()?;
    let mut extents = VolumeDiskExtents {
        number_of_disk_extents: 0,
        extents: [DiskExtent {
            disk_number: 0,
            starting_offset: 0,
            extent_length: 0,
        }; 8],
    };
    let mut returned = 0u32;
    let ok = unsafe {
        windows_sys::Win32::System::IO::DeviceIoControl(
            file.as_raw_handle() as _,
            IOCTL_VOLUME_GET_VOLUME_DISK_EXTENTS,
            std::ptr::null(),
            0,
            &mut extents as *mut _ as *mut _,
            std::mem::size_of::<VolumeDiskExtents>() as u32,
            &mut returned,
            std::ptr::null_mut(),
        )
    };
    if ok == 0 || extents.number_of_disk_extents == 0 {
        None
    } else {
        let n = (extents.number_of_disk_extents as usize).min(8);
        Some(extents.extents[..n].iter().map(|e| e.disk_number).collect())
    }
}

pub fn prepare_write(id: &Identity) -> Result<Vec<std::fs::File>, InstallError> {
    if id.image_file {
        return Ok(Vec::new());
    }
    let number = drive_number(&id.path).ok_or(InstallError::NotAllowed)?;
    let mut locked = Vec::new();
    // P2 can be mounted with no drive letter. Lock every volume on this disk,
    // including those found only by volume GUID.
    for vol in volumes_on_disk(number) {
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
            .open(&vol)
            .map_err(|e| {
                diag(&format!("open volume {vol}"), &e);
                InstallError::Busy
            })?;
        ioctl_none(&file, FSCTL_LOCK_VOLUME).map_err(|e| {
            diag(&format!("FSCTL_LOCK_VOLUME {vol}"), &e);
            InstallError::Busy
        })?;
        ioctl_none(&file, FSCTL_DISMOUNT_VOLUME).map_err(|e| {
            diag(&format!("FSCTL_DISMOUNT_VOLUME {vol}"), &e);
            InstallError::Busy
        })?;
        locked.push(file);
    }
    Ok(locked)
}

fn volumes_on_disk(number: u32) -> Vec<String> {
    let mut out = Vec::new();
    let mut name = [0u16; 260];
    let handle = unsafe { FindFirstVolumeW(name.as_mut_ptr(), name.len() as u32) };
    if handle as isize == -1 {
        for letter in b'A'..=b'Z' {
            let vol = format!("\\\\.\\{}:", letter as char);
            if disk_number_of_volume(&vol) == Some(number) {
                out.push(vol);
            }
        }
        return out;
    }
    loop {
        let end = name.iter().position(|&c| c == 0).unwrap_or(name.len());
        let guid = String::from_utf16_lossy(&name[..end]);
        let vol = volume_device_path(&guid);
        if volume_disk_numbers(&vol)
            .map(|disks| disks.contains(&number))
            .unwrap_or(false)
        {
            out.push(vol);
        }
        name.fill(0);
        if unsafe { FindNextVolumeW(handle, name.as_mut_ptr(), name.len() as u32) } == 0 {
            break;
        }
    }
    unsafe {
        FindVolumeClose(handle);
    }
    out
}

fn volume_device_path(guid_name: &str) -> String {
    let trimmed = guid_name.trim_end_matches('\\');
    if let Some(rest) = trimmed.strip_prefix("\\\\?\\") {
        format!("\\\\.\\{rest}")
    } else {
        trimmed.to_string()
    }
}

#[link(name = "kernel32")]
extern "system" {
    fn FindFirstVolumeW(name: *mut u16, len: u32) -> *mut std::ffi::c_void;
    fn FindNextVolumeW(handle: *mut std::ffi::c_void, name: *mut u16, len: u32) -> i32;
    fn FindVolumeClose(handle: *mut std::ffi::c_void) -> i32;
}

/// Remove a drive letter from NORREFI and record a mount-manager no-letter hint.
/// MBR type stays 0xEF, because hidden FAT16 0x16 fails the GRUB partition check.
pub fn hide_norrefi(path: &Path) {
    let Some(number) = drive_number(path) else {
        return;
    };
    let Some(p2_offset) = p2_offset_bytes(path) else {
        return;
    };
    for _ in 0..20 {
        let mut p2_seen = false;
        for vol in volumes_on_disk(number) {
            let Some((_, start)) = volume_extent(&vol) else {
                continue;
            };
            if start != p2_offset {
                continue;
            }
            p2_seen = true;
        }
        if !p2_seen {
            std::thread::sleep(std::time::Duration::from_millis(150));
            continue;
        }
        for letter in b'A'..=b'Z' {
            let vol = format!("\\\\.\\{}:", letter as char);
            let Some((disk, start)) = volume_extent(&vol) else {
                continue;
            };
            if disk != number || start != p2_offset {
                continue;
            }
            let mount = format!("{}:\\", letter as char);
            delete_mount_point(&mount);
            remember_no_letter(letter as char);
            crate::logfile::write(&format!("removed NORREFI drive letter {mount}"));
        }
        return;
    }
}

fn p2_offset_bytes(path: &Path) -> Option<i64> {
    let info = norrsticka_core::inspect_target(path).ok()?;
    if !info.valid {
        return None;
    }
    Some(info.p2_start as i64 * 512)
}

fn volume_extent(vol: &str) -> Option<(u32, i64)> {
    let file = OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
        .open(vol)
        .ok()?;
    let mut extents = VolumeDiskExtents {
        number_of_disk_extents: 0,
        extents: [DiskExtent {
            disk_number: 0,
            starting_offset: 0,
            extent_length: 0,
        }; 8],
    };
    let mut returned = 0u32;
    let ok = unsafe {
        windows_sys::Win32::System::IO::DeviceIoControl(
            file.as_raw_handle() as _,
            IOCTL_VOLUME_GET_VOLUME_DISK_EXTENTS,
            std::ptr::null(),
            0,
            &mut extents as *mut _ as *mut _,
            std::mem::size_of::<VolumeDiskExtents>() as u32,
            &mut returned,
            std::ptr::null_mut(),
        )
    };
    if ok == 0 || extents.number_of_disk_extents == 0 {
        None
    } else {
        Some((extents.extents[0].disk_number, extents.extents[0].starting_offset))
    }
}

fn delete_mount_point(mount: &str) {
    let wide: Vec<u16> = mount.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        DeleteVolumeMountPointW(wide.as_ptr());
    }
}

#[link(name = "kernel32")]
extern "system" {
    fn DeleteVolumeMountPointW(mount: *const u16) -> i32;
}

/// IOCTL_MOUNTMGR_DELETE_POINTS with `\DosDevices\X:` stores a persistent no-letter hint.
fn remember_no_letter(letter: char) {
    let name = format!("\\DosDevices\\{letter}:");
    let wide: Vec<u16> = name.encode_utf16().collect();
    let name_bytes = wide.len() * 2;
    let header = 24usize;
    let mut buf = vec![0u8; header + name_bytes];
    buf[0..4].copy_from_slice(&(header as u32).to_le_bytes());
    buf[4..6].copy_from_slice(&(name_bytes as u16).to_le_bytes());
    for (i, unit) in wide.iter().enumerate() {
        let at = header + i * 2;
        buf[at..at + 2].copy_from_slice(&unit.to_le_bytes());
    }
    let Ok(file) = OpenOptions::new()
        .read(true)
        .write(true)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
        .open("\\\\.\\MountPointManager")
    else {
        return;
    };
    let mut out = vec![0u8; 1024];
    let mut returned = 0u32;
    let _ = unsafe {
        windows_sys::Win32::System::IO::DeviceIoControl(
            file.as_raw_handle() as _,
            0x006D_C004,
            buf.as_ptr() as *const _,
            buf.len() as u32,
            out.as_mut_ptr() as *mut _,
            out.len() as u32,
            &mut returned,
            std::ptr::null_mut(),
        )
    };
}

pub fn reread_partition_table(path: &Path) {
    let Ok(file) = OpenOptions::new()
        .read(true)
        .write(true)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
        .open(path)
    else {
        return;
    };
    let _ = ioctl_none(&file, 0x0007_0140);
}

fn diag(call: &str, err: &std::io::Error) {
    if std::env::var_os("NORR_DIAG").is_some() {
        eprintln!(
            "diag {call} failed: win32={} {err}",
            err.raw_os_error().unwrap_or(-1)
        );
    }
}

fn ioctl_none(file: &std::fs::File, code: u32) -> std::io::Result<()> {
    let mut returned = 0u32;
    let ok = unsafe {
        windows_sys::Win32::System::IO::DeviceIoControl(
            file.as_raw_handle() as _,
            code,
            std::ptr::null(),
            0,
            std::ptr::null_mut(),
            0,
            &mut returned,
            std::ptr::null_mut(),
        )
    };
    if ok == 0 {
        Err(std::io::Error::last_os_error())
    } else {
        Ok(())
    }
}

#[allow(dead_code)]
fn _keep_open_flags() {
    let _ = (OPEN_EXISTING, GENERIC_READ, GENERIC_WRITE);
}
