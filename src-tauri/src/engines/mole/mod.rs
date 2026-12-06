//! Adaptateur Mole CLI (branche `windows`).
//!
//! Audit de la documentation amont (6 décembre 2026) : Mole Windows est un CLI PowerShell
//! accompagné d'outils natifs Go. Les commandes destructives (`clean`, `purge`, `uninstall`,
//! `installer`, `optimize`) n'exposent ni sortie structurée ni mode non interactif documenté,
//! et ne garantissent pas une exécution limitée au plan présenté. Conformément au cahier de
//! conception, elles restent désactivées ici. Seules des opérations en lecture sont activées :
//! version, aperçu `clean --dry-run` (texte brut, informatif) et `history --json`.
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::app_core::types::{Capability, CategoryInfo, EngineInfo};
use crate::app_core::{AppError, AppResult, JobContext};
use crate::engines::MaintenanceEngine;

pub const ENGINE_ID: &str = "mole";
const ENTRY: &str = "mole.ps1";
const PROVENANCE: &str = "PROVENANCE.json";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum MoleSource {
    Bundled,
    Local,
}

pub struct MoleEngine {
    resource_dir: Option<PathBuf>,
    allow_local: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MolePreview {
    pub command: String,
    pub output: String,
    pub exit_code: Option<i32>,
    pub duration_ms: u64,
}

struct Located {
    dir: PathBuf,
    source: MoleSource,
    provenance: Option<serde_json::Value>,
}

impl MoleEngine {
    pub fn new(resource_dir: Option<PathBuf>, allow_local: bool) -> Self {
        Self { resource_dir, allow_local }
    }

    fn bundled_dir(&self) -> Option<PathBuf> {
        self.resource_dir.as_ref().map(|r| r.join("mole"))
    }

    fn local_dir() -> Option<PathBuf> {
        std::env::var_os("LOCALAPPDATA").map(|l| PathBuf::from(l).join(r"Programs\mole-cli"))
    }

    /// Vérifie l'empreinte SHA-256 de chaque fichier listé dans PROVENANCE.json.
    fn verify_bundle(dir: &Path) -> AppResult<serde_json::Value> {
        let raw = fs::read_to_string(dir.join(PROVENANCE))
            .map_err(|_| AppError::Integrity("PROVENANCE.json absent".into()))?;
        let prov: serde_json::Value =
            serde_json::from_str(&raw).map_err(|e| AppError::Integrity(e.to_string()))?;
        let files = prov
            .get("files")
            .and_then(|f| f.as_object())
            .ok_or_else(|| AppError::Integrity("liste de fichiers absente".into()))?;
        if !files.contains_key(ENTRY) {
            return Err(AppError::Integrity(format!("{ENTRY} non référencé")));
        }
        for (rel, expected) in files {
            if rel.contains("..") {
                return Err(AppError::Integrity(rel.clone()));
            }
            let bytes = fs::read(dir.join(rel)).map_err(|_| AppError::Integrity(rel.clone()))?;
            let got = format!("{:x}", Sha256::digest(&bytes));
            if Some(got.as_str()) != expected.as_str() {
                return Err(AppError::Integrity(format!("empreinte différente : {rel}")));
            }
        }
        Ok(prov)
    }

    fn locate(&self) -> Result<Located, (String, Option<String>)> {
        if let Some(dir) = self.bundled_dir() {
            if dir.join(ENTRY).is_file() {
                return match Self::verify_bundle(&dir) {
                    Ok(prov) => Ok(Located { dir, source: MoleSource::Bundled, provenance: Some(prov) }),
                    Err(e) => Err(("integrity_failed".into(), Some(e.to_string()))),
                };
            }
        }
        if let Some(dir) = Self::local_dir() {
            if dir.join(ENTRY).is_file() {
                if self.allow_local {
                    return Ok(Located { dir, source: MoleSource::Local, provenance: None });
                }
                return Err(("local_not_allowed".into(), Some(dir.display().to_string())));
            }
        }
        Err(("not_bundled".into(), None))
    }

    fn powershell() -> PathBuf {
        let root = std::env::var_os("SystemRoot")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
        root.join(r"System32\WindowsPowerShell\v1.0\powershell.exe")
    }

    /// Lance Mole avec une liste d'arguments fixe (jamais construite depuis l'interface).
    fn run(&self, args: &[&str], timeout: Duration, ctx: Option<&JobContext>) -> AppResult<(String, Option<i32>, u64)> {
        if !cfg!(windows) {
            return Err(AppError::Unsupported("Mole Windows uniquement dans cette version".into()));
        }
        let loc = self
            .locate()
            .map_err(|(s, _)| AppError::Unsupported(format!("Mole indisponible ({s})")))?;
        let mut cmd = Command::new(Self::powershell());
        cmd.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File"])
            .arg(loc.dir.join(ENTRY))
            .args(args)
            .current_dir(&loc.dir)
            .env("NO_COLOR", "1")
            .env("TERM", "dumb")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(crate::platforms::CREATE_NO_WINDOW);
        }
        let start = Instant::now();
        let mut child = cmd.spawn()?;
        let mut stdout = child.stdout.take().expect("stdout");
        let mut stderr = child.stderr.take().expect("stderr");
        let out_t = std::thread::spawn(move || {
            let mut s = Vec::new();
            let _ = stdout.read_to_end(&mut s);
            s
        });
        let err_t = std::thread::spawn(move || {
            let mut s = Vec::new();
            let _ = stderr.read_to_end(&mut s);
            s
        });
        let status = loop {
            if let Some(st) = child.try_wait()? {
                break Some(st);
            }
            if start.elapsed() > timeout {
                let _ = child.kill();
                return Err(AppError::Timeout);
            }
            if ctx.map(|c| c.is_cancelled()).unwrap_or(false) {
                let _ = child.kill();
                return Err(AppError::Cancelled);
            }
            std::thread::sleep(Duration::from_millis(100));
        };
        let mut out = out_t.join().unwrap_or_default();
        let err = err_t.join().unwrap_or_default();
        if !err.is_empty() {
            out.extend_from_slice(b"\n");
            out.extend_from_slice(&err);
        }
        let text = strip_ansi(&String::from_utf8_lossy(&out));
        Ok((text, status.and_then(|s| s.code()), start.elapsed().as_millis() as u64))
    }

