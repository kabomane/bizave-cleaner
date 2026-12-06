//! Spécificités par système. Windows est implémenté ; macOS et Linux sont prévus par
//! l'architecture mais renvoient des capacités vides tant qu'ils ne sont pas validés.
use std::path::PathBuf;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(windows)]
mod windows;

#[cfg(target_os = "linux")]
pub use linux::*;
#[cfg(target_os = "macos")]
pub use macos::*;
#[cfg(windows)]
pub use windows::*;

/// Dossiers connus de l'utilisateur, résolus depuis le système et jamais depuis l'interface.
pub fn home() -> Option<PathBuf> {
    dirs::home_dir()
}

pub fn env_path(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).map(PathBuf::from).filter(|p| p.is_absolute())
}

pub fn platform_name() -> &'static str {
    if cfg!(windows) {
        "windows"
    } else if cfg!(target_os = "macos") {
        "macos"
    } else {
        "linux"
    }
}
