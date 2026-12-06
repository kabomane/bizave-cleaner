//! Commandes IPC typées. Aucune commande générique : chaque opération est explicite,
//! et les chemins destructifs proviennent toujours d'un plan stocké dans le Core.
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use parking_lot::Mutex;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::analyzer::{self, Analysis, NodeView};
use crate::apps::{self, AppEntry, UninstallOutcome};
use crate::app_core::types::{
    ActionPlan, ActionResult, CategoryInfo, EngineInfo, ExecuteRequest, PlanSummary, ResultStatus, ScanRequest,
    SCHEMA_VERSION,
};
use crate::app_core::{AppError, AppResult, JobContext, JobRegistry};
use crate::data::{Db, Operation, Profile, Settings};
use crate::engines::mole::{MoleEngine, MolePreview};
use crate::engines::native::NativeEngine;
use crate::engines::{MaintenanceEngine, ScanOptions};
use crate::platforms;
use crate::system::{self, DiskInfo, Monitor, SystemSnapshot};
use crate::updates::{self, UpdateStatus};

const PLAN_TTL: Duration = Duration::from_secs(30 * 60);

pub struct AppState {
    pub db: Db,
    pub native: NativeEngine,
    pub resource_dir: Option<PathBuf>,
    pub data_dir: PathBuf,
    pub plans: Mutex<HashMap<String, (Instant, ActionPlan)>>,
    pub jobs: JobRegistry,
    pub analyses: Mutex<Vec<Arc<Analysis>>>,
    pub monitor: Mutex<Monitor>,
    pub portable: bool,
}

impl AppState {
    pub fn new(db: Db, resource_dir: Option<PathBuf>, data_dir: PathBuf, portable: bool) -> Self {
        Self {
            db,
            native: NativeEngine::new(),
            resource_dir,
            data_dir,
            plans: Mutex::new(HashMap::new()),
            jobs: JobRegistry::default(),
            analyses: Mutex::new(Vec::new()),
            monitor: Mutex::new(Monitor::new()),
            portable,
        }
    }

    fn mole(&self) -> MoleEngine {
        MoleEngine::new(self.resource_dir.clone(), Some(self.data_dir.clone()), self.db.settings().allow_local_mole)
    }

    fn store_plan(&self, plan: ActionPlan) -> PlanSummary {
        let summary = PlanSummary::from(&plan);
        let mut plans = self.plans.lock();
        plans.retain(|_, (t, _)| t.elapsed() < PLAN_TTL);
        plans.insert(plan.id.clone(), (Instant::now(), plan));
        summary
    }

    fn take_plan(&self, id: &str) -> AppResult<ActionPlan> {
        let (t, plan) = self.plans.lock().remove(id).ok_or(AppError::PlanNotFound)?;
        if t.elapsed() > PLAN_TTL {
            return Err(AppError::PlanNotFound);
        }
        Ok(plan)
    }

    fn exclusions(&self) -> Vec<PathBuf> {
        self.db.settings().exclusions.iter().map(PathBuf::from).collect()
    }
}

fn make_ctx(app: &AppHandle, job_id: &str) -> JobContext {
    let st = app.state::<AppState>();
    let flag = st.jobs.register(job_id);
    let handle = app.clone();
    JobContext::new(
        job_id.to_string(),
        flag,
        Arc::new(move |p: &crate::app_core::jobs::JobProgress| {
            let _ = handle.emit("job://progress", p);
        }),
    )
}

async fn blocking<T, F>(f: F) -> AppResult<T>
where
    T: Send + 'static,
    F: FnOnce() -> AppResult<T> + Send + 'static,
{
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|e| AppError::Other(e.to_string()))?
}

fn now() -> i64 {
    chrono::Utc::now().timestamp()
}

fn record(db: &Db, kind: &str, title: &str, started: i64, r: &ActionResult, engine: &str, categories: &[String]) {
    let details = serde_json::json!({
        "categories": categories,
        "errors": r.errors.iter().take(20).collect::<Vec<_>>(),
    });
    let _ = db.add_operation(&Operation {
        id: 0,
        kind: kind.into(),
        title: title.into(),
        status: serde_json::to_value(r.status).ok().and_then(|v| v.as_str().map(String::from)).unwrap_or_default(),
        engine: engine.into(),
        started_at: started,
        finished_at: now(),
        estimated_bytes: r.estimated_bytes,
        freed_bytes: r.freed_bytes,
        deleted: r.deleted,
        skipped: r.skipped,
        failed: r.failed,
        trashed: r.trashed,
        details: Some(details),
    });
}

