//! Contrat de données entre l'interface, le Core et les moteurs.
//! Version du schéma : incrémentée à chaque changement incompatible.
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

pub const SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Risk {
    Low,
    Medium,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum CategoryGroup {
    Clean,
    Dev,
    Apps,
}

/// Description d'une catégorie nettoyable exposée à l'interface.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CategoryInfo {
    pub id: String,
    pub group: CategoryGroup,
    pub risk: Risk,
    pub requires_admin: bool,
    pub available: bool,
    pub unavailable_reason: Option<String>,
    pub roots: Vec<String>,
    pub needs_project_root: bool,
    pub min_age_hours: u64,
    pub engine: String,
    /// Catégorie analysée sur le disque choisi (et non dans le profil ou le système).
    pub drive_scoped: bool,
    /// Proposée seulement pour un disque autre que celui du système.
    pub other_drives_only: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanRequest {
    pub categories: Vec<String>,
    #[serde(default)]
    pub project_root: Option<String>,
    /// Moteur demandé : `mole` pour l'analyse complète Mole, sinon moteur natif.
    #[serde(default)]
    pub engine: Option<String>,
    /// Disque visé par les catégories liées à un disque (ex. `E:\`). Absent : disque système.
    #[serde(default)]
    pub drive: Option<String>,
}

/// Élément d'un plan : fichier (revalidé par taille/date) ou dossier entier.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanItem {
    pub path: PathBuf,
    pub size: u64,
    pub modified: Option<u64>,
    pub is_dir: bool,
    /// Racine autorisée dont l'élément doit rester un descendant au moment d'exécuter.
    pub root: PathBuf,
    /// Fichier témoin qui doit toujours exister à côté (ex. package.json pour node_modules).
    #[serde(default)]
    pub marker: Option<PathBuf>,
    /// Ne jamais retirer les dossiers parents devenus vides (racine large, ex. profil).
    #[serde(default)]
    pub keep_parents: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanCategory {
    pub id: String,
    pub requires_admin: bool,
    pub items: Vec<PlanItem>,
    pub total_bytes: u64,
    pub skipped_recent: u64,
    pub skipped_inaccessible: u64,
    /// Corbeille imposée (ex. résidus d'applications).
    pub force_trash: bool,
    /// Suppression définitive imposée : contenu de la Corbeille elle-même, fichiers parasites
    /// d'un disque externe (souvent sans Corbeille).
    #[serde(default)]
    pub permanent: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActionPlan {
    pub id: String,
    pub schema_version: u32,
    pub engine: String,
    pub kind: String,
    pub title: String,
    pub created_at: i64,
    pub categories: Vec<PlanCategory>,
}

impl ActionPlan {
    pub fn total_bytes(&self) -> u64 {
        self.categories.iter().map(|c| c.total_bytes).sum()
    }
    pub fn total_items(&self) -> u64 {
        self.categories.iter().map(|c| c.items.len() as u64).sum()
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemSample {
    pub path: String,
    pub size: u64,
    pub is_dir: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CategorySummary {
    pub id: String,
    pub requires_admin: bool,
    pub total_bytes: u64,
    pub item_count: u64,
    pub skipped_recent: u64,
    pub skipped_inaccessible: u64,
    pub force_trash: bool,
    pub permanent: bool,
    pub samples: Vec<ItemSample>,
}

/// Résumé d'un plan envoyé à l'interface (le plan complet reste dans le Core).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanSummary {
    pub plan_id: String,
    pub schema_version: u32,
    pub engine: String,
    pub kind: String,
    pub created_at: i64,
    pub total_bytes: u64,
    pub total_items: u64,
    pub categories: Vec<CategorySummary>,
}

const SAMPLE_LIMIT: usize = 40;

impl From<&ActionPlan> for PlanSummary {
    fn from(p: &ActionPlan) -> Self {
        let categories = p
            .categories
            .iter()
            .map(|c| {
                let mut idx: Vec<usize> = (0..c.items.len()).collect();
                idx.sort_by(|a, b| c.items[*b].size.cmp(&c.items[*a].size));
                let samples = idx
                    .into_iter()
                    .take(SAMPLE_LIMIT)
                    .map(|i| ItemSample {
                        path: c.items[i].path.display().to_string(),
                        size: c.items[i].size,
                        is_dir: c.items[i].is_dir,
                    })
                    .collect();
                CategorySummary {
                    id: c.id.clone(),
                    requires_admin: c.requires_admin,
                    total_bytes: c.total_bytes,
                    item_count: c.items.len() as u64,
                    skipped_recent: c.skipped_recent,
                    skipped_inaccessible: c.skipped_inaccessible,
                    force_trash: c.force_trash,
                    permanent: c.permanent,
                    samples,
                }
            })
            .collect();
        PlanSummary {
            plan_id: p.id.clone(),
            schema_version: p.schema_version,
            engine: p.engine.clone(),
            kind: p.kind.clone(),
            created_at: p.created_at,
            total_bytes: p.total_bytes(),
            total_items: p.total_items(),
            categories,
        }
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExecuteRequest {
    pub plan_id: String,
    pub categories: Vec<String>,
    #[serde(default)]
    pub excluded_paths: Vec<String>,
    pub use_trash: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemError {
    pub path: String,
    pub reason: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ResultStatus {
    Completed,
    Partial,
    Cancelled,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActionResult {
    pub plan_id: String,
    pub status: ResultStatus,
    pub estimated_bytes: u64,
    pub freed_bytes: u64,
    pub deleted: u64,
    pub skipped: u64,
    pub failed: u64,
    pub trashed: bool,
    pub duration_ms: u64,
    pub errors: Vec<ItemError>,
}

impl ActionResult {
    pub fn empty(plan_id: &str, trashed: bool) -> Self {
        Self {
            plan_id: plan_id.to_string(),
            status: ResultStatus::Completed,
            estimated_bytes: 0,
            freed_bytes: 0,
            deleted: 0,
            skipped: 0,
            failed: 0,
            trashed,
            duration_ms: 0,
            errors: Vec::new(),
        }
    }

    pub fn merge(&mut self, other: ActionResult) {
        self.estimated_bytes += other.estimated_bytes;
        self.freed_bytes += other.freed_bytes;
        self.deleted += other.deleted;
        self.skipped += other.skipped;
        self.failed += other.failed;
        for e in other.errors {
            if self.errors.len() < 200 {
                self.errors.push(e);
            }
        }
        if other.status == ResultStatus::Cancelled {
            self.status = ResultStatus::Cancelled;
        }
    }

    pub fn finalize_status(&mut self) {
        if self.status == ResultStatus::Cancelled {
            return;
        }
        self.status = if self.failed == 0 {
            ResultStatus::Completed
        } else if self.deleted > 0 {
            ResultStatus::Partial
        } else {
            ResultStatus::Failed
        };
    }
}

/// Capacité d'un moteur, activée ou non, avec la raison le cas échéant.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Capability {
    pub id: String,
    pub enabled: bool,
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineInfo {
    pub id: String,
    pub name: String,
    pub version: Option<String>,
    pub available: bool,
    pub status: String,
    pub location: Option<String>,
    pub license: String,
    pub provenance: Option<serde_json::Value>,
    pub capabilities: Vec<Capability>,
}
