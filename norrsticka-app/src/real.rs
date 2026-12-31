//! Real device backend. Simulated mode is not used here.

use crate::backend::{
    Device, InstallError, InstallMode, InstallerBackend, Progress, StickKind,
};
use crate::engine::{current_identity, inspect_kind, write_target};
use crate::target::{allow_write, size_label, Identity};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};

pub struct RealBackend {
    allow_virtual: bool,
    ids: HashMap<String, Identity>,
    progress: Arc<Mutex<Progress>>,
    worker: Option<JoinHandle<()>>,
}

impl RealBackend {
    pub fn new(allow_virtual: bool) -> Self {
        Self {
            allow_virtual,
            ids: HashMap::new(),
            progress: Arc::new(Mutex::new(Progress::Idle)),
            worker: None,
        }
    }

    fn refresh_ids(&mut self) -> Vec<Identity> {
        let list = list_now(self.allow_virtual);
        self.ids.clear();
        for id in &list {
            self.ids.insert(id.path.to_string_lossy().to_string(), id.clone());
        }
        list
    }
}

fn list_now(allow_virtual: bool) -> Vec<Identity> {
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

impl InstallerBackend for RealBackend {
    fn list_devices(&mut self) -> Vec<Device> {
        self.refresh_ids()
            .into_iter()
            .filter(|id| allow_write(id, self.allow_virtual).is_ok())
            .map(|id| {
                let norr = matches!(
                    inspect_kind(id.path.as_path()),
                    Ok(crate::backend::StickKind::Installed { .. })
                ) || id.place.split(',').any(|p| p.trim().eq_ignore_ascii_case("Norrsticka"));
                let label = if norr { "" } else { id.place.as_str() };
                let place = if cfg!(windows) { id.place.as_str() } else { "" };
                Device {
                    id: id.path.to_string_lossy().to_string(),
                    name: crate::names::display_name(
                        &id.vendor,
                        &id.model,
                        &id.model,
                        place,
                        id.size,
                        norr,
                        label,
                    ),
                    size_label: size_label(id.size),
                }
            })
            .collect()
    }

    fn inspect(&mut self, id: &str) -> Result<StickKind, InstallError> {
        let Some(expected) = self.ids.get(id).cloned() else {
            return Ok(StickKind::None);
        };
        match current_identity(&expected.path) {
            Ok(now) => {
                crate::target::reverify(&expected, &now, self.allow_virtual)?;
            }
            Err(err) => return Err(err),
        }
        match inspect_kind(expected.path.as_path()) {
            Ok(kind) => Ok(kind),
            Err(InstallError::Permission) => helper_inspect(&expected, self.allow_virtual),
            Err(_) => Err(InstallError::Unreadable),
        }
    }

    fn start_install(&mut self, id: &str, mode: InstallMode) -> Result<(), InstallError> {
        if self.worker.is_some() {
            return Err(InstallError::Busy);
        }
        let expected = self.ids.get(id).cloned().ok_or(InstallError::Removed)?;
        allow_write(&expected, self.allow_virtual)?;
        let now = current_identity(&expected.path)?;
        crate::target::reverify(&expected, &now, self.allow_virtual)?;
        let progress = self.progress.clone();
        {
            let mut p = progress.lock().unwrap();
            *p = Progress::Running {
                percent: 0,
                wrote: false,
            };
        }
        let allow_virtual = self.allow_virtual;
        let handle = thread::spawn(move || {
            let result = if needs_helper() {
                run_helper_install(&expected, mode, allow_virtual, &progress)
            } else {
                write_target(&expected, &now, mode, allow_virtual, &progress)
            };
            if let Err(err) = result {
                let wrote = matches!(
                    progress.lock().unwrap().clone(),
                    Progress::Running { wrote: true, .. } | Progress::Failed { wrote: true, .. }
                );
                let mut p = progress.lock().unwrap();
                if !matches!(*p, Progress::Failed { .. }) {
                    *p = Progress::Failed { error: err, wrote };
                }
            }
        });
        self.worker = Some(handle);
        Ok(())
    }

    fn poll_progress(&mut self) -> Progress {
        let done = self
            .worker
            .as_ref()
            .map(|h| h.is_finished())
            .unwrap_or(false);
        if done {
            if let Some(h) = self.worker.take() {
                let _ = h.join();
            }
        }
        self.progress.lock().unwrap().clone()
    }

    fn cancel_work(&mut self) {
        // Writes are not cancelled mid-way; wait for the worker to finish.
    }
}

fn needs_helper() -> bool {
    #[cfg(target_os = "linux")]
    {
        !crate::linux::is_root()
    }
    #[cfg(not(target_os = "linux"))]
    {
        false
    }
}

fn helper_inspect(expected: &Identity, allow_virtual: bool) -> Result<StickKind, InstallError> {
    match run_helper("inspect", expected, false, allow_virtual) {
        Ok(out) => Ok(parse_kind(&out)),
        Err(err) => Err(err),
    }
}

fn run_helper_install(
    expected: &Identity,
    mode: InstallMode,
    allow_virtual: bool,
    progress: &Arc<Mutex<Progress>>,
) -> Result<(), InstallError> {
    {
        let mut p = progress.lock().unwrap();
        *p = Progress::Running {
            percent: 5,
            wrote: false,
        };
    }
    run_helper_install_stream(expected, mode, allow_virtual, progress)?;
    let mut p = progress.lock().unwrap();
    *p = Progress::Done;
    Ok(())
}

fn run_helper_install_stream(
    expected: &Identity,
    mode: InstallMode,
    allow_virtual: bool,
    progress: &Arc<Mutex<Progress>>,
) -> Result<(), InstallError> {
    use std::io::{BufRead, BufReader};
    use std::process::{Command, Stdio};
    let exe = std::env::current_exe().map_err(|_| InstallError::Helper)?;
    let mut args = vec![
        "pkexec".to_string(),
        exe.to_string_lossy().to_string(),
        "--helper".to_string(),
        "install".to_string(),
        "--path".to_string(),
        expected.path.to_string_lossy().to_string(),
        "--size".to_string(),
        expected.size.to_string(),
        "--serial".to_string(),
        expected.serial.clone(),
        "--model".to_string(),
        expected.model.clone(),
        "--location".to_string(),
        expected.location.clone(),
        "--fingerprint".to_string(),
        expected.fingerprint.clone(),
    ];
    if mode == InstallMode::Erase {
        args.push("--erase".into());
    }
    if allow_virtual {
        args.push("--allow-virtual".into());
    }
    let mut child = Command::new(&args[0])
        .args(&args[1..])
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|_| InstallError::Helper)?;
    let stdout = child.stdout.take().ok_or(InstallError::Helper)?;
    let mut text = String::new();
    for line in BufReader::new(stdout).lines() {
        let line = line.map_err(|_| InstallError::Helper)?;
        if let Some(rest) = line.strip_prefix("progress ") {
            if let Ok(percent) = rest.trim().parse::<u8>() {
                let mut slot = progress.lock().unwrap();
                let wrote = percent >= 15
                    || matches!(*slot, Progress::Running { wrote: true, .. });
                *slot = Progress::Running {
                    percent: percent.min(99),
                    wrote,
                };
            }
        }
        text.push_str(&line);
        text.push('\n');
    }
    let status = child.wait().map_err(|_| InstallError::Helper)?;
    if !status.success() {
        if text.contains("Busy") {
            return Err(InstallError::Busy);
        }
        if text.contains("IdentityChanged") {
            return Err(InstallError::IdentityChanged);
        }
        if text.contains("NotAllowed") {
            return Err(InstallError::NotAllowed);
        }
        if text.contains("Permission") {
            return Err(InstallError::Permission);
        }
        return Err(InstallError::Failed);
    }
    Ok(())
}

