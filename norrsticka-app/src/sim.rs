//! Simulated USB sticks and install progress. Never opens a real disk or USB device.

use crate::backend::{
    Device, InstallError, InstallMode, InstallerBackend, Progress, StickKind, StickVersion,
};

#[derive(Clone, Debug)]
struct SimStick {
    device: Device,
    kind: StickKind,
    fail: Option<InstallError>,
}

#[derive(Clone, Debug)]
struct Job {
    id: String,
    mode: InstallMode,
    percent: u8,
    wrote: bool,
    fail: Option<InstallError>,
    fail_after_write: bool,
}

pub struct SimulatedBackend {
    sticks: Vec<SimStick>,
    job: Option<Job>,
    last: Progress,
}

impl SimulatedBackend {
    pub fn new() -> Self {
        Self {
            sticks: default_sticks(),
            job: None,
            last: Progress::Idle,
        }
    }

    pub fn empty() -> Self {
        Self {
            sticks: Vec::new(),
            job: None,
            last: Progress::Idle,
        }
    }

    pub fn one_empty_stick() -> Self {
        Self {
            sticks: vec![SimStick {
                device: Device {
                    id: "sim-new-32".into(),
                    name: "Kingston DataTraveler (E:) · 32 GB".into(),
                    size_label: "32 GB".into(),
                },
                kind: StickKind::Empty,
                fail: None,
            }],
            job: None,
            last: Progress::Idle,
        }
    }

    pub fn remove_all(&mut self) {
        self.sticks.clear();
    }

    pub fn last_mode(&self) -> Option<InstallMode> {
        self.job.as_ref().map(|j| j.mode)
    }

    pub fn screenshot_sticks() -> Self {
        Self {
            sticks: vec![
                SimStick {
                    device: Device {
                        id: "sim-generic-64".into(),
                        name: "SanDisk Extreme (E:) · 250 GB · Norrsticka".into(),
                        size_label: "250 GB".into(),
                    },
                    kind: StickKind::Installed {
                        version: StickVersion::Semver("1.0.0".into()),
                    },
                    fail: None,
                },
                SimStick {
                    device: Device {
                        id: "sim-new-32".into(),
                        name: "SanDisk".into(),
                        size_label: "250 GB".into(),
                    },
                    kind: StickKind::Empty,
                    fail: None,
                },
            ],
            job: None,
            last: Progress::Idle,
        }
    }

    fn stick_mut(&mut self, id: &str) -> Option<&mut SimStick> {
        self.sticks.iter_mut().find(|s| s.device.id == id)
    }
}

fn default_sticks() -> Vec<SimStick> {
    vec![
        SimStick {
            device: Device {
                id: "sim-generic-64".into(),
                name: "Generic USB Mass Storage Device 3.0".into(),
                size_label: "64 GB".into(),
            },
            kind: StickKind::Installed {
                version: StickVersion::Semver("1.0.0".into()),
            },
            fail: None,
        },
        SimStick {
            device: Device {
                id: "sim-new-32".into(),
                name: "Kingston DataTraveler".into(),
                size_label: "32 GB".into(),
            },
            kind: StickKind::Empty,
            fail: None,
        },
        SimStick {
            device: Device {
                id: "sim-legacy-16".into(),
                name: "Old Norrsticka".into(),
                size_label: "16 GB".into(),
            },
            kind: StickKind::Installed {
                version: StickVersion::Legacy,
            },
            fail: None,
        },
        SimStick {
            device: Device {
                id: "sim-busy-64".into(),
                name: "Busy USB Stick".into(),
                size_label: "64 GB".into(),
            },
            kind: StickKind::Installed {
                version: StickVersion::Semver("1.0.0".into()),
            },
            fail: Some(InstallError::Busy),
        },
    ]
}

impl InstallerBackend for SimulatedBackend {
    fn list_devices(&mut self) -> Vec<Device> {
        self.sticks.iter().map(|s| s.device.clone()).collect()
    }

    fn inspect(&mut self, id: &str) -> Result<StickKind, InstallError> {
        Ok(self
            .sticks
            .iter()
            .find(|s| s.device.id == id)
            .map(|s| s.kind.clone())
            .unwrap_or(StickKind::None))
    }

