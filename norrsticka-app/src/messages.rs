//! User-facing Swedish and English text.

use crate::backend::{InstallError, StickKind, StickVersion};

pub fn error_text(error: &InstallError, english: bool) -> (String, String, String) {
    let (a, b) = match (error, english) {
        (InstallError::Busy, false) => (
            "Stickan används av ett annat program.",
            "Stäng programmet och försök igen.",
        ),
        (InstallError::Busy, true) => (
            "The stick is in use by another program.",
            "Close that program and try again.",
        ),
        (InstallError::Removed, false) => {
            ("Stickan kopplades bort.", "Anslut stickan och försök igen.")
        }
        (InstallError::Removed, true) => (
            "The stick was disconnected.",
            "Connect the stick and try again.",
        ),
        (InstallError::Permission, false) => (
            "Du saknar behörighet att skriva till stickan.",
            "Godkänn behörigheten och försök igen.",
        ),
        (InstallError::Permission, true) => (
            "You do not have permission to write to the stick.",
            "Approve the permission prompt and try again.",
        ),
        (InstallError::WriteProtect, false) => (
            "Stickan är skrivskyddad.",
            "Ta bort skrivskyddet eller välj en annan sticka.",
        ),
        (InstallError::WriteProtect, true) => (
            "The stick is write-protected.",
            "Remove the write protection or choose another stick.",
        ),
        (InstallError::IdentityChanged, false) => (
            "Stickan är inte längre samma enhet som när den valdes.",
            "Uppdatera enhetslistan och välj stickan igen.",
        ),
        (InstallError::IdentityChanged, true) => (
            "The stick is no longer the same device that was selected.",
            "Refresh the device list and choose the stick again.",
        ),
        (InstallError::NotAllowed, false) => (
            "Den här enheten får inte användas.",
            "Välj ett USB-minne. Interna diskar och systemdisken skrivs inte.",
        ),
        (InstallError::NotAllowed, true) => (
            "This device cannot be used.",
            "Choose a USB stick. Internal disks and the system disk are not written.",
        ),
        (InstallError::Payload, false) => (
            "Startfilerna i programmet stämmer inte.",
            "Hämta Norrsticka igen och försök på nytt.",
        ),
        (InstallError::Payload, true) => (
            "The boot files in the program do not match.",
            "Download Norrsticka again and try once more.",
        ),
        (InstallError::TooSmall, false) => (
            "Stickan är för liten för Norrsticka.",
            "Välj ett större USB-minne.",
        ),
        (InstallError::TooSmall, true) => (
            "The stick is too small for Norrsticka.",
            "Choose a larger USB stick.",
        ),
        (InstallError::Helper, false) => (
            "Hjälpprogrammet kunde inte startas.",
            "Kör kommandot med sudo, eller försök igen.",
        ),
        (InstallError::Helper, true) => (
            "The helper program could not be started.",
            "Run the command with sudo, or try again.",
        ),
        (InstallError::Unreadable, false) => (
            "Stickans innehåll kunde inte läsas.",
            "Uppdatera enhetslistan och försök igen. Stickan raderas inte.",
        ),
        (InstallError::Unreadable, true) => (
            "The stick contents could not be read.",
            "Refresh the device list and try again. The stick is not erased.",
        ),
        (InstallError::Failed | InstallError::FailedAfterWrite, false) => (
            "Installationen misslyckades.",
            "Uppdatera enhetslistan och försök igen.",
        ),
        (InstallError::Failed | InstallError::FailedAfterWrite, true) => (
            "The installation failed.",
            "Refresh the device list and try again.",
        ),
    };
    let prefix = if english { "Error: " } else { "Fel: " };
    (a.into(), b.into(), format!("{prefix}{a} {b}"))
}

pub fn stick_version_text(stick: &StickKind, english: bool) -> (String, String, bool) {
    match stick {
        StickKind::None => (
            "–".into(),
            if english {
                "No device selected".into()
            } else {
                "Ingen enhet vald".into()
            },
            true,
        ),
        StickKind::Empty => (
            "–".into(),
            if english {
                "No Norrsticka installed".into()
            } else {
                "Ingen Norrsticka installerad".into()
            },
            true,
        ),
        StickKind::Installed { version } => match version {
            StickVersion::Semver(v) => (v.clone(), String::new(), false),
            StickVersion::Legacy => (
                if english {
                    "r21 or older".into()
                } else {
                    "r21 eller äldre".into()
                },
                String::new(),
                false,
            ),
            StickVersion::Unknown => (
                "–".into(),
                if english {
                    "Version is unknown".into()
                } else {
                    "Versionen är okänd".into()
                },
                true,
            ),
        },
    }
}

pub fn update_confirm_text(stick: &StickKind, current: &str, english: bool) -> String {
    match stick {
        StickKind::Installed {
            version: StickVersion::Legacy,
        } => {
            if english {
                format!("r21 or older will be updated to {current}.")
            } else {
                format!("r21 eller äldre uppdateras till {current}.")
            }
        }
        StickKind::Installed {
            version: StickVersion::Unknown,
        } => {
            if english {
                format!("The unknown version will be updated to {current}.")
            } else {
                format!("Den okända versionen uppdateras till {current}.")
            }
        }
        StickKind::Installed {
            version: StickVersion::Semver(from),
        } => match cmp_semver(from, current) {
            std::cmp::Ordering::Equal => {
                if english {
                    format!("Norrsticka {current} is already on the stick.")
                } else {
                    format!("Norrsticka {current} finns redan på stickan.")
                }
            }
            std::cmp::Ordering::Greater => {
                if english {
                    format!("Version {from} is newer than {current}.")
                } else {
                    format!("Version {from} är nyare än {current}.")
                }
            }
            std::cmp::Ordering::Less => {
                if english {
                    format!("Version {from} will be updated to {current}.")
                } else {
                    format!("Version {from} uppdateras till {current}.")
                }
            }
        },
        _ => {
            if english {
                format!("Norrsticka will be updated to {current}.")
            } else {
                format!("Norrsticka uppdateras till {current}.")
            }
        }
    }
}

fn cmp_semver(a: &str, b: &str) -> std::cmp::Ordering {
    parse_semver(a).cmp(&parse_semver(b))
}

fn parse_semver(s: &str) -> (u32, u32, u32) {
    let mut it = s.split('.');
    let a = it.next().and_then(|v| v.parse().ok()).unwrap_or(0);
    let b = it.next().and_then(|v| v.parse().ok()).unwrap_or(0);
    let c = it.next().and_then(|v| v.parse().ok()).unwrap_or(0);
    (a, b, c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_version_and_downgrade_and_legacy() {
        let same = StickKind::Installed {
            version: StickVersion::Semver("1.0.1".into()),
        };
        assert!(update_confirm_text(&same, "1.0.1", false).contains("finns redan"));
        let newer = StickKind::Installed {
            version: StickVersion::Semver("1.0.2".into()),
        };
        assert!(update_confirm_text(&newer, "1.0.1", true).contains("newer"));
        let legacy = StickKind::Installed {
            version: StickVersion::Legacy,
        };
        assert_eq!(
            update_confirm_text(&legacy, "1.0.1", false),
            "r21 eller äldre uppdateras till 1.0.1."
        );
    }

    #[test]
    fn busy_says_what_to_do() {
        let (a, b, _) = error_text(&InstallError::Busy, false);
        assert!(a.contains("används"));
        assert!(b.contains("försök"));
    }
}
