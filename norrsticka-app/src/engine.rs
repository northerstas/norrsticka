//! Shared write path used by the helper, CLI, and the in-process backend.

use crate::backend::{InstallError, InstallMode, Progress};
use crate::payload;
use crate::target::{allow_write, reverify, Identity};
use norrsticka_core::{inspect_target, install_target, InstallRequest, Stage, StickInfo, VersionKind};
use std::path::Path;
use std::sync::{Arc, Mutex};

pub fn inspect_kind(path: &Path) -> Result<crate::backend::StickKind, InstallError> {
    match inspect_target(path) {
        Ok(info) => Ok(kind_from_info(&info)),
        Err(e) => Err(map_core_error(&e, false)),
    }
}

pub fn kind_from_info(info: &StickInfo) -> crate::backend::StickKind {
    if !info.valid {
        return crate::backend::StickKind::Empty;
    }
    let version = match &info.version {
        VersionKind::Current(v) => crate::backend::StickVersion::Semver(v.clone()),
        VersionKind::Legacy => crate::backend::StickVersion::Legacy,
        VersionKind::Unknown => crate::backend::StickVersion::Unknown,
    };
    crate::backend::StickKind::Installed { version }
}

pub fn write_target(
    expected: &Identity,
    now: &Identity,
    mode: InstallMode,
    allow_virtual: bool,
    progress: &Arc<Mutex<Progress>>,
) -> Result<(), InstallError> {
    reverify(expected, now, allow_virtual)?;
    allow_write(now, allow_virtual)?;
    let mut expected = expected.clone();
    let mut now = now.clone();
    crate::target::bind_fingerprint(&mut expected)?;
    crate::target::bind_fingerprint(&mut now)?;
    if expected.usb && expected.serial.trim().is_empty() && expected.fingerprint != now.fingerprint {
        return Err(InstallError::IdentityChanged);
    }
    #[cfg(target_os = "linux")]
    crate::linux::prepare_write(&now)?;
    #[cfg(windows)]
    let _locked = crate::windows::prepare_write(&now)?;

    let payload_path = payload::write_temp_payload().map_err(|_| InstallError::Payload)?;
    {
        let mut p = progress.lock().unwrap();
        *p = Progress::Running {
            percent: 1,
            wrote: false,
        };
    }

    // Last identity check, immediately before the write. Payload unpack is already done.
    let mut again = current_identity(&now.path)?;
    crate::target::bind_fingerprint(&mut again)?;
    reverify(&expected, &again, allow_virtual)?;
    if expected.usb && expected.serial.trim().is_empty() && again.fingerprint != expected.fingerprint {
        return Err(InstallError::IdentityChanged);
    }
    let progress_clone = progress.clone();
    let mut sink = move |pr: norrsticka_core::Progress| {
        if std::env::var_os("NORR_DIAG").is_some() {
            eprintln!("diag progress {} {:?}", pr.percent, pr.stage);
        }
        let wrote = matches!(
            pr.stage,
            Stage::FormatP1 | Stage::WriteP2 | Stage::WriteMbr | Stage::Done
        ) || pr.percent >= 15;
        let mut slot = progress_clone.lock().unwrap();
        *slot = Progress::Running {
            percent: pr.percent,
            wrote,
        };
    };
    let core_mode = match mode {
        // UpdateOnly never falls through to a fresh erase of P1.
        InstallMode::KeepFiles => norrsticka_core::InstallMode::UpdateOnly,
        InstallMode::Erase => norrsticka_core::InstallMode::Fresh,
    };
    let req = InstallRequest {
        image: again.path.as_path(),
        payload_xz: payload_path.as_path(),
        mode: core_mode,
        allow_virtual,
        expected_size: Some(again.size),
        expected_model: Some(again.model.clone()),
        expected_serial: Some(again.serial.clone()),
    };
    match install_target(req, &mut sink) {
        Ok(_) => {
            #[cfg(target_os = "linux")]
            if !again.image_file {
                crate::linux::reread_partition_table(&again.path);
            }
            #[cfg(windows)]
            if !again.image_file {
                crate::windows::reread_partition_table(&again.path);
            }
            let mut p = progress.lock().unwrap();
            *p = Progress::Done;
            Ok(())
        }
        Err(e) => {
            if std::env::var_os("NORR_DIAG").is_some() {
                eprintln!("diag install_target: {e}");
            }
            let wrote = matches!(
                progress.lock().unwrap().clone(),
                Progress::Running { wrote: true, .. }
            );
            let err = map_core_error(&e, wrote);
            let mut p = progress.lock().unwrap();
            *p = Progress::Failed {
                error: err.clone(),
                wrote,
            };
            Err(err)
        }
    }
}

pub fn current_identity(path: &Path) -> Result<Identity, InstallError> {
    #[cfg(target_os = "linux")]
    {
        return crate::linux::identity_for_path(path);
    }
    #[cfg(windows)]
    {
        return crate::windows::identity_for_path(path);
    }
    #[cfg(not(any(target_os = "linux", windows)))]
    {
        let _ = path;
        Err(InstallError::NotAllowed)
    }
}

pub fn map_core_error(err: &norrsticka_core::Error, wrote: bool) -> InstallError {
    let text = err.to_string().to_ascii_lowercase();
    if text.contains("permission") || text.contains("os error 13") || text.contains("access is denied")
    {
        return InstallError::Permission;
    }
    if text.contains("busy") || text.contains("os error 16") || text.contains("os error 32") {
        return InstallError::Busy;
    }
    if text.contains("read-only") || text.contains("write protect") || text.contains("os error 30") {
        return InstallError::WriteProtect;
    }
    if text.contains("sha256") || text.contains("payload") || text.contains("p2 ") {
        return InstallError::Payload;
    }
    if text.contains("too small") {
        return InstallError::TooSmall;
    }
    if text.contains("system disk")
        || text.contains("not usb")
        || text.contains("empty serial")
        || text.contains("loop device")
        || text.contains("could not be identified")
        || text.contains("system disk could not")
    {
        return InstallError::NotAllowed;
    }
    if text.contains("update refused") {
        return InstallError::Unreadable;
    }
    if text.contains("no such file") || text.contains("os error 2") {
        return InstallError::Removed;
    }
    if wrote {
        InstallError::FailedAfterWrite
    } else {
        InstallError::Failed
    }
}

