// Empêche l'ouverture d'une console supplémentaire sous Windows en release.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // Mode assistant élevé : exécuté uniquement quand l'application se relance
    // elle-même via UAC pour une opération précise, puis se termine.
    if let Some(code) = bizave_cleaner_lib::maybe_run_elevated_helper() {
        std::process::exit(code);
    }
    bizave_cleaner_lib::run();
}
