//! Persistance locale SQLite : préférences, profils, historique. Aucune donnée ne quitte la machine.
use std::path::Path;

use parking_lot::Mutex;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::app_core::AppResult;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub language: String,
    pub theme: String,
    pub exclusions: Vec<String>,
    pub use_trash: bool,
    pub reduce_motion: bool,
    pub allow_local_mole: bool,
    /// Interroge GitHub au démarrage pour signaler les nouvelles versions (app et Mole).
    pub check_updates: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: "fr".into(),
            theme: "system".into(),
            exclusions: Vec::new(),
            use_trash: true,
            reduce_motion: false,
            allow_local_mole: false,
            check_updates: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Operation {
    pub id: i64,
    pub kind: String,
    pub title: String,
    pub status: String,
    pub engine: String,
    pub started_at: i64,
    pub finished_at: i64,
    pub estimated_bytes: u64,
    pub freed_bytes: u64,
    pub deleted: u64,
    pub skipped: u64,
    pub failed: u64,
    pub trashed: bool,
    pub details: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    pub id: i64,
    pub name: String,
    pub group: String,
    pub categories: Vec<String>,
    pub created_at: i64,
}

pub struct Db {
    conn: Mutex<Connection>,
}

impl Db {
    pub fn open(path: &Path) -> AppResult<Self> {
        let conn = Connection::open(path)?;
        Self::init(conn)
    }

    #[cfg(test)]
    pub fn memory() -> AppResult<Self> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(conn: Connection) -> AppResult<Self> {
        conn.execute_batch(
            "PRAGMA journal_mode=WAL;
             CREATE TABLE IF NOT EXISTS meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
             CREATE TABLE IF NOT EXISTS settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
             CREATE TABLE IF NOT EXISTS operations (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                kind TEXT NOT NULL, title TEXT NOT NULL, status TEXT NOT NULL, engine TEXT NOT NULL,
                started_at INTEGER NOT NULL, finished_at INTEGER NOT NULL,
                estimated_bytes INTEGER NOT NULL DEFAULT 0, freed_bytes INTEGER NOT NULL DEFAULT 0,
                deleted INTEGER NOT NULL DEFAULT 0, skipped INTEGER NOT NULL DEFAULT 0,
                failed INTEGER NOT NULL DEFAULT 0, trashed INTEGER NOT NULL DEFAULT 0,
                details TEXT
             );
             CREATE INDEX IF NOT EXISTS idx_operations_started ON operations(started_at DESC);
             CREATE TABLE IF NOT EXISTS profiles (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                name TEXT NOT NULL, grp TEXT NOT NULL, categories TEXT NOT NULL, created_at INTEGER NOT NULL
             );
             INSERT OR IGNORE INTO meta(key, value) VALUES ('schema_version', '1');",
        )?;
        Ok(Self { conn: Mutex::new(conn) })
    }