fn run_helper(
    cmd: &str,
    expected: &Identity,
    erase: bool,
    allow_virtual: bool,
) -> Result<String, InstallError> {
    let exe = std::env::current_exe().map_err(|_| InstallError::Helper)?;
    let mut args = vec![
        "pkexec".to_string(),
        exe.to_string_lossy().to_string(),
        "--helper".to_string(),
        cmd.to_string(),
        "--path".to_string(),
        expected.path.to_string_lossy().to_string(),
        "--size".to_string(),
        expected.size.to_string(),
        "--serial".to_string(),
        expected.serial.clone(),
        "--model".to_string(),
        expected.model.clone(),
        "--location".to_string(),
        expected.location.clone(),
        "--fingerprint".to_string(),
        expected.fingerprint.clone(),
    ];
    if erase {
        args.push("--erase".into());
    }
    if allow_virtual {
        args.push("--allow-virtual".into());
    }
    let output = std::process::Command::new(&args[0])
        .args(&args[1..])
        .output()
        .map_err(|_| InstallError::Helper)?;
    if !output.status.success() {
        let text = String::from_utf8_lossy(&output.stdout);
        if text.contains("Busy") {
            return Err(InstallError::Busy);
        }
        if text.contains("IdentityChanged") {
            return Err(InstallError::IdentityChanged);
        }
        if text.contains("NotAllowed") {
            return Err(InstallError::NotAllowed);
        }
        if text.contains("Permission") {
            return Err(InstallError::Permission);
        }
        return Err(InstallError::Failed);
    }
    Ok(String::from_utf8_lossy(&output.stdout).to_string())
}

fn parse_kind(out: &str) -> StickKind {
    if out.contains("Empty") {
        StickKind::Empty
    } else if out.contains("Legacy") {
        StickKind::Installed {
            version: crate::backend::StickVersion::Legacy,
        }
    } else if let Some(v) = out.split("Semver(\"").nth(1) {
        let ver = v.split('"').next().unwrap_or("").to_string();
        StickKind::Installed {
            version: crate::backend::StickVersion::Semver(ver),
        }
    } else if out.contains("Installed") {
        StickKind::Installed {
            version: crate::backend::StickVersion::Unknown,
        }
    } else {
        StickKind::Empty
    }
}