    pub fn version(&self) -> Option<String> {
        self.run(&["--version"], Duration::from_secs(20), None)
            .ok()
            .map(|(t, _, _)| t.lines().find(|l| !l.trim().is_empty()).unwrap_or("").trim().to_string())
            .filter(|s| !s.is_empty())
    }

    /// Aperçu `mo clean --dry-run` : lecture seule, rapport texte informatif.
    pub fn preview_clean(&self, ctx: &JobContext) -> AppResult<MolePreview> {
        let (output, exit_code, duration_ms) = self.run(&["clean", "--dry-run"], Duration::from_secs(300), Some(ctx))?;
        Ok(MolePreview { command: "mo clean --dry-run".into(), output, exit_code, duration_ms })
    }

    /// Historique Mole (`mo history --json`), transmis tel quel s'il s'agit de JSON valide.
    pub fn history(&self) -> AppResult<serde_json::Value> {
        let (text, _, _) = self.run(&["history", "--json"], Duration::from_secs(30), None)?;
        let start = text.find(['[', '{']).ok_or_else(|| AppError::Other("sortie non JSON".into()))?;
        serde_json::from_str(&text[start..]).map_err(|e| AppError::Other(e.to_string()))
    }
}

/// Retire les séquences d'échappement ANSI (couleurs, curseur).
pub fn strip_ansi(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' {
            if chars.peek() == Some(&'[') {
                chars.next();
                for n in chars.by_ref() {
                    if ('@'..='~').contains(&n) {
                        break;
                    }
                }
            } else {
                chars.next();
            }
        } else if c != '\r' {
            out.push(c);
        }
    }
    out
}

impl MaintenanceEngine for MoleEngine {
    fn id(&self) -> &'static str {
        ENGINE_ID
    }

    fn info(&self) -> EngineInfo {
        let destructive_reason = Some("no_safe_adapter".to_string());
        let mut caps = vec![
            Capability { id: "clean".into(), enabled: false, reason: destructive_reason.clone() },
            Capability { id: "purge".into(), enabled: false, reason: destructive_reason.clone() },
            Capability { id: "uninstall".into(), enabled: false, reason: destructive_reason.clone() },
            Capability { id: "optimize".into(), enabled: false, reason: destructive_reason },
        ];
        match self.locate() {
            Ok(loc) => {
                caps.insert(0, Capability { id: "preview_clean".into(), enabled: true, reason: None });
                caps.insert(1, Capability { id: "history".into(), enabled: true, reason: None });
                EngineInfo {
                    id: ENGINE_ID.into(),
                    name: "Mole CLI".into(),
                    version: self.version(),
                    available: true,
                    status: match loc.source {
                        MoleSource::Bundled => "bundled".into(),
                        MoleSource::Local => "local".into(),
                    },
                    location: Some(loc.dir.display().to_string()),
                    license: "GPL-3.0".into(),
                    provenance: loc.provenance,
                    capabilities: caps,
                }
            }
            Err((status, detail)) => EngineInfo {
                id: ENGINE_ID.into(),
                name: "Mole CLI".into(),
                version: None,
                available: false,
                status,
                location: detail,
                license: "GPL-3.0".into(),
                provenance: None,
                capabilities: caps,
            },
        }
    }

    fn categories(&self) -> Vec<CategoryInfo> {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_ansi_sequences() {
        assert_eq!(strip_ansi("\u{1b}[1;32mOK\u{1b}[0m done\r\n"), "OK done\n");
    }

    #[test]
    fn missing_bundle_is_reported_not_simulated() {
        let dir = tempfile::tempdir().unwrap();
        let eng = MoleEngine::new(Some(dir.path().to_path_buf()), false);
        let info = eng.info();
        assert!(!info.available || info.status == "local");
        assert!(info.capabilities.iter().filter(|c| c.id == "clean").all(|c| !c.enabled));
    }

    #[test]
    fn tampered_bundle_is_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let m = dir.path().join("mole");
        fs::create_dir_all(&m).unwrap();
        fs::write(m.join(ENTRY), b"Write-Host hi").unwrap();
        fs::write(m.join(PROVENANCE), r#"{"files":{"mole.ps1":"00"}}"#).unwrap();
        let eng = MoleEngine::new(Some(dir.path().to_path_buf()), false);
        assert_eq!(eng.info().status, "integrity_failed");
    }
}