// ---------------------------------------------------------------------------------------
// Général
// ---------------------------------------------------------------------------------------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub version: String,
    pub platform: String,
    pub elevated: bool,
    pub schema_version: u32,
    pub data_dir: String,
    pub portable: bool,
}

#[tauri::command]
pub fn app_info(state: State<'_, AppState>) -> AppInfo {
    AppInfo {
        version: env!("CARGO_PKG_VERSION").into(),
        platform: platforms::platform_name().into(),
        elevated: platforms::is_elevated(),
        schema_version: SCHEMA_VERSION,
        data_dir: state.data_dir.display().to_string(),
        portable: state.portable,
    }
}

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> Settings {
    state.db.settings()
}

#[tauri::command]
pub fn save_settings(state: State<'_, AppState>, settings: Settings) -> AppResult<Settings> {
    let mut s = settings;
    s.exclusions.retain(|e| Path::new(e).is_absolute());
    s.exclusions.dedup();
    if !["fr", "en"].contains(&s.language.as_str()) {
        s.language = "fr".into();
    }
    if !["system", "light", "dark"].contains(&s.theme.as_str()) {
        s.theme = "system".into();
    }
    state.db.save_settings(&s)?;
    Ok(s)
}

#[tauri::command]
pub fn cancel_job(state: State<'_, AppState>, job_id: String) -> bool {
    state.jobs.cancel(&job_id)
}

// ---------------------------------------------------------------------------------------
// Nettoyage
// ---------------------------------------------------------------------------------------

#[tauri::command]
pub fn list_categories(state: State<'_, AppState>) -> Vec<CategoryInfo> {
    state.native.categories()
}

#[tauri::command]
pub async fn scan(app: AppHandle, job_id: String, request: ScanRequest) -> AppResult<PlanSummary> {
    let ctx = make_ctx(&app, &job_id);
    let a = app.clone();
    let res = blocking(move || {
        let st = a.state::<AppState>();
        if request.engine.as_deref() == Some(crate::engines::mole::ENGINE_ID) {
            let plan = st.mole().scan_clean(&st.exclusions(), &ctx)?;
            return Ok(st.store_plan(plan));
        }
        let opts = ScanOptions { exclusions: st.exclusions() };
        let mut plan = st.native.scan(&request, &opts, &ctx)?;
        plan.kind = if request.project_root.is_some()
            || request.categories.iter().all(|c| c.starts_with("dev_"))
        {
            "dev".into()
        } else {
            "clean".into()
        };
        Ok(st.store_plan(plan))
    })
    .await;
    app.state::<AppState>().jobs.finish(&job_id);
    res
}

#[tauri::command]
pub fn discard_plan(state: State<'_, AppState>, plan_id: String) {
    state.plans.lock().remove(&plan_id);
}

#[tauri::command]
pub async fn execute(app: AppHandle, job_id: String, request: ExecuteRequest) -> AppResult<ActionResult> {
    let ctx = make_ctx(&app, &job_id);
    let a = app.clone();
    let res = blocking(move || {
        let st = a.state::<AppState>();
        let plan = st.take_plan(&request.plan_id)?;
        let started = now();
        // Seules les catégories présentes dans le plan validé sont exécutables.
        let selected: Vec<String> = request
            .categories
            .iter()
            .filter(|c| plan.categories.iter().any(|pc| &pc.id == *c))
            .cloned()
            .collect();
        if selected.is_empty() {
            return Err(AppError::Invalid("aucune catégorie du plan sélectionnée".into()));
        }
        let req = ExecuteRequest { categories: selected.clone(), ..request };
        let mut result = crate::engines::native::execute::execute_plan(&plan, &req, &ctx, Some(false))?;

        let admin_cats: Vec<_> = plan
            .categories
            .iter()
            .filter(|c| c.requires_admin && selected.contains(&c.id) && !c.items.is_empty())
            .cloned()
            .collect();
        if !admin_cats.is_empty() && !ctx.is_cancelled() {
            if platforms::is_elevated() {
                let mut r2 = crate::engines::native::execute::execute_plan(&plan, &req, &ctx, Some(true))?;
                r2.plan_id.clear();
                result.merge(r2);
            } else {
                #[cfg(windows)]
                {
                    ctx.progress_now("elevation", 0, 0, result.freed_bytes, None);
                    match crate::elevated::delegate(&st.data_dir, admin_cats, req.excluded_paths.clone(), req.use_trash) {
                        Ok(r2) => result.merge(r2),
                        Err(e) => {
                            let skipped: u64 = plan
                                .categories
                                .iter()
                                .filter(|c| c.requires_admin && selected.contains(&c.id))
                                .map(|c| c.items.len() as u64)
                                .sum();
                            result.skipped += skipped;
                            result.errors.push(crate::app_core::types::ItemError {
                                path: "UAC".into(),
                                reason: e.to_string(),
                            });
                        }
                    }
                }
            }
        }
        if result.status != ResultStatus::Cancelled {
            result.finalize_status();
        }
        result.plan_id = plan.id.clone();
        record(&st.db, &plan.kind, &plan.title, started, &result, &plan.engine, &selected);
        Ok(result)
    })
    .await;
    app.state::<AppState>().jobs.finish(&job_id);
    res
}

