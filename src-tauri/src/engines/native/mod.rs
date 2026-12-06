//! Moteur natif Rust : analyse et suppression bornées au plan validé.
pub mod execute;
pub mod scan;
pub mod targets;

use crate::app_core::types::{
    ActionPlan, ActionResult, Capability, CategoryInfo, EngineInfo, ExecuteRequest, ScanRequest, SCHEMA_VERSION,
};
use crate::app_core::{AppError, AppResult, JobContext};
use crate::platforms;

use super::{MaintenanceEngine, ScanOptions};
use targets::{CleanTarget, TargetMode};

pub const ENGINE_ID: &str = "native";

pub struct NativeEngine {
    targets_override: Option<Vec<CleanTarget>>,
}

impl NativeEngine {
    pub fn new() -> Self {
        Self { targets_override: None }
    }

    #[cfg(test)]
    pub fn with_targets(t: Vec<CleanTarget>) -> Self {
        Self { targets_override: Some(t) }
    }

    pub fn targets(&self) -> Vec<CleanTarget> {
        self.targets_override.clone().unwrap_or_else(platforms::targets)
    }

    pub fn target(&self, id: &str) -> Option<CleanTarget> {
        self.targets().into_iter().find(|t| t.id == id)
    }
}

impl MaintenanceEngine for NativeEngine {
    fn id(&self) -> &'static str {
        ENGINE_ID
    }

    fn info(&self) -> EngineInfo {
        let supported = !self.targets().is_empty();
        EngineInfo {
            id: ENGINE_ID.into(),
            name: "Bizave Native".into(),
            version: Some(env!("CARGO_PKG_VERSION").into()),
            available: supported,
            status: if supported { "ready".into() } else { "unsupported_platform".into() },
            location: None,
            license: "GPL-3.0-or-later".into(),
            provenance: None,
            capabilities: vec![
                Capability { id: "scan".into(), enabled: supported, reason: None },
                Capability { id: "execute_plan".into(), enabled: supported, reason: None },
                Capability { id: "trash".into(), enabled: supported, reason: None },
                Capability { id: "project_artifacts".into(), enabled: supported, reason: None },
            ],
        }
    }

    fn categories(&self) -> Vec<CategoryInfo> {
        self.targets()
            .into_iter()
            .map(|t| {
                let project = t.mode == TargetMode::ProjectArtifacts;
                let available = project || !t.roots.is_empty();
                CategoryInfo {
                    id: t.id.into(),
                    group: t.group,
                    risk: t.risk,
                    requires_admin: t.requires_admin,
                    available,
                    unavailable_reason: if available { None } else { Some("not_found".into()) },
                    roots: t.roots.iter().map(|r| r.display().to_string()).collect(),
                    needs_project_root: project,
                    min_age_hours: t.min_age_hours,
                    engine: ENGINE_ID.into(),
                }
            })
            .collect()
    }

    fn scan(&self, req: &ScanRequest, opts: &ScanOptions, ctx: &JobContext) -> AppResult<ActionPlan> {
        if req.categories.is_empty() {
            return Err(AppError::Invalid("aucune catégorie sélectionnée".into()));
        }
        let mut categories = Vec::new();
        let total = req.categories.len() as u64;
        for (i, id) in req.categories.iter().enumerate() {
            ctx.check()?;
            let t = self
                .target(id)
                .ok_or_else(|| AppError::Invalid(format!("catégorie inconnue : {id}")))?;
            ctx.progress_now("scan", i as u64, total, 0, Some(id.clone()));
            let cat = match t.mode {
                TargetMode::Files => scan::scan_files(&t, opts, ctx)?,
                TargetMode::ProjectArtifacts => {
                    let root = req
                        .project_root
                        .as_deref()
                        .ok_or_else(|| AppError::Invalid("dossier de projets requis".into()))?;
                    scan::scan_projects(&t, std::path::Path::new(root), opts, ctx)?
                }
            };
            categories.push(cat);
        }
        ctx.progress_now("scan", total, total, 0, None);
        Ok(ActionPlan {
            id: uuid::Uuid::new_v4().to_string(),
            schema_version: SCHEMA_VERSION,
            engine: ENGINE_ID.into(),
            kind: "clean".into(),
            title: String::new(),
            created_at: chrono::Utc::now().timestamp(),
            categories,
        })
    }

    fn execute(&self, plan: &ActionPlan, req: &ExecuteRequest, ctx: &JobContext) -> AppResult<ActionResult> {
        execute::execute_plan(plan, req, ctx, None)
    }
}

#[cfg(test)]
mod tests;
