//! macOS : portage prévu (phase 2 de la roadmap). Aucune capacité n'est simulée.
use std::path::{Path, PathBuf};

use crate::app_core::{AppError, AppResult};
use crate::engines::native::targets::CleanTarget;

pub fn targets() -> Vec<CleanTarget> {
    Vec::new()
}

pub fn protected_dirs() -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = ["/System", "/Applications", "/Library", "/usr", "/bin", "/etc"]
        .iter()
        .map(PathBuf::from)
        .collect();
    if let Some(h) = dirs::home_dir() {
        for d in ["", "Documents", "Desktop", "Pictures", "Movies", "Music", "Downloads", "Library"] {
            v.push(if d.is_empty() { h.clone() } else { h.join(d) });
        }
    }
    v
}

pub fn is_elevated() -> bool {
    false
}

pub fn reveal(path: &Path) -> AppResult<()> {
    std::process::Command::new("/usr/bin/open").arg("-R").arg(path).spawn()?;
    Ok(())
}

pub fn run_elevated_helper(_payload: &Path) -> AppResult<i32> {
    Err(AppError::Unsupported("Élévation non implémentée sur macOS".into()))
}
