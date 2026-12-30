//! Remember the language choice.

use std::fs;
use std::path::PathBuf;

pub fn load_english() -> bool {
    let Some(path) = language_path() else {
        return false;
    };
    match fs::read_to_string(path) {
        Ok(s) => s.trim().eq_ignore_ascii_case("en"),
        Err(_) => false,
    }
}

pub fn save_english(english: bool) {
    let Some(path) = language_path() else {
        return;
    };
    if let Some(dir) = path.parent() {
        let _ = fs::create_dir_all(dir);
    }
    let _ = fs::write(path, if english { "en\n" } else { "sv\n" });
}

fn language_path() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        let base = std::env::var_os("LOCALAPPDATA")?;
        return Some(PathBuf::from(base).join("Norrsticka").join("language"));
    }
    #[cfg(not(windows))]
    {
        if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME") {
            return Some(PathBuf::from(xdg).join("norrsticka").join("language"));
        }
        let home = std::env::var_os("HOME")?;
        Some(PathBuf::from(home).join(".config").join("norrsticka").join("language"))
    }
}
