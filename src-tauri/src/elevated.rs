//! Assistant élevé : exécute uniquement les catégories administrateur d'un plan validé,
//! bornées à des racines système codées en dur. L'interface n'est jamais élevée.
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::app_core::types::{ActionResult, PlanCategory};
#[cfg(windows)]
use crate::app_core::{AppError, AppResult};

pub const FLAG: &str = "--bizave-elevated-exec";

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Payload {
    pub categories: Vec<PlanCategory>,
    pub excluded: Vec<String>,
    pub use_trash: bool,
}

pub fn maybe_run_elevated_helper() -> Option<i32> {
    let args: Vec<std::ffi::OsString> = std::env::args_os().collect();
    if args.len() == 3 && args[1] == FLAG {
        Some(run_helper(Path::new(&args[2])))
    } else {
        None
    }
}

fn result_path(payload: &Path) -> PathBuf {
    payload.with_extension("result.json")
}

#[cfg(windows)]
fn run_helper(payload_path: &Path) -> i32 {
    use crate::app_core::JobContext;
    use crate::engines::native::execute::execute_category;
    use crate::security::norm;

    let Ok(raw) = std::fs::read_to_string(payload_path) else { return 2 };
    let Ok(payload) = serde_json::from_str::<Payload>(&raw) else { return 3 };
    let allowed: Vec<String> = crate::platforms::admin_roots().iter().map(|r| norm(r)).collect();
    let excluded: Vec<PathBuf> = payload.excluded.iter().map(PathBuf::from).collect();
    let ctx = JobContext::detached();
    let mut total = ActionResult::empty("", payload.use_trash);
    for cat in &payload.categories {
        // Bornage : chaque élément doit être un fichier sous une racine administrateur connue.
        let valid = cat.requires_admin
            && cat
                .items
                .iter()
                .all(|i| !i.is_dir && allowed.contains(&norm(&i.root)));
        if !valid {
            return 4;
        }
        total.merge(execute_category(cat, &excluded, payload.use_trash, &ctx));
    }
    total.finalize_status();
    match serde_json::to_string(&total) {
        Ok(s) if std::fs::write(result_path(payload_path), &s).is_ok() => 0,
        _ => 5,
    }
}

#[cfg(not(windows))]
fn run_helper(_payload_path: &Path) -> i32 {
    1
}

/// Côté application : délègue les catégories administrateur à une instance élevée via UAC.
#[cfg(windows)]
pub fn delegate(data_dir: &Path, categories: Vec<PlanCategory>, excluded: Vec<String>, use_trash: bool) -> AppResult<ActionResult> {
    let dir = data_dir.join("elevated");
    std::fs::create_dir_all(&dir)?;
    let path = dir.join(format!("{}.json", uuid::Uuid::new_v4()));
    let payload = Payload { categories, excluded, use_trash };
    std::fs::write(&path, serde_json::to_vec(&payload).map_err(|e| AppError::Other(e.to_string()))?)?;
    let code = crate::platforms::run_elevated_helper(&path);
    let res_path = result_path(&path);
    let result = std::fs::read_to_string(&res_path)
        .ok()
        .and_then(|s| serde_json::from_str::<ActionResult>(&s).ok());
    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_file(&res_path);
    match (code, result) {
        (Ok(0), Some(r)) => Ok(r),
        (Err(e), _) => Err(e),
        _ => Err(AppError::ElevationFailed),
    }
}
