//! Elevated helper. Re-validates the target itself before writing.

use crate::backend::{InstallError, InstallMode, Progress};
use crate::engine::{current_identity, write_target_table};
use crate::target::Identity;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

pub fn run(args: &[String]) -> i32 {
    match run_inner(args) {
        Ok(()) => 0,
        Err(err) => {
            println!("error {err:?}");
            1
        }
    }
}

fn run_inner(args: &[String]) -> Result<(), InstallError> {
    #[cfg(target_os = "linux")]
    if !crate::linux::is_root() {
        return Err(InstallError::Permission);
    }
    // helper inspect|install --path P --size N --serial S --model M [--erase] [--allow-virtual]
    let mut cmd = None;
    let mut path = None;
    let mut size = None;
    let mut serial = None;
    let mut model = None;
    let mut location = None;
    let mut fingerprint = None;
    let mut erase = false;
    let mut allow_virtual = false;
    let mut gpt = false;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "inspect" | "install" => cmd = Some(args[i].clone()),
            "--path" => {
                i += 1;
                path = args.get(i).cloned();
            }
            "--size" => {
                i += 1;
                size = args.get(i).and_then(|s| s.parse().ok());
            }
            "--serial" => {
                i += 1;
                serial = args.get(i).cloned();
            }
            "--model" => {
                i += 1;
                model = args.get(i).cloned();
            }
            "--location" => {
                i += 1;
                location = args.get(i).cloned();
            }
            "--fingerprint" => {
                i += 1;
                fingerprint = args.get(i).cloned();
            }
            "--erase" => erase = true,
            "--allow-virtual" => allow_virtual = true,
            "--gpt" => gpt = true,
            other => {
                eprintln!("unexpected helper argument {other}");
                return Err(InstallError::Failed);
            }
        }
        i += 1;
    }
    let path = PathBuf::from(path.ok_or(InstallError::Failed)?);
    let expected = Identity {
        path: path.clone(),
        size: size.ok_or(InstallError::Failed)?,
        serial: serial.unwrap_or_default(),
        model: model.unwrap_or_default(),
        usb: false,
        system: false,
        loop_dev: false,
        image_file: false,
        virtual_disk: false,
        location: location.unwrap_or_default(),
        fingerprint: fingerprint.unwrap_or_default(),
        vendor: String::new(),
        place: String::new(),
    };
    let now = current_identity(&path)?;
    crate::target::reverify(
        &Identity {
            usb: now.usb,
            system: now.system,
            loop_dev: now.loop_dev,
            image_file: now.image_file,
            virtual_disk: now.virtual_disk,
            ..expected.clone()
        },
        &now,
        allow_virtual,
    )?;
    match cmd.as_deref() {
        Some("inspect") => {
            let kind = crate::engine::inspect_kind(&path)?;
            println!("kind {kind:?}");
            Ok(())
        }
        Some("install") => {
            let progress = Arc::new(Mutex::new(Progress::Idle));
            let mode = if erase {
                InstallMode::Erase
            } else {
                InstallMode::KeepFiles
            };
            write_target_table(&now, &now, mode, allow_virtual, &progress, gpt)?;
            println!("ok");
            Ok(())
        }
        _ => Err(InstallError::Failed),
    }
}
