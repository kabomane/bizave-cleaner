//! Analyse sans suppression.
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::app_core::types::{PlanCategory, PlanItem};
use crate::app_core::{AppError, AppResult, JobContext};
use crate::engines::ScanOptions;
use crate::security::{is_excluded, is_protected, is_reparse, modified_secs};

use super::targets::{
    CleanTarget, ARTIFACT_RULES, DRIVE_SKIP_DIRS, MAC_JUNK_FILES, MAC_JUNK_ROOT_DIRS, SKIP_DIR_NAMES, THUMB_FILES,
};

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
        permanent: false,
    })
}

fn drive_category(id: &str, items: Vec<PlanItem>, inaccessible: u64) -> PlanCategory {
    PlanCategory {
        id: id.into(),
        requires_admin: false,
        total_bytes: items.iter().map(|i| i.size).sum(),
        items,
        skipped_recent: 0,
        skipped_inaccessible: inaccessible,
        force_trash: false,
        permanent: true,
    }
}

/// Contenu de la Corbeille de l'utilisateur courant sur `drive` (`$Recycle.Bin\<SID>`).
/// Suppression définitive : c'est la Corbeille elle-même. Les dossiers des autres comptes
/// ne sont jamais touchés.
pub fn scan_recycle_bin(t: &CleanTarget, drive: &Path, opts: &ScanOptions, ctx: &JobContext) -> AppResult<PlanCategory> {
    let mut items = Vec::new();
    let mut inaccessible = 0;
    #[cfg(windows)]
    if let Some(sid) = crate::platforms::current_user_sid() {
        let bin = drive.join("$Recycle.Bin").join(sid);
        let usable = fs::symlink_metadata(&bin).map(|m| m.is_dir() && !is_reparse(&m)).unwrap_or(false);
        if usable && !is_excluded(&bin, &opts.exclusions) {
            match fs::read_dir(&bin) {
                Ok(rd) => {
                    for e in rd.flatten() {
                        ctx.check()?;
                        let p = e.path();
                        if e.file_name().eq_ignore_ascii_case("desktop.ini") {
                            continue;
                        }
                        let Ok(m) = fs::symlink_metadata(&p) else {
                            inaccessible += 1;
                            continue;
                        };
                        if is_reparse(&m) {
                            continue;
                        }
                        let size = if m.is_dir() { dir_size(&p, ctx)?.0 } else { m.len() };
                        items.push(PlanItem {
                            path: p,
                            size,
                            modified: modified_secs(&m),
                            is_dir: m.is_dir(),
                            root: bin.clone(),
                            marker: None,
                            keep_parents: true,
                        });
                        ctx.progress("scan", items.len() as u64, 0, 0, Some(t.id.to_string()));
                    }
                }
                Err(_) => inaccessible += 1,
            }
        }
    }
    #[cfg(not(windows))]
    let _ = (drive, opts);
    Ok(drive_category(t.id, items, inaccessible))
}

fn junk_kind(ids: &[&str], name: &str, is_dir: bool, at_root: bool) -> Option<usize> {
    let eq = |list: &[&str]| list.iter().any(|n| n.eq_ignore_ascii_case(name));
    ids.iter().position(|id| match *id {
        "drive_mac_junk" => {
            if is_dir {
                at_root && eq(MAC_JUNK_ROOT_DIRS)
            } else {
                eq(MAC_JUNK_FILES) || (name.starts_with("._") && name.len() > 2)
            }
        }
        "drive_thumbs" => !is_dir && eq(THUMB_FILES),
        // Fragments récupérés par chkdsk : dossiers FOUND.000 à FOUND.999 à la racine.
        "drive_chkdsk" => {
            is_dir
                && at_root
                && name.len() == 9
                && name.is_ascii()
                && name[..6].eq_ignore_ascii_case("FOUND.")
                && name[6..].bytes().all(|b| b.is_ascii_digit())
        }
        _ => false,
    })
}

/// Parcourt une seule fois le disque et répartit les fichiers parasites entre les catégories
/// demandées. Les dossiers parents ne sont jamais retirés (`keep_parents`).
pub fn scan_drive_junk(ids: &[&str], drive: &Path, opts: &ScanOptions, ctx: &JobContext) -> AppResult<Vec<PlanCategory>> {
    let mut found: Vec<Vec<PlanItem>> = ids.iter().map(|_| Vec::new()).collect();
    let mut inaccessible = 0u64;
    let mut seen = 0u64;
    let mut bytes = 0u64;
    let mut stack: Vec<(PathBuf, u32)> = vec![(drive.to_path_buf(), 0)];
    while let Some((dir, depth)) = stack.pop() {
        ctx.check()?;
        let Ok(rd) = fs::read_dir(&dir) else {
            inaccessible += 1;
            continue;
        };
        for e in rd.flatten() {
            let p = e.path();
            let Ok(m) = fs::symlink_metadata(&p) else {
                inaccessible += 1;
                continue;
            };
            if is_reparse(&m) || is_excluded(&p, &opts.exclusions) {
                continue;
            }
            let name = e.file_name().to_string_lossy().to_string();
            let is_dir = m.is_dir();
            if let Some(k) = junk_kind(ids, &name, is_dir, depth == 0) {
                if is_protected(&p) {
                    continue;
                }
                let size = if is_dir { dir_size(&p, ctx)?.0 } else { m.len() };
                bytes += size;
                found[k].push(PlanItem {
                    path: p,
                    size,
                    modified: modified_secs(&m),
                    is_dir,
                    root: drive.to_path_buf(),
                    marker: None,
                    keep_parents: true,
                });
                continue;
            }
            if is_dir && depth < 64 && !DRIVE_SKIP_DIRS.iter().any(|s| s.eq_ignore_ascii_case(&name)) {
                stack.push((p, depth + 1));
            }
        }
        seen += 1;
        if seen % 64 == 0 {
            ctx.progress("scan", found.iter().map(|f| f.len() as u64).sum(), 0, bytes, Some(dir.display().to_string()));
        }
    }
    Ok(ids
        .iter()
        .zip(found)
        .map(|(id, items)| drive_category(id, items, inaccessible))
        .collect())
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
        permanent: false,
    })
}
