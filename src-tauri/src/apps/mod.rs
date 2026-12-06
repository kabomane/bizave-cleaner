//! Inventaire des applications installées et désinstallation assistée.
//! L'interface ne transmet qu'un identifiant : la commande est relue dans le registre.
use serde::Serialize;

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::{list_apps, scan_leftovers, uninstall};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppEntry {
    pub id: String,
    pub name: String,
    pub publisher: Option<String>,
    pub version: Option<String>,
    pub size_bytes: Option<u64>,
    pub install_date: Option<String>,
    pub install_location: Option<String>,
    pub can_uninstall: bool,
    pub is_msi: bool,
    pub scope: String,
    pub arch: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UninstallOutcome {
    pub exit_code: Option<i32>,
    pub still_installed: bool,
}

#[cfg(not(windows))]
mod unsupported {
    use super::*;
    use crate::app_core::types::ActionPlan;
    use crate::app_core::{AppError, AppResult, JobContext};

    pub fn list_apps() -> AppResult<Vec<AppEntry>> {
        Err(AppError::Unsupported("Inventaire non encore porté sur ce système".into()))
    }
    pub fn uninstall(_id: &str) -> AppResult<UninstallOutcome> {
        Err(AppError::Unsupported("Désinstallation non encore portée sur ce système".into()))
    }
    pub fn scan_leftovers(_n: &str, _p: Option<&str>, _l: Option<&str>, _c: &JobContext) -> AppResult<ActionPlan> {
        Err(AppError::Unsupported("Résidus non encore portés sur ce système".into()))
    }
}
#[cfg(not(windows))]
pub use unsupported::*;