    pub fn settings(&self) -> Settings {
        let conn = self.conn.lock();
        conn.query_row("SELECT value FROM settings WHERE key='app'", [], |r| r.get::<_, String>(0))
            .optional()
            .ok()
            .flatten()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save_settings(&self, s: &Settings) -> AppResult<()> {
        let json = serde_json::to_string(s).unwrap_or_default();
        self.conn.lock().execute(
            "INSERT INTO settings(key, value) VALUES('app', ?1)
             ON CONFLICT(key) DO UPDATE SET value=excluded.value",
            params![json],
        )?;
        Ok(())
    }

    pub fn add_operation(&self, op: &Operation) -> AppResult<i64> {
        let conn = self.conn.lock();
        conn.execute(
            "INSERT INTO operations(kind,title,status,engine,started_at,finished_at,estimated_bytes,
              freed_bytes,deleted,skipped,failed,trashed,details)
             VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13)",
            params![
                op.kind,
                op.title,
                op.status,
                op.engine,
                op.started_at,
                op.finished_at,
                op.estimated_bytes as i64,
                op.freed_bytes as i64,
                op.deleted as i64,
                op.skipped as i64,
                op.failed as i64,
                op.trashed as i64,
                op.details.as_ref().map(|d| d.to_string()),
            ],
        )?;
        Ok(conn.last_insert_rowid())
    }

    pub fn operations(&self, limit: u32) -> AppResult<Vec<Operation>> {
        let conn = self.conn.lock();
        let mut st = conn.prepare(
            "SELECT id,kind,title,status,engine,started_at,finished_at,estimated_bytes,freed_bytes,
                    deleted,skipped,failed,trashed,details
             FROM operations ORDER BY started_at DESC, id DESC LIMIT ?1",
        )?;
        let rows = st.query_map(params![limit], |r| {
            Ok(Operation {
                id: r.get(0)?,
                kind: r.get(1)?,
                title: r.get(2)?,
                status: r.get(3)?,
                engine: r.get(4)?,
                started_at: r.get(5)?,
                finished_at: r.get(6)?,
                estimated_bytes: r.get::<_, i64>(7)? as u64,
                freed_bytes: r.get::<_, i64>(8)? as u64,
                deleted: r.get::<_, i64>(9)? as u64,
                skipped: r.get::<_, i64>(10)? as u64,
                failed: r.get::<_, i64>(11)? as u64,
                trashed: r.get::<_, i64>(12)? != 0,
                details: r
                    .get::<_, Option<String>>(13)?
                    .and_then(|s| serde_json::from_str(&s).ok()),
            })
        })?;
        Ok(rows.filter_map(Result::ok).collect())
    }

    pub fn clear_operations(&self) -> AppResult<()> {
        self.conn.lock().execute("DELETE FROM operations", [])?;
        Ok(())
    }

    pub fn profiles(&self) -> AppResult<Vec<Profile>> {
        let conn = self.conn.lock();
        let mut st = conn.prepare("SELECT id,name,grp,categories,created_at FROM profiles ORDER BY name")?;
        let rows = st.query_map([], |r| {
            Ok(Profile {
                id: r.get(0)?,
                name: r.get(1)?,
                group: r.get(2)?,
                categories: serde_json::from_str(&r.get::<_, String>(3)?).unwrap_or_default(),
                created_at: r.get(4)?,
            })
        })?;
        Ok(rows.filter_map(Result::ok).collect())
    }

    pub fn save_profile(&self, name: &str, group: &str, categories: &[String]) -> AppResult<i64> {
        let conn = self.conn.lock();
        conn.execute(
            "INSERT INTO profiles(name,grp,categories,created_at) VALUES(?1,?2,?3,?4)",
            params![name, group, serde_json::to_string(categories).unwrap_or_default(), chrono::Utc::now().timestamp()],
        )?;
        Ok(conn.last_insert_rowid())
    }

    pub fn delete_profile(&self, id: i64) -> AppResult<()> {
        self.conn.lock().execute("DELETE FROM profiles WHERE id=?1", params![id])?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_roundtrip_and_defaults() {
        let db = Db::memory().unwrap();
        assert!(db.settings().use_trash);
        let mut s = Settings::default();
        s.theme = "dark".into();
        s.exclusions.push(r"C:\keep".into());
        db.save_settings(&s).unwrap();
        let back = db.settings();
        assert_eq!(back.theme, "dark");
        assert_eq!(back.exclusions.len(), 1);
    }

    #[test]
    fn history_and_profiles() {
        let db = Db::memory().unwrap();
        db.add_operation(&Operation {
            id: 0,
            kind: "clean".into(),
            title: "t".into(),
            status: "completed".into(),
            engine: "native".into(),
            started_at: 1,
            finished_at: 2,
            estimated_bytes: 10,
            freed_bytes: 8,
            deleted: 2,
            skipped: 0,
            failed: 0,
            trashed: true,
            details: None,
        })
        .unwrap();
        assert_eq!(db.operations(10).unwrap().len(), 1);
        db.clear_operations().unwrap();
        assert!(db.operations(10).unwrap().is_empty());
        let id = db.save_profile("Rapide", "clean", &["user_temp".into()]).unwrap();
        assert_eq!(db.profiles().unwrap()[0].categories, vec!["user_temp".to_string()]);
        db.delete_profile(id).unwrap();
        assert!(db.profiles().unwrap().is_empty());
    }
}
