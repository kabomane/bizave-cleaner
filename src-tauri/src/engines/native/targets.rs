use std::path::PathBuf;

use crate::app_core::types::{CategoryGroup, Risk};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetMode {
    /// Fichiers contenus dans des racines connues (caches, temporaires).
    Files,
    /// Dossiers d'artefacts reconstruisibles repérés sous un dossier choisi par l'utilisateur.
    ProjectArtifacts,
}

#[derive(Debug, Clone)]
pub struct CleanTarget {
    pub id: &'static str,
    pub group: CategoryGroup,
    pub risk: Risk,
    pub requires_admin: bool,
    pub min_age_hours: u64,
    pub mode: TargetMode,
    pub roots: Vec<PathBuf>,
}

/// Règle d'artefact : nom du dossier et fichiers témoins dont l'un doit exister à côté.
pub struct ArtifactRule {
    pub dir_name: &'static str,
    pub markers: &'static [&'static str],
}

pub const ARTIFACT_RULES: &[ArtifactRule] = &[
    ArtifactRule { dir_name: "node_modules", markers: &["package.json"] },
    ArtifactRule { dir_name: "target", markers: &["Cargo.toml"] },
    ArtifactRule { dir_name: ".next", markers: &["package.json"] },
    ArtifactRule { dir_name: ".nuxt", markers: &["package.json"] },
    ArtifactRule { dir_name: ".svelte-kit", markers: &["package.json"] },
    ArtifactRule { dir_name: ".turbo", markers: &["package.json"] },
    ArtifactRule { dir_name: ".parcel-cache", markers: &["package.json"] },
    ArtifactRule { dir_name: "build", markers: &["build.gradle", "build.gradle.kts"] },
    ArtifactRule { dir_name: ".gradle", markers: &["settings.gradle", "settings.gradle.kts", "build.gradle", "build.gradle.kts"] },
    ArtifactRule { dir_name: "__pycache__", markers: &[] },
    ArtifactRule { dir_name: ".pytest_cache", markers: &[] },
    ArtifactRule { dir_name: ".mypy_cache", markers: &[] },
    ArtifactRule { dir_name: ".ruff_cache", markers: &[] },
];

/// Dossiers jamais parcourus lors de la recherche d'artefacts.
pub const SKIP_DIR_NAMES: &[&str] = &[
    ".git", ".hg", ".svn", "AppData", "$Recycle.Bin", "System Volume Information",
    "Windows", "Program Files", "Program Files (x86)", "ProgramData", "Library", ".cargo", ".rustup",
];