// ---------------------------------------------------------------------------------------
// Profils et historique
// ---------------------------------------------------------------------------------------

#[tauri::command]
pub fn list_profiles(state: State<'_, AppState>) -> AppResult<Vec<Profile>> {
    state.db.profiles()
}

#[tauri::command]
pub fn save_profile(state: State<'_, AppState>, name: String, group: String, categories: Vec<String>) -> AppResult<i64> {
    let name = name.trim();
    if name.is_empty() || name.len() > 60 {
        return Err(AppError::Invalid("nom de profil".into()));
    }
    state.db.save_profile(name, &group, &categories)
}

#[tauri::command]
pub fn delete_profile(state: State<'_, AppState>, id: i64) -> AppResult<()> {
    state.db.delete_profile(id)
}

#[tauri::command]
pub fn list_history(state: State<'_, AppState>, limit: Option<u32>) -> AppResult<Vec<Operation>> {
    state.db.operations(limit.unwrap_or(200).min(1000))
}

#[tauri::command]
pub fn clear_history(state: State<'_, AppState>) -> AppResult<()> {
    state.db.clear_operations()
}

// ---------------------------------------------------------------------------------------
// Applications
// ---------------------------------------------------------------------------------------

#[tauri::command]
pub async fn list_apps() -> AppResult<Vec<AppEntry>> {
    blocking(apps::list_apps).await
}

#[tauri::command]
pub async fn uninstall_app(app: AppHandle, id: String, name: String) -> AppResult<UninstallOutcome> {
    let a = app.clone();
    blocking(move || {
        let started = now();
        let out = apps::uninstall(&id)?;
        let st = a.state::<AppState>();
        let mut r = ActionResult::empty("", false);
        r.deleted = if out.still_installed { 0 } else { 1 };
        r.status = if out.still_installed { ResultStatus::Cancelled } else { ResultStatus::Completed };
        record(&st.db, "uninstall", &name, started, &r, "system", &[]);
        Ok(out)
    })
    .await
}

#[tauri::command]
pub async fn scan_leftovers(
    app: AppHandle,
    job_id: String,
    name: String,
    publisher: Option<String>,
    install_location: Option<String>,
) -> AppResult<PlanSummary> {
    let ctx = make_ctx(&app, &job_id);
    let a = app.clone();
    let res = blocking(move || {
        let plan = apps::scan_leftovers(&name, publisher.as_deref(), install_location.as_deref(), &ctx)?;
        Ok(a.state::<AppState>().store_plan(plan))
    })
    .await;
    app.state::<AppState>().jobs.finish(&job_id);
    res
}

// ---------------------------------------------------------------------------------------
// Stockage
// ---------------------------------------------------------------------------------------

#[tauri::command]
pub async fn list_drives() -> AppResult<Vec<DiskInfo>> {
    blocking(|| Ok(system::drives())).await
}

#[tauri::command]
pub async fn analyze_path(app: AppHandle, job_id: String, path: String) -> AppResult<NodeView> {
    let ctx = make_ctx(&app, &job_id);
    let a = app.clone();
    let res = blocking(move || {
        let analysis = Arc::new(analyzer::analyze(Path::new(&path), &ctx)?);
        let view = analysis.view(None)?;
        let st = a.state::<AppState>();
        let mut list = st.analyses.lock();
        list.push(analysis);
        if list.len() > 3 {
            list.remove(0);
        }
        Ok(view)
    })
    .await;
    app.state::<AppState>().jobs.finish(&job_id);
    res
}

