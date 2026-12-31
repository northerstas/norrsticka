//! CI-only writer for a file-backed virtual disk. Not part of Norrsticka.exe.

use norrsticka::backend::{InstallError, InstallMode, Progress};
use norrsticka::engine::{current_identity, inspect_kind, write_target_table};
use norrsticka::target::allow_write;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cmd = args.first().map(|s| s.as_str()).unwrap_or("");
    let Some(device) = args.get(1) else {
        eprintln!("usage: norrsticka-vhd-test install|update \\\\.\\PhysicalDriveN");
        std::process::exit(2);
    };
    let gpt = args.iter().any(|a| a == "--gpt");
    let mode = match cmd {
        "install" => InstallMode::Erase,
        "update" => InstallMode::KeepFiles,
        _ => {
            eprintln!("usage: norrsticka-vhd-test install|update \\\\.\\PhysicalDriveN [--gpt]");
            std::process::exit(2);
        }
    };
    #[cfg(windows)]
    probe_disk(device);
    if let Err(err) = run(device, mode, gpt) {
        eprintln!("vhd-test error {err:?}");
        std::process::exit(1);
    }
    println!("Done.");
}

fn run(device: &str, mode: InstallMode, gpt: bool) -> Result<(), InstallError> {
    let path = PathBuf::from(device);
    let id = current_identity(&path).map_err(|err| {
        eprintln!("diag current_identity failed: {err:?}");
        err
    })?;
    eprintln!(
        "diag identity path={} size={} bus_usb={} virtual={} system={} model={:?} serial={:?}",
        id.path.display(),
        id.size,
        id.usb,
        id.virtual_disk,
        id.system,
        id.model,
        id.serial
    );
    if id.system || drive_is_zero(&path) {
        return Err(InstallError::NotAllowed);
    }
    allow_write(&id, true)?;
    if mode == InstallMode::KeepFiles {
        match inspect_kind(&path)? {
            norrsticka::backend::StickKind::Installed { .. } => {}
            _ => return Err(InstallError::Unreadable),
        }
    }
    let progress = Arc::new(Mutex::new(Progress::Idle));
    write_target_table(&id, &id, mode, true, &progress, gpt)
}

fn drive_is_zero(path: &std::path::Path) -> bool {
    path.to_string_lossy()
        .to_ascii_lowercase()
        .ends_with("physicaldrive0")
}

#[cfg(windows)]
fn probe_disk(device: &str) {
    use std::fs::OpenOptions;
    use std::io::{Read, Seek, SeekFrom};
    use std::os::windows::fs::OpenOptionsExt;
    use std::os::windows::io::AsRawHandle;

    let open = OpenOptions::new()
        .read(true)
        .write(true)
        .share_mode(1 | 2)
        .open(device);
    let mut file = match open {
        Ok(file) => {
            eprintln!("diag open {device} ok");
            file
        }
        Err(err) => {
            eprintln!(
                "diag open {device} failed: win32={} {err}",
                err.raw_os_error().unwrap_or(-1)
            );
            return;
        }
    };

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
    if ok == 0 {
        let err = std::io::Error::last_os_error();
        eprintln!(
            "diag IOCTL_DISK_GET_LENGTH_INFO failed: win32={} {err}",
            err.raw_os_error().unwrap_or(-1)
        );
    } else {
        eprintln!("diag IOCTL_DISK_GET_LENGTH_INFO length={}", info.length);
    }

    let mut sector = [0u8; 512];
    match file.seek(SeekFrom::Start(0)).and_then(|_| file.read_exact(&mut sector)) {
        Ok(()) => eprintln!("diag ReadFile offset=0 length=512 ok"),
        Err(err) => eprintln!(
            "diag ReadFile offset=0 length=512 failed: win32={} {err}",
            err.raw_os_error().unwrap_or(-1)
        ),
    }

    match file.metadata() {
        Ok(meta) => eprintln!("diag GetFileInformationByHandle/metadata ok is_file={}", meta.is_file()),
        Err(err) => eprintln!(
            "diag GetFileInformationByHandle/metadata failed: win32={} {err}",
            err.raw_os_error().unwrap_or(-1)
        ),
    }

    for (name, code) in [
        ("FSCTL_LOCK_VOLUME", 0x0009_0018u32),
        ("FSCTL_DISMOUNT_VOLUME", 0x0009_0020u32),
    ] {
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
            let err = std::io::Error::last_os_error();
            eprintln!(
                "diag {name} on disk failed: win32={} {err}",
                err.raw_os_error().unwrap_or(-1)
            );
        } else {
            eprintln!("diag {name} on disk ok");
        }
    }
}
