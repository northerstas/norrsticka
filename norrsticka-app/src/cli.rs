//! Command line: list, install, update. Virtual disks need --allow-virtual.

use crate::backend::{InstallError, InstallMode, Progress};
use crate::engine::{current_identity, inspect_kind, write_target_table};
use crate::messages::error_text;
use crate::target::{allow_write, size_label};
use std::io::{self, Write};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

pub fn run(args: &[String]) -> i32 {
    let english = args.iter().any(|a| a == "--lang=en")
        || args.windows(2).any(|w| w[0] == "--lang" && w[1] == "en");
    let allow_virtual = args.iter().any(|a| a == "--allow-virtual");
    let gpt = args.iter().any(|a| a == "--gpt");
    let yes = args.iter().any(|a| a == "--yes" || a == "-y");
    let cmd = args.iter().find(|a| !a.starts_with('-')).map(|s| s.as_str());
    match cmd {
        Some("list") => cmd_list(allow_virtual, english),
        Some("install") => cmd_write(args, InstallMode::Erase, allow_virtual, gpt, yes, english),
        Some("update") => cmd_write(args, InstallMode::KeepFiles, allow_virtual, gpt, yes, english),
        _ => {
            eprintln!("usage: norrsticka list|install|update [DEVICE] [--yes] [--allow-virtual] [--lang sv|en]");
            2
        }
    }
}

fn cmd_list(allow_virtual: bool, english: bool) -> i32 {
    let ids = list_now(allow_virtual);
    if ids.is_empty() {
        if english {
            println!("No USB stick found.");
        } else {
            println!("Ingen USB-sticka hittades.");
        }
        return 0;
    }
    for id in ids {
        if allow_write(&id, allow_virtual).is_err() {
            continue;
        }
        println!(
            "{}  {}  {}  {}",
            id.path.display(),
            size_label(id.size),
            id.model,
            id.serial
        );
    }
    0
}

fn cmd_write(
    args: &[String],
    mode: InstallMode,
    allow_virtual: bool,
    gpt: bool,
    yes: bool,
    english: bool,
) -> i32 {
    let Some(device) = device_arg(args) else {
        eprintln!("missing DEVICE");
        return 2;
    };
    let path = PathBuf::from(device);
    let id = match current_identity(&path) {
        Ok(id) => id,
        Err(err) => return fail(&err, english),
    };
    if let Err(err) = allow_write(&id, allow_virtual) {
        return fail(&err, english);
    }
    if mode == InstallMode::KeepFiles {
        match inspect_kind(&path) {
            Ok(crate::backend::StickKind::Installed { .. }) => {}
            Ok(_) => {
                if english {
                    eprintln!("No Norrsticka is installed. Use install to erase the stick.");
                } else {
                    eprintln!("Ingen Norrsticka är installerad. Använd install för att radera stickan.");
                }
                return 1;
            }
            Err(err) => return fail(&err, english),
        }
    }
    if !yes {
        if english {
            print!("Type YES to continue: ");
        } else {
            print!("Skriv YES för att fortsätta: ");
        }
        let _ = io::stdout().flush();
        let mut line = String::new();
        if io::stdin().read_line(&mut line).is_err() || line.trim() != "YES" {
            eprintln!("cancelled");
            return 1;
        }
    }
    let progress = Arc::new(Mutex::new(Progress::Idle));
    match write_target_table(&id, &id, mode, allow_virtual, &progress, gpt) {
        Ok(()) => {
            if english {
                println!("Done.");
            } else {
                println!("Klar.");
            }
            0
        }
        Err(err) => fail(&err, english),
    }
}

fn device_arg(args: &[String]) -> Option<String> {
    let mut i = 0;
    let mut seen_cmd = false;
    while i < args.len() {
        let a = args[i].as_str();
        if !seen_cmd {
            if a == "install" || a == "update" || a == "list" {
                seen_cmd = true;
            }
            i += 1;
            continue;
        }
        if a == "--lang" {
            i += 2;
            continue;
        }
        if a.starts_with('-') {
            i += 1;
            continue;
        }
        return Some(args[i].clone());
    }
    None
}

fn fail(err: &InstallError, english: bool) -> i32 {
    let (a, b, _) = error_text(err, english);
    eprintln!("{a} {b}");
    1
}

fn list_now(allow_virtual: bool) -> Vec<crate::target::Identity> {
    #[cfg(target_os = "linux")]
    {
        crate::linux::list_identities(allow_virtual)
    }
    #[cfg(windows)]
    {
        crate::windows::list_identities(allow_virtual)
    }
    #[cfg(not(any(target_os = "linux", windows)))]
    {
        let _ = allow_virtual;
        Vec::new()
    }
}