    fn start_install(&mut self, id: &str, mode: InstallMode, _gpt: bool) -> Result<(), InstallError> {
        let stick = self
            .sticks
            .iter()
            .find(|s| s.device.id == id)
            .ok_or(InstallError::Removed)?;
        if let Some(err) = stick.fail.clone() {
            self.last = Progress::Failed {
                error: err.clone(),
                wrote: false,
            };
            return Err(err);
        }
        self.job = Some(Job {
            id: id.to_string(),
            mode,
            percent: 0,
            wrote: false,
            fail: None,
            fail_after_write: false,
        });
        self.last = Progress::Running {
            percent: 0,
            wrote: false,
        };
        Ok(())
    }

    fn poll_progress(&mut self) -> Progress {
        let Some(job) = self.job.as_mut() else {
            return self.last.clone();
        };
        if job.percent < 100 {
            job.percent = job.percent.saturating_add(4).min(100);
            if job.percent >= 20 {
                job.wrote = true;
            }
        }
        if let Some(err) = job.fail.clone() {
            let wrote = job.wrote;
            self.job = None;
            self.last = Progress::Failed { error: err, wrote };
            return self.last.clone();
        }
        if job.fail_after_write && job.wrote && job.percent >= 40 {
            let wrote = true;
            self.job = None;
            self.last = Progress::Failed {
                error: InstallError::FailedAfterWrite,
                wrote,
            };
            return self.last.clone();
        }
        if job.percent >= 100 {
            let id = job.id.clone();
            let _mode = job.mode;
            self.job = None;
            if let Some(stick) = self.stick_mut(&id) {
                stick.kind = StickKind::Installed {
                    version: StickVersion::Semver(crate::version().to_string()),
                };
            }
            self.last = Progress::Done;
            return self.last.clone();
        }
        self.last = Progress::Running {
            percent: job.percent,
            wrote: job.wrote,
        };
        self.last.clone()
    }

    fn cancel_work(&mut self) {
        self.job = None;
        self.last = Progress::Idle;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::Path;

    #[test]
    fn simulated_backend_never_touches_real_disks() {
        let src = include_str!("sim.rs");
        let impl_src = src.split("#[cfg(test)]").next().unwrap();
        for needle in ["/dev/", "PhysicalDrive", "/sys/block"] {
            assert!(
                !impl_src.contains(needle),
                "simulated backend must not mention {needle}"
            );
        }
        assert!(!Path::new("/dev/norrsticka-sim-should-not-exist").exists());
        let mut backend = SimulatedBackend::new();
        let devices = backend.list_devices();
        assert!(!devices.is_empty());
        assert!(backend
            .start_install("sim-generic-64", InstallMode::KeepFiles, false)
            .is_ok());
        loop {
            match backend.poll_progress() {
                Progress::Done => break,
                Progress::Failed { error, .. } => panic!("unexpected failure {error:?}"),
                Progress::Running { .. } | Progress::Idle => {}
            }
        }
        match backend.inspect("sim-generic-64") {
            Ok(StickKind::Installed {
                version: StickVersion::Semver(v),
            }) => assert_eq!(v, crate::version()),
            other => panic!("expected installed current version, got {other:?}"),
        }
        let _ = fs::metadata(".");
    }

    #[test]
    fn busy_stick_fails_before_write() {
        let mut backend = SimulatedBackend::new();
        let err = backend
            .start_install("sim-busy-64", InstallMode::KeepFiles, false)
            .unwrap_err();
        assert_eq!(err, InstallError::Busy);
        match backend.poll_progress() {
            Progress::Failed {
                error: InstallError::Busy,
                wrote: false,
            } => {}
            other => panic!("expected busy before write, got {other:?}"),
        }
        match backend.inspect("sim-busy-64") {
            Ok(StickKind::Installed {
                version: StickVersion::Semver(v),
            }) => assert_eq!(v, "1.0.0"),
            other => panic!("busy stick version should stay, got {other:?}"),
        }
    }
}
