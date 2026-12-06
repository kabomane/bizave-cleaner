//! Analyse sans suppression.
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::app_core::types::{PlanCategory, PlanItem};
use crate::app_core::{AppError, AppResult, JobContext};
use crate::engines::ScanOptions;
use crate::security::{is_excluded, is_protected, is_reparse, modified_secs};

use super::targets::{CleanTarget, ARTIFACT_RULES, SKIP_DIR_NAMES};

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[derive(Default)]
struct Counters {
    files: u64,
    bytes: u64,
    recent: u64,
    inaccessible: u64,
}

/// Parcourt les racines d'une catégorie et liste les fichiers éligibles.
/// Les liens symboliques et jonctions ne sont ni suivis ni listés.
pub fn scan_files(t: &CleanTarget, opts: &ScanOptions, ctx: &JobContext) -> AppResult<PlanCategory> {
    let cutoff = now_secs().saturating_sub(t.min_age_hours * 3600);
    let mut items = Vec::new();
    let mut c = Counters::default();

    for root in &t.roots {
        if is_excluded(root, &opts.exclusions) {
            continue;
        }
        let Ok(meta) = fs::symlink_metadata(root) else { continue };
        if is_reparse(&meta) || !meta.is_dir() {
            continue;
        }
        let mut stack: Vec<PathBuf> = vec![root.clone()];
        while let Some(dir) = stack.pop() {
            ctx.check()?;
            let rd = match fs::read_dir(&dir) {
                Ok(rd) => rd,
                Err(_) => {
                    c.inaccessible += 1;
                    continue;
                }
            };
            for entry in rd.flatten() {
                let p = entry.path();
                let Ok(m) = fs::symlink_metadata(&p) else {
                    c.inaccessible += 1;
                    continue;
                };
                if is_reparse(&m) || is_excluded(&p, &opts.exclusions) {
                    continue;
                }
                if m.is_dir() {
                    stack.push(p);
                    continue;
                }
                if !m.is_file() {
                    continue;
                }
                let modified = modified_secs(&m);
                if t.min_age_hours > 0 && modified.map(|s| s > cutoff).unwrap_or(true) {
                    c.recent += 1;
                    continue;
                }
                c.files += 1;
                c.bytes += m.len();
                items.push(PlanItem {
                    path: p,
                    size: m.len(),
                    modified,
                    is_dir: false,
                    root: root.clone(),
                    marker: None,
                    keep_parents: false,
                });
                ctx.progress("scan", c.files, 0, c.bytes, Some(t.id.to_string()));
            }
        }
    }

    Ok(PlanCategory {
        id: t.id.into(),
        requires_admin: t.requires_admin,
        total_bytes: c.bytes,
        items,
        skipped_recent: c.recent,
        skipped_inaccessible: c.inaccessible,
        force_trash: false,
    })
}

/// Taille d'un dossier sans suivre les liens. Retourne (octets, fichiers).
pub fn dir_size(path: &Path, ctx: &JobContext) -> AppResult<(u64, u64)> {
    let mut bytes = 0u64;
    let mut files = 0u64;
    let mut stack = vec![path.to_path_buf()];
    while let Some(d) = stack.pop() {
        ctx.check()?;
        let Ok(rd) = fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let Ok(m) = fs::symlink_metadata(e.path()) else { continue };
            if is_reparse(&m) {
                continue;
            }
            if m.is_dir() {
                stack.push(e.path());
            } else {
                bytes += m.len();
                files += 1;
            }
        }
    }
    Ok((bytes, files))
}

/// Valide un dossier racine choisi par l'utilisateur pour la recherche d'artefacts.
pub fn validate_project_root(root: &Path) -> AppResult<PathBuf> {
    if !root.is_absolute() {
        return Err(AppError::PathRejected(root.display().to_string()));
    }
    let meta = fs::symlink_metadata(root).map_err(|_| AppError::NotFound(root.display().to_string()))?;
    if !meta.is_dir() || is_reparse(&meta) {
        return Err(AppError::PathRejected(root.display().to_string()));
    }
    #[cfg(windows)]
    {
        let win = crate::platforms::windows_dir();
        if crate::security::is_same_or_within(root, &win) {
            return Err(AppError::PathRejected(root.display().to_string()));
        }
    }
    Ok(root.to_path_buf())
}

/// Repère les dossiers d'artefacts reconstruisibles (node_modules, target…) sous `root`.
/// Chaque artefact exige un fichier témoin voisin, revérifié au moment d'exécuter.
pub fn scan_projects(t: &CleanTarget, root: &Path, opts: &ScanOptions, ctx: &JobContext) -> AppResult<PlanCategory> {
    let root = validate_project_root(root)?;
    let mut items = Vec::new();
    let mut total = 0u64;
    let mut inaccessible = 0u64;
    let mut visited = 0u64;
    let mut stack: Vec<(PathBuf, u32)> = vec![(root.clone(), 0)];

    while let Some((dir, depth)) = stack.pop() {
        ctx.check()?;
        visited += 1;
        let rd = match fs::read_dir(&dir) {
            Ok(rd) => rd,
            Err(_) => {
                inaccessible += 1;
                continue;
            }
        };
        for e in rd.flatten() {
            let p = e.path();
            let Ok(m) = fs::symlink_metadata(&p) else { continue };
            if !m.is_dir() || is_reparse(&m) || is_excluded(&p, &opts.exclusions) {
                continue;
            }
            let name = e.file_name().to_string_lossy().to_string();
            if SKIP_DIR_NAMES.iter().any(|s| s.eq_ignore_ascii_case(&name)) {
                continue;
            }
            if let Some(rule) = ARTIFACT_RULES.iter().find(|r| r.dir_name == name) {
                let marker = rule
                    .markers
                    .iter()
                    .map(|mk| dir.join(mk))
                    .find(|mk| mk.is_file());
                if rule.markers.is_empty() || marker.is_some() {
                    if is_protected(&p) {
                        continue;
                    }
                    let (bytes, _) = dir_size(&p, ctx)?;
                    total += bytes;
                    items.push(PlanItem {
                        path: p,
                        size: bytes,
                        modified: modified_secs(&m),
                        is_dir: true,
                        root: root.clone(),
                        marker,
                        keep_parents: false,
                    });
                    ctx.progress("scan", items.len() as u64, 0, total, Some(dir.display().to_string()));
                    continue;
                }
            }
            if depth < 12 {
                stack.push((p, depth + 1));
            }
        }
        ctx.progress("scan", items.len() as u64, 0, total, Some(format!("{visited}")));
    }

    Ok(PlanCategory {
        id: t.id.into(),
        requires_admin: false,
        total_bytes: total,
        items,
        skipped_recent: 0,
        skipped_inaccessible: inaccessible,
        force_trash: false,
    })
}
