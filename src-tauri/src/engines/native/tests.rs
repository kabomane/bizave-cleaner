//! Tests avec données temporaires uniquement : aucun fichier réel n'est touché.
use std::fs;
use std::path::Path;

use super::targets::{CleanTarget, TargetMode};
use super::*;
use crate::app_core::types::{CategoryGroup, ExecuteRequest, ResultStatus, Risk, ScanRequest};

fn target(id: &'static str, root: &Path, mode: TargetMode) -> CleanTarget {
    CleanTarget {
        id,
        group: CategoryGroup::Clean,
        risk: Risk::Low,
        requires_admin: false,
        min_age_hours: 0,
        mode,
        roots: if mode == TargetMode::Files { vec![root.to_path_buf()] } else { vec![] },
    }
}

fn req(plan: &ActionPlan, ids: &[&str]) -> ExecuteRequest {
    ExecuteRequest {
        plan_id: plan.id.clone(),
        categories: ids.iter().map(|s| s.to_string()).collect(),
        excluded_paths: vec![],
        use_trash: false,
    }
}

#[test]
fn scan_lists_files_without_deleting() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("cache");
    fs::create_dir_all(root.join("sub")).unwrap();
    fs::write(root.join("a.bin"), vec![0u8; 100]).unwrap();
    fs::write(root.join("sub/b.bin"), vec![0u8; 50]).unwrap();

    let eng = NativeEngine::with_targets(vec![target("t", &root, TargetMode::Files)]);
    let plan = eng
        .scan(&ScanRequest { categories: vec!["t".into()], project_root: None, engine: None, drive: None }, &ScanOptions::default(), &JobContext::detached())
        .unwrap();
    assert_eq!(plan.total_items(), 2);
    assert_eq!(plan.total_bytes(), 150);
    assert!(root.join("a.bin").exists());
}

#[test]
fn execute_only_deletes_plan_items_and_skips_changed() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("cache");
    fs::create_dir_all(root.join("sub")).unwrap();
    fs::write(root.join("a.bin"), vec![0u8; 100]).unwrap();
    fs::write(root.join("sub/b.bin"), vec![0u8; 50]).unwrap();

    let eng = NativeEngine::with_targets(vec![target("t", &root, TargetMode::Files)]);
    let ctx = JobContext::detached();
    let plan = eng
        .scan(&ScanRequest { categories: vec!["t".into()], project_root: None, engine: None, drive: None }, &ScanOptions::default(), &ctx)
        .unwrap();

    // Modifié après l'analyse → doit être conservé.
    fs::write(root.join("a.bin"), vec![0u8; 120]).unwrap();
    // Créé après l'analyse → hors plan → doit être conservé.
    fs::write(root.join("new.bin"), b"x").unwrap();

    let r = eng.execute(&plan, &req(&plan, &["t"]), &ctx).unwrap();
    assert_eq!(r.deleted, 1);
    assert_eq!(r.skipped, 1);
    assert_eq!(r.status, ResultStatus::Completed);
    assert!(root.join("a.bin").exists());
    assert!(root.join("new.bin").exists());
    assert!(!root.join("sub/b.bin").exists());
    assert!(!root.join("sub").exists(), "le dossier vide est retiré");
    assert!(root.exists(), "la racine n'est jamais supprimée");
}

#[test]
fn exclusions_are_respected() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("cache");
    fs::create_dir_all(root.join("keep")).unwrap();
    fs::write(root.join("keep/k.bin"), b"k").unwrap();
    fs::write(root.join("x.bin"), b"x").unwrap();

    let eng = NativeEngine::with_targets(vec![target("t", &root, TargetMode::Files)]);
    let opts = ScanOptions { exclusions: vec![root.join("keep")] };
    let plan = eng
        .scan(&ScanRequest { categories: vec!["t".into()], project_root: None, engine: None, drive: None }, &opts, &JobContext::detached())
        .unwrap();
    assert_eq!(plan.total_items(), 1);
}