#[tauri::command]
pub fn analysis_view(state: State<'_, AppState>, analysis_id: String, path: Option<String>) -> AppResult<NodeView> {
    let a = state
        .analyses
        .lock()
        .iter()
        .find(|a| a.id == analysis_id)
        .cloned()
        .ok_or_else(|| AppError::NotFound("analyse".into()))?;
    a.view(path.as_deref().map(Path::new))
}

#[tauri::command]
pub fn reveal_path(path: String) -> AppResult<()> {
    let p = PathBuf::from(&path);
    if !p.is_absolute() {
        return Err(AppError::PathRejected(path));
    }
    platforms::reveal(&p)
}

// ---------------------------------------------------------------------------------------
// Système
// ---------------------------------------------------------------------------------------

#[tauri::command]
pub async fn system_snapshot(app: AppHandle, processes: Option<bool>) -> AppResult<SystemSnapshot> {
    blocking(move || Ok(app.state::<AppState>().monitor.lock().snapshot(processes.unwrap_or(false)))).await
}

#[tauri::command]
pub async fn run_maintenance(app: AppHandle, action: String) -> AppResult<String> {
    blocking(move || {
        #[cfg(windows)]
        {
            let started = now();
            match action.as_str() {
                "flush_dns" => {
                    let out = platforms::flush_dns()?;
                    let mut r = ActionResult::empty("", false);
                    r.deleted = 1;
                    record(&app.state::<AppState>().db, "maintenance", "flush_dns", started, &r, "system", &[]);
                    Ok(out)
                }
                "disk_cleanup" | "defrag" | "storage_sense" | "resource_monitor" => {
                    platforms::launch_tool(&action)?;
                    Ok("launched".into())
                }
                _ => Err(AppError::Invalid(action)),
            }
        }
        #[cfg(not(windows))]
        {
            let _ = (&app, &action);
            Err(AppError::Unsupported("maintenance".into()))
        }
    })
    .await
}

// ---------------------------------------------------------------------------------------
// Moteurs
// ---------------------------------------------------------------------------------------

#[tauri::command]
pub async fn engines_info(app: AppHandle) -> AppResult<Vec<EngineInfo>> {
    blocking(move || {
        let st = app.state::<AppState>();
        Ok(vec![st.native.info(), st.mole().info()])
    })
    .await
}

#[tauri::command]
pub async fn mole_preview(app: AppHandle, job_id: String) -> AppResult<MolePreview> {
    let ctx = make_ctx(&app, &job_id);
    let a = app.clone();
    let res = blocking(move || a.state::<AppState>().mole().preview_clean(&ctx)).await;
    app.state::<AppState>().jobs.finish(&job_id);
    res
}

// ---------------------------------------------------------------------------------------
// Mises à jour (GitHub Releases)
// ---------------------------------------------------------------------------------------

#[tauri::command]
pub async fn check_updates(app: AppHandle) -> AppResult<UpdateStatus> {
    blocking(move || {
        let st = app.state::<AppState>();
        Ok(updates::check(st.mole().current_version(), st.portable))
    })
    .await
}

#[tauri::command]
pub async fn update_mole(app: AppHandle, job_id: String) -> AppResult<String> {
    let ctx = make_ctx(&app, &job_id);
    let a = app.clone();
    let res = blocking(move || {
        let st = a.state::<AppState>();
        let started = now();
        let version = updates::update_mole(&st.data_dir, &ctx)?;
        let r = ActionResult::empty("", false);
        record(&st.db, "update", &format!("Mole {version}"), started, &r, "mole", &[]);
        Ok(version)
    })
    .await;
    app.state::<AppState>().jobs.finish(&job_id);
    res
}

/// Télécharge et vérifie la nouvelle version, lance son installation puis ferme l'application.
#[tauri::command]
pub async fn update_app(app: AppHandle, job_id: String) -> AppResult<()> {
    let ctx = make_ctx(&app, &job_id);
    let a = app.clone();
    let res = blocking(move || {
        let st = a.state::<AppState>();
        let dir = if st.portable { updates::portable_dir() } else { None };
        updates::update_app(dir.as_deref(), &ctx)
    })
    .await;
    app.state::<AppState>().jobs.finish(&job_id);
    if res? {
        let h = app.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(800));
            h.exit(0);
        });
    }
    Ok(())
}
