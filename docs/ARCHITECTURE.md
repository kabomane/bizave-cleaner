# Architecture

```text
Interface React / TypeScript  ── animations : motion (transitions de pages, d'états, boutons)
            │  invoke() typé + événements job://progress
      IPC Tauri 2              ── commandes explicites uniquement (src-tauri/src/commands.rs)
            │
        Core Rust               ── plans stockés, revalidation, annulation, SQLite
            │
       Engine API (trait MaintenanceEngine)
        /          \
  NativeEngine    MoleEngine (lecture seule tant qu'aucun adaptateur sûr n'existe)
        │
  platforms::{windows, macos, linux}
```

## Cycle d'une opération destructive

1. `scan(jobId, {categories, projectRoot})` → le Core parcourt, stocke `ActionPlan`, renvoie `PlanSummary`.
2. L'utilisateur coche/décoche catégories et éléments, choisit Corbeille/définitif, confirme.
3. `execute(jobId, {planId, categories, excludedPaths, useTrash})` → le plan est retiré du stockage
   (usage unique), chaque élément est revalidé puis traité ; les catégories admin passent par l'assistant UAC.
4. Le résultat (`ActionResult`) est enregistré dans l'historique local.

## Contrat versionné

`core/types.rs` (`SCHEMA_VERSION = 1`) est le miroir de `src/lib/types.ts`.