#[test]
fn project_artifacts_require_marker() {
    let dir = tempfile::tempdir().unwrap();
    let proj = dir.path().join("projects");
    fs::create_dir_all(proj.join("web/node_modules/lib")).unwrap();
    fs::write(proj.join("web/package.json"), b"{}").unwrap();
    fs::write(proj.join("web/node_modules/lib/i.js"), vec![0u8; 10]).unwrap();
    // Sans Cargo.toml : ce « target » n'est pas un artefact.
    fs::create_dir_all(proj.join("docs/target")).unwrap();
    fs::write(proj.join("docs/target/important.txt"), b"x").unwrap();

    let eng = NativeEngine::with_targets(vec![target("p", &proj, TargetMode::ProjectArtifacts)]);
    let ctx = JobContext::detached();
    let plan = eng
        .scan(
            &ScanRequest { categories: vec!["p".into()], project_root: Some(proj.display().to_string()), engine: None, drive: None },
            &ScanOptions::default(),
            &ctx,
        )
        .unwrap();
    assert_eq!(plan.total_items(), 1);
    assert_eq!(plan.total_bytes(), 10);

    // Le témoin disparaît entre l'analyse et l'exécution → rien n'est supprimé.
    fs::remove_file(proj.join("web/package.json")).unwrap();
    let r = eng.execute(&plan, &req(&plan, &["p"]), &ctx).unwrap();
    assert_eq!(r.deleted, 0);
    assert!(proj.join("web/node_modules").exists());
    assert!(proj.join("docs/target/important.txt").exists());
}

#[test]
fn cancelled_job_stops() {
    use std::sync::atomic::AtomicBool;
    use std::sync::Arc;
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("c");
    fs::create_dir_all(&root).unwrap();
    fs::write(root.join("a"), b"a").unwrap();
    let eng = NativeEngine::with_targets(vec![target("t", &root, TargetMode::Files)]);
    let ctx = JobContext::new("j".into(), Arc::new(AtomicBool::new(true)), Arc::new(|_: &crate::app_core::jobs::JobProgress| {}));
    let r = eng.scan(&ScanRequest { categories: vec!["t".into()], project_root: None, engine: None, drive: None }, &ScanOptions::default(), &ctx);
    assert!(matches!(r, Err(AppError::Cancelled)));
}

#[test]
fn drive_junk_is_matched_by_name_and_keeps_parents() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    fs::create_dir_all(d.join("Photos/2024")).unwrap();
    fs::create_dir_all(d.join(".Spotlight-V100/Store")).unwrap();
    fs::create_dir_all(d.join("Docs/.Spotlight-V100")).unwrap(); // pas à la racine : ignoré
    fs::create_dir_all(d.join("FOUND.000")).unwrap();
    fs::create_dir_all(d.join("FOUND.ABC")).unwrap(); // pas un dossier chkdsk
    fs::write(d.join("FOUND.000/FILE0000.CHK"), vec![0u8; 30]).unwrap();
    fs::write(d.join("Photos/.DS_Store"), vec![0u8; 10]).unwrap();
    fs::write(d.join("Photos/._img.jpg"), vec![0u8; 4]).unwrap();
    fs::write(d.join("Photos/img.jpg"), vec![0u8; 999]).unwrap();
    fs::write(d.join("Photos/2024/Thumbs.db"), vec![0u8; 20]).unwrap();
    fs::write(d.join(".Spotlight-V100/Store/x"), vec![0u8; 7]).unwrap();

    let cats = scan::scan_drive_junk(
        &["drive_mac_junk", "drive_thumbs", "drive_chkdsk"],
        d,
        &ScanOptions::default(),
        &JobContext::detached(),
    )
    .unwrap();
    let names = |i: usize| -> Vec<String> {
        let mut v: Vec<String> = cats[i].items.iter().map(|x| x.path.file_name().unwrap().to_string_lossy().into()).collect();
        v.sort();
        v
    };
    assert_eq!(names(0), vec![".DS_Store", ".Spotlight-V100", "._img.jpg"]);
    assert_eq!(names(1), vec!["Thumbs.db"]);
    assert_eq!(names(2), vec!["FOUND.000"]);
    assert_eq!(cats[0].total_bytes, 10 + 4 + 7);
    assert!(cats.iter().all(|c| c.permanent && c.items.iter().all(|i| i.keep_parents)));

    // Exécution (même avec Corbeille demandée : suppression définitive imposée).
    let plan = ActionPlan {
        id: "p".into(),
        schema_version: SCHEMA_VERSION,
        engine: ENGINE_ID.into(),
        kind: "clean".into(),
        title: String::new(),
        created_at: 0,
        categories: cats,
    };
    let mut r = req(&plan, &["drive_mac_junk", "drive_thumbs"]);
    r.use_trash = true;
    let res = NativeEngine::with_targets(vec![]).execute(&plan, &r, &JobContext::detached()).unwrap();
    assert_eq!(res.deleted, 4);
    assert!(!d.join("Photos/.DS_Store").exists());
    assert!(d.join("Photos/img.jpg").exists());
    assert!(d.join("Photos/2024").is_dir()); // dossier devenu vide conservé
    assert!(d.join("FOUND.000").is_dir()); // catégorie non sélectionnée
}

#[cfg(windows)]
#[test]
fn current_user_sid_is_readable() {
    let sid = crate::platforms::current_user_sid().expect("SID");
    assert!(sid.starts_with("S-1-5-"), "{sid}");
}
