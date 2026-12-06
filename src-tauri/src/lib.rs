//! Bizave Cleaner — Core Rust.
//!
//! Interface React ⇄ IPC Tauri ⇄ Core (sécurité, tâches, données) ⇄ Engine API ⇄ moteurs.
#[path = "core/mod.rs"]
pub mod app_core;

mod analyzer;
mod apps;
mod commands;
mod data;
mod elevated;
mod engines;
mod platforms;
mod security;
mod system;
mod updates;

use tauri::Manager;

pub use elevated::maybe_run_elevated_helper;

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            // Mode portable : fichier .portable à côté de l'exécutable, données dans ./data.
            let portable = updates::portable_dir();
            if let Some(dir) = &portable {
                updates::cleanup_after_update(dir);
            }
            let data_dir = match &portable {
                Some(dir) => engines::mole::plain_path(&dir.join("data")),
                None => engines::mole::plain_path(&app.path().app_data_dir()?),
            };
            std::fs::create_dir_all(&data_dir)?;
            let db = data::Db::open(&data_dir.join("bizave.db"))
                .map_err(|e| Box::<dyn std::error::Error>::from(e.to_string()))?;
            let resource_dir = app.path().resource_dir().ok().map(|p| engines::mole::plain_path(&p));
            app.manage(commands::AppState::new(db, resource_dir, data_dir, portable.is_some()));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::app_info,
            commands::get_settings,
            commands::save_settings,
            commands::cancel_job,
            commands::list_categories,
            commands::scan,
            commands::discard_plan,
            commands::execute,
            commands::list_profiles,
            commands::save_profile,
            commands::delete_profile,
            commands::list_history,
            commands::clear_history,
            commands::list_apps,
            commands::uninstall_app,
            commands::scan_leftovers,
            commands::list_drives,
            commands::analyze_path,
            commands::analysis_view,
            commands::reveal_path,
            commands::system_snapshot,
            commands::run_maintenance,
            commands::engines_info,
            commands::mole_preview,
            commands::check_updates,
            commands::update_mole,
            commands::update_app,
        ])
        .run(tauri::generate_context!())
        .expect("erreur au lancement de Bizave Cleaner");
}
