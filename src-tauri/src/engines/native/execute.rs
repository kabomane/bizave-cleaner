//! Exécution d'un plan validé. Chaque élément est revalidé juste avant suppression ;
//! tout écart avec l'analyse (taille, date, lien, sortie de périmètre) l'écarte.
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use crate::app_core::types::{ActionPlan, ActionResult, ExecuteRequest, ItemError, PlanCategory, PlanItem};
use crate::app_core::{AppResult, JobContext};
use crate::security::{
    is_excluded, is_protected, is_reparse, is_strictly_within, modified_secs, remove_file_force,
    safe_remove_dir_all, ContainmentChecker,
};

const TRASH_BATCH: usize = 200;
const MAX_ERRORS: usize = 200;

enum Check {
    Ok,
    Skip(&'static str),
}

fn revalidate(item: &PlanItem, checker: &mut ContainmentChecker) -> Check {
    if is_protected(&item.path) {
        return Check::Skip("protected");
    }
    if !checker.contains(&item.path, &item.root) {
        return Check::Skip("out_of_scope");
    }
    let meta = match fs::symlink_metadata(&item.path) {
        Ok(m) => m,
        Err(_) => return Check::Skip("missing"),
    };
    if is_reparse(&meta) {
        return Check::Skip("link");
    }
    if item.is_dir {
        if !meta.is_dir() {
            return Check::Skip("changed");
        }
        if let Some(mk) = &item.marker {
            if !mk.is_file() {
                return Check::Skip("marker_missing");
            }
        }
    } else {
        if !meta.is_file() {
            return Check::Skip("changed");
        }
        if meta.len() != item.size || modified_secs(&meta) != item.modified {
            return Check::Skip("changed");
        }
    }
    Check::Ok
}

struct Exec<'a> {
    ctx: &'a JobContext,
    result: ActionResult,
    done: u64,
    total: u64,
    pruned_parents: BTreeSet<(usize, PathBuf, PathBuf)>,
}

impl Exec<'_> {
    fn err(&mut self, path: &Path, reason: String) {
        self.result.failed += 1;
        if self.result.errors.len() < MAX_ERRORS {
            self.result.errors.push(ItemError { path: path.display().to_string(), reason });
        }
    }

    fn ok(&mut self, item: &PlanItem) {
        self.result.deleted += 1;
        self.result.freed_bytes += item.size;
        if !item.is_dir && !item.keep_parents {
            if let Some(parent) = item.path.parent() {
                let depth = parent.components().count();
                self.pruned_parents
                    .insert((depth, parent.to_path_buf(), item.root.clone()));
            }
        }
    }

    fn tick(&mut self) {
        self.done += 1;
        self.ctx
            .progress("execute", self.done, self.total, self.result.freed_bytes, None);
    }
}

fn trash_batch(ex: &mut Exec, batch: &mut Vec<&PlanItem>) {
    if batch.is_empty() {
        return;
    }
    let paths: Vec<&Path> = batch.iter().map(|i| i.path.as_path()).collect();
    if trash::delete_all(&paths).is_ok() {
        for item in batch.iter() {
            ex.ok(item);
        }
    } else {
        for item in batch.iter() {
            match trash::delete(&item.path) {
                Ok(()) => ex.ok(item),
                Err(e) => ex.err(&item.path, e.to_string()),
            }
        }
    }
    batch.clear();
}

/// Supprime les dossiers devenus vides après suppression, sans jamais dépasser la racine.
fn prune_empty_dirs(parents: &BTreeSet<(usize, PathBuf, PathBuf)>) {
    let mut seen = BTreeSet::new();
    for (_, dir, root) in parents.iter().rev() {
        let mut cur = Some(dir.as_path());
        while let Some(d) = cur {
            if !is_strictly_within(d, root) || is_protected(d) || !seen.insert(d.to_path_buf()) {
                break;
            }
            match fs::symlink_metadata(d) {
                Ok(m) if m.is_dir() && !is_reparse(&m) => {
                    if fs::remove_dir(d).is_err() {
                        break;
                    }
                }
                _ => break,
            }
            cur = d.parent();
        }
    }
}

