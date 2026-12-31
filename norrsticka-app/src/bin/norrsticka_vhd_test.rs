//! CI-only writer for a file-backed virtual disk. Not part of Norrsticka.exe.

use norrsticka::backend::{InstallError, InstallMode, Progress};
use norrsticka::engine::{current_identity, inspect_kind, write_target};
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
    let mode = match cmd {
        "install" => InstallMode::Erase,
        "update" => InstallMode::KeepFiles,
        _ => {
            eprintln!("usage: norrsticka-vhd-test install|update \\\\.\\PhysicalDriveN");
            std::process::exit(2);
        }
    };
    if let Err(err) = run(device, mode) {
        eprintln!("vhd-test error {err:?}");
        std::process::exit(1);
    }
    println!("Done.");
}

fn run(device: &str, mode: InstallMode) -> Result<(), InstallError> {
    let path = PathBuf::from(device);
    let id = current_identity(&path)?;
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
    write_target(&id, &id, mode, true, &progress)
}

fn drive_is_zero(path: &std::path::Path) -> bool {
    path.to_string_lossy()
        .to_ascii_lowercase()
        .ends_with("physicaldrive0")
}
