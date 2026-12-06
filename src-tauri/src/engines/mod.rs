//! Engine API : contrat commun à tous les moteurs de maintenance.
//! Le Core ne connaît que ce trait ; chaque moteur déclare ses capacités réelles.
use std::path::PathBuf;

use crate::app_core::types::{ActionPlan, ActionResult, CategoryInfo, EngineInfo, ExecuteRequest, ScanRequest};
use crate::app_core::{AppError, AppResult, JobContext};

pub mod mole;
pub mod native;

#[derive(Debug, Clone, Default)]
pub struct ScanOptions {
    pub exclusions: Vec<PathBuf>,
}

pub trait MaintenanceEngine: Send + Sync {
    fn id(&self) -> &'static str;
    fn info(&self) -> EngineInfo;
    fn categories(&self) -> Vec<CategoryInfo>;

    /// Analyse sans suppression : produit un plan stable et détaillé.
    fn scan(&self, _req: &ScanRequest, _opts: &ScanOptions, _ctx: &JobContext) -> AppResult<ActionPlan> {
        Err(AppError::Unsupported(format!("Analyse non prise en charge par {}", self.id())))
    }

    /// Exécute uniquement les éléments d'un plan validé, après revalidation de chaque cible.
    fn execute(&self, _plan: &ActionPlan, _req: &ExecuteRequest, _ctx: &JobContext) -> AppResult<ActionResult> {
        Err(AppError::Unsupported(format!("Exécution non prise en charge par {}", self.id())))
    }
}