/// Exécute une catégorie du plan. Utilisé par le moteur et par l'assistant élevé.
pub fn execute_category(
    cat: &PlanCategory,
    excluded: &[PathBuf],
    use_trash: bool,
    ctx: &JobContext,
) -> ActionResult {
    let total = cat.items.len() as u64;
    execute_categories(&[cat], excluded, use_trash, ctx, total)
}

fn execute_categories(
    cats: &[&PlanCategory],
    excluded: &[PathBuf],
    use_trash: bool,
    ctx: &JobContext,
    total: u64,
) -> ActionResult {
    let start = Instant::now();
    let mut ex = Exec {
        ctx,
        result: ActionResult::empty("", use_trash),
        done: 0,
        total,
        pruned_parents: BTreeSet::new(),
    };
    let mut checker = ContainmentChecker::new();
    ctx.progress_now("execute", 0, total, 0, None);

    'outer: for cat in cats {
        let trash_mode = !cat.permanent && (use_trash || cat.force_trash);
        let mut batch: Vec<&PlanItem> = Vec::new();
        ex.result.estimated_bytes += cat.total_bytes;
        for item in &cat.items {
            if ctx.is_cancelled() {
                trash_batch(&mut ex, &mut batch);
                ex.result.status = crate::app_core::types::ResultStatus::Cancelled;
                break 'outer;
            }
            if is_excluded(&item.path, excluded) {
                ex.result.skipped += 1;
                ex.tick();
                continue;
            }
            match revalidate(item, &mut checker) {
                Check::Skip(_) => {
                    ex.result.skipped += 1;
                }
                Check::Ok => {
                    if trash_mode {
                        if item.is_dir {
                            match trash::delete(&item.path) {
                                Ok(()) => ex.ok(item),
                                Err(e) => ex.err(&item.path, e.to_string()),
                            }
                        } else {
                            batch.push(item);
                            if batch.len() >= TRASH_BATCH {
                                trash_batch(&mut ex, &mut batch);
                            }
                        }
                    } else {
                        let r = if item.is_dir {
                            safe_remove_dir_all(&item.path)
                        } else {
                            remove_file_force(&item.path)
                        };
                        match r {
                            Ok(()) => ex.ok(item),
                            Err(e) => ex.err(&item.path, e.to_string()),
                        }
                    }
                }
            }
            ex.tick();
        }
        trash_batch(&mut ex, &mut batch);
    }

    prune_empty_dirs(&ex.pruned_parents);
    let mut result = ex.result;
    result.trashed = use_trash;
    result.duration_ms = start.elapsed().as_millis() as u64;
    result.finalize_status();
    ctx.progress_now("execute", total, total, result.freed_bytes, None);
    result
}

/// Exécute les catégories sélectionnées d'un plan, hors catégories administrateur
/// (déléguées à l'assistant élevé par l'appelant).
pub fn execute_plan(
    plan: &ActionPlan,
    req: &ExecuteRequest,
    ctx: &JobContext,
    only_admin: Option<bool>,
) -> AppResult<ActionResult> {
    let excluded: Vec<PathBuf> = req.excluded_paths.iter().map(PathBuf::from).collect();
    let cats: Vec<&PlanCategory> = plan
        .categories
        .iter()
        .filter(|c| req.categories.contains(&c.id))
        .filter(|c| only_admin.map(|a| c.requires_admin == a).unwrap_or(true))
        .collect();
    let total = cats.iter().map(|c| c.items.len() as u64).sum();
    let mut r = execute_categories(&cats, &excluded, req.use_trash, ctx, total);
    r.plan_id = plan.id.clone();
    Ok(r)
}
