//! Moteur Mole CLI pour Windows (versions officielles `V*-windows` de tw93/Mole).
//!
//! Mole décide de ce qui est nettoyable selon ses propres règles ; Bizave garde la main sur
//! la suppression. L'analyse lance `mo clean --dry-run` (aucune suppression), lit la liste
//! exacte des chemins que Mole exporte, puis construit un plan Bizave : chaque élément est
//! mesuré, présenté, validé par l'utilisateur puis revalidé et supprimé par l'exécuteur
//! sécurisé de Bizave (corbeille, pas de suivi des liens, périmètre du profil utilisateur).
//!
//! Les nettoyages que Mole délègue à l'outil propriétaire d'un cache (`uv cache prune`…)
//! ne sont jamais convertis en suppression du dossier entier : ils sont écartés du plan.
//!
//! Copies possibles, de la plus récente à la plus ancienne : mise à jour téléchargée dans le
//! dossier de données (vérifiée à l'installation), copie embarquée par la build. Chaque copie
//! est revérifiée (SHA-256 de chaque fichier, PROVENANCE.json) avant toute exécution.
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant, SystemTime};

use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::app_core::types::{
    ActionPlan, Capability, CategoryInfo, EngineInfo, PlanCategory, PlanItem, SCHEMA_VERSION,
};
use crate::app_core::{AppError, AppResult, JobContext};
use crate::engines::MaintenanceEngine;
use crate::security::{is_excluded, is_protected, is_reparse, is_strictly_within, modified_secs, norm};

pub const ENGINE_ID: &str = "mole";
pub const CATEGORY_PREFIX: &str = "mole:";
const ENTRY: &str = "mole.ps1";
pub const PROVENANCE: &str = "PROVENANCE.json";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum MoleSource {
    Bundled,
    Updated,
    Local,
}

pub struct MoleEngine {
    resource_dir: Option<PathBuf>,
    data_dir: Option<PathBuf>,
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

pub struct Located {
    pub dir: PathBuf,
    pub source: MoleSource,
    pub provenance: Option<serde_json::Value>,
    pub version: Option<String>,
}

/// Dossier des mises à jour de Mole téléchargées par l'application.
pub fn updates_root(data_dir: &Path) -> PathBuf {
    data_dir.join("mole")
}

/// Lit un fichier texte en retirant un éventuel BOM UTF-8.
pub fn read_text(p: &Path) -> std::io::Result<String> {
    let s = fs::read_to_string(p)?;
    Ok(s.strip_prefix('\u{feff}').map(str::to_string).unwrap_or(s))
}

/// Vérifie l'empreinte SHA-256 de chaque fichier listé dans PROVENANCE.json.
pub fn verify_bundle(dir: &Path) -> AppResult<serde_json::Value> {
    let raw = read_text(&dir.join(PROVENANCE)).map_err(|_| AppError::Integrity("PROVENANCE.json absent".into()))?;
    let prov: serde_json::Value = serde_json::from_str(&raw).map_err(|e| AppError::Integrity(e.to_string()))?;
    let files = prov
        .get("files")
        .and_then(|f| f.as_object())
        .ok_or_else(|| AppError::Integrity("liste de fichiers absente".into()))?;
    if !files.contains_key(ENTRY) {
        return Err(AppError::Integrity(format!("{ENTRY} non référencé")));
    }
    for (rel, expected) in files {
        if rel.contains("..") || Path::new(rel).is_absolute() {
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

fn provenance_version(prov: &serde_json::Value, dir: &Path) -> Option<String> {
    prov.get("version")
        .and_then(|v| v.as_str())
        .map(str::to_string)
        .or_else(|| read_text(&dir.join("VERSION")).ok().map(|s| s.trim().to_string()))
        .filter(|s| !s.is_empty())
}

/// Compare deux versions « 1.48.0 » numériquement (les suffixes sont ignorés).
pub fn cmp_versions(a: &str, b: &str) -> std::cmp::Ordering {
    let parse = |s: &str| -> Vec<u64> {
        s.trim()
            .trim_start_matches(['v', 'V'])
            .split(['.', '-', '+'])
            .map_while(|p| p.parse::<u64>().ok())
            .collect()
    };
    let (x, y) = (parse(a), parse(b));
    for i in 0..x.len().max(y.len()) {
        let o = x.get(i).copied().unwrap_or(0).cmp(&y.get(i).copied().unwrap_or(0));
        if o != std::cmp::Ordering::Equal {
            return o;
        }
    }
    std::cmp::Ordering::Equal
}

/// Retire le préfixe de chemin étendu `\\?\` que Windows renvoie pour le dossier de
/// l'exécutable : PowerShell 5.1 (et donc Mole) ne sait pas le traiter.
pub fn plain_path(p: &Path) -> PathBuf {
    let s = p.to_string_lossy();
    if let Some(rest) = s.strip_prefix(r"\\?\UNC\") {
        PathBuf::from(format!(r"\\{rest}"))
    } else if let Some(rest) = s.strip_prefix(r"\\?\") {
        PathBuf::from(rest)
    } else {
        p.to_path_buf()
    }
}

/// Échappe une chaîne pour un littéral PowerShell entre apostrophes.
pub fn ps_quote(s: &str) -> String {
    let mut out = String::from("'");
    for c in s.chars() {
        if matches!(c, '\'' | '\u{2018}' | '\u{2019}' | '\u{201A}' | '\u{201B}') {
            out.push(c);
        }
        out.push(c);
    }
    out.push('\'');
    out
}

pub fn powershell() -> PathBuf {
    let root = std::env::var_os("SystemRoot")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    root.join(r"System32\WindowsPowerShell\v1.0\powershell.exe")
}

/// Exécute PowerShell avec un script fixe ; sortie standard et erreur réunies, ANSI retiré.
pub fn run_powershell(
    script: &str,
    cwd: Option<&Path>,
    timeout: Duration,
    ctx: Option<&JobContext>,
) -> AppResult<(String, Option<i32>, u64)> {
    // Messages de PowerShell en UTF-8 (sinon page de code OEM : accents illisibles).
    let script = format!("try {{ [Console]::OutputEncoding = [Text.Encoding]::UTF8 }} catch {{}}; {script}");
    let mut cmd = Command::new(powershell());
    cmd.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", &script])
        .env("NO_COLOR", "1")
        .env("TERM", "dumb")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(d) = cwd {
        cmd.current_dir(d);
    }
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

impl MoleEngine {
    pub fn new(resource_dir: Option<PathBuf>, data_dir: Option<PathBuf>, allow_local: bool) -> Self {
        Self {
            resource_dir: resource_dir.map(|p| plain_path(&p)),
            data_dir: data_dir.map(|p| plain_path(&p)),
            allow_local,
        }
    }

    fn bundled_dir(&self) -> Option<PathBuf> {
        self.resource_dir.as_ref().map(|r| r.join("mole"))
    }

    fn updated_dirs(&self) -> Vec<PathBuf> {
        let Some(root) = self.data_dir.as_ref().map(|d| updates_root(d)) else { return Vec::new() };
        let Ok(rd) = fs::read_dir(root) else { return Vec::new() };
        rd.flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.file_name()
                    .and_then(|n| n.to_str())
                    .map(|n| n.chars().next().is_some_and(|c| c.is_ascii_digit()))
                    .unwrap_or(false)
                    && p.join(ENTRY).is_file()
            })
            .collect()
    }

    fn local_dir() -> Option<PathBuf> {
        std::env::var_os("LOCALAPPDATA").map(|l| PathBuf::from(l).join(r"Programs\mole-cli"))
    }

    /// Choisit la copie vérifiée la plus récente (mise à jour ou embarquée).
    pub fn locate(&self) -> Result<Located, (String, Option<String>)> {
        let mut candidates: Vec<(PathBuf, MoleSource)> =
            self.updated_dirs().into_iter().map(|d| (d, MoleSource::Updated)).collect();
        if let Some(b) = self.bundled_dir() {
            if b.join(ENTRY).is_file() {
                candidates.push((b, MoleSource::Bundled));
            }
        }
        let mut best: Option<Located> = None;
        let mut failure: Option<String> = None;
        for (dir, source) in candidates {
            match verify_bundle(&dir) {
                Ok(prov) => {
                    let version = provenance_version(&prov, &dir);
                    let newer = match (&best, &version) {
                        (None, _) => true,
                        (Some(b), Some(v)) => b
                            .version
                            .as_deref()
                            .map(|bv| cmp_versions(v, bv) == std::cmp::Ordering::Greater)
                            .unwrap_or(true),
                        _ => false,
                    };
                    if newer {
                        best = Some(Located { dir, source, provenance: Some(prov), version });
                    }
                }
                Err(e) => failure = Some(format!("{}: {e}", dir.display())),
            }
        }
        if let Some(b) = best {
            return Ok(b);
        }
        if let Some(f) = failure {
            return Err(("integrity_failed".into(), Some(f)));
        }
        if let Some(dir) = Self::local_dir() {
            if dir.join(ENTRY).is_file() {
                if self.allow_local {
                    let version = read_text(&dir.join("VERSION")).ok().map(|s| s.trim().to_string());
                    return Ok(Located { dir, source: MoleSource::Local, provenance: None, version });
                }
                return Err(("local_not_allowed".into(), Some(dir.display().to_string())));
            }
        }
        Err(("not_bundled".into(), None))
    }

    pub fn current_version(&self) -> Option<String> {
        self.locate().ok().and_then(|l| l.version)
    }

    /// Lance `mole.ps1` avec des arguments fixes (jamais construits depuis l'interface).
    /// Les fichiers écrits par Mole sont forcés en UTF-8 pour préserver les chemins accentués.
    fn run(&self, args: &[&str], timeout: Duration, ctx: Option<&JobContext>) -> AppResult<(String, Option<i32>, u64)> {
        if !cfg!(windows) {
            return Err(AppError::Unsupported("Mole Windows uniquement dans cette version".into()));
        }
        let loc = self
            .locate()
            .map_err(|(s, _)| AppError::Unsupported(format!("Mole indisponible ({s})")))?;
        let entry = loc.dir.join(ENTRY);
        let mut script = format!(
            "$PSDefaultParameterValues['*:Encoding']='utf8'; & {}",
            ps_quote(&entry.to_string_lossy())
        );
        for a in args {
            script.push(' ');
            script.push_str(&ps_quote(a));
        }
        script.push_str("; exit $LASTEXITCODE");
        run_powershell(&script, Some(&loc.dir), timeout, ctx)
    }

    /// Aperçu `mo clean --dry-run` : lecture seule, rapport texte brut.
    pub fn preview_clean(&self, ctx: &JobContext) -> AppResult<MolePreview> {
        let (output, exit_code, duration_ms) = self.run(&["clean", "--dry-run"], Duration::from_secs(600), Some(ctx))?;
        Ok(MolePreview { command: "mo clean --dry-run".into(), output, exit_code, duration_ms })
    }

    /// Analyse complète par Mole, convertie en plan Bizave revalidé à l'exécution.
    pub fn scan_clean(&self, exclusions: &[PathBuf], ctx: &JobContext) -> AppResult<ActionPlan> {
        let home = dirs::home_dir().ok_or_else(|| AppError::Other("profil utilisateur introuvable".into()))?;
        let list_file = home.join(".config").join("mole").join("clean-list.txt");
        let started = SystemTime::now();
        ctx.progress_now("mole", 0, 0, 0, None);
        let (stdout, code, _) = self.run(&["clean", "--dry-run"], Duration::from_secs(900), Some(ctx))?;
        if code.unwrap_or(0) != 0 {
            let tail: String = stdout.lines().rev().take(6).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join("\n");
            return Err(AppError::Other(format!("Mole a échoué (code {}) : {tail}", code.unwrap_or(-1))));
        }
        let fresh = fs::metadata(&list_file)
            .and_then(|m| m.modified())
            .map(|m| m + Duration::from_secs(5) >= started)
            .unwrap_or(false);
        let groups = if fresh {
            parse_clean_list(&read_text(&list_file).unwrap_or_default())
        } else {
            // Rien de nettoyable : Mole n'écrit pas toujours de liste.
            Vec::new()
        };
        build_plan(groups, &stdout, &home, exclusions, ctx)
    }

    /// Historique Mole (`mo history --json`), transmis tel quel s'il s'agit de JSON valide.
    pub fn history(&self) -> AppResult<serde_json::Value> {
        let (text, _, _) = self.run(&["history", "--json"], Duration::from_secs(30), None)?;
        let start = text.find(['[', '{']).ok_or_else(|| AppError::Other("sortie non JSON".into()))?;
        serde_json::from_str(&text[start..]).map_err(|e| AppError::Other(e.to_string()))
    }
}

/// Groupe de la liste exportée par `mo clean --dry-run`.
#[derive(Debug, Clone, PartialEq)]
pub struct MoleGroup {
    pub description: String,
    pub paths: Vec<PathBuf>,
}

/// Lit `clean-list.txt` : des en-têtes `# Description` suivis des chemins, une ligne chacun.
pub fn parse_clean_list(text: &str) -> Vec<MoleGroup> {
    let mut groups: Vec<MoleGroup> = Vec::new();
    for line in text.lines() {
        let l = line.trim_end_matches('\r');
        if let Some(h) = l.strip_prefix('#') {
            let d = h.trim();
            groups.push(MoleGroup { description: d.to_string(), paths: Vec::new() });
            continue;
        }
        let p = l.trim();
        if p.is_empty() {
            continue;
        }
        let path = PathBuf::from(p);
        if !path.is_absolute() {
            continue;
        }
        if let Some(g) = groups.last_mut() {
            g.paths.push(path);
        }
    }
    groups.retain(|g| !g.paths.is_empty() && !g.description.is_empty());
    groups
}

/// Un nettoyage mesuré par Mole s'affiche « Description (N items, X dry) ». Les nettoyages
/// délégués à l'outil propriétaire s'affichent sans mesure : leur dossier n'est pas à supprimer.
pub fn is_measured(stdout: &str, description: &str) -> bool {
    let needle = format!("{description} (");
    stdout.lines().any(|l| {
        let l = l.trim();
        l.contains(&needle) && l.ends_with("dry)")
    })
}

fn build_plan(
    groups: Vec<MoleGroup>,
    stdout: &str,
    home: &Path,
    exclusions: &[PathBuf],
    ctx: &JobContext,
) -> AppResult<ActionPlan> {
    let total_paths: u64 = groups.iter().map(|g| g.paths.len() as u64).sum();
    let mut cats: BTreeMap<String, PlanCategory> = BTreeMap::new();
    let mut seen: HashSet<String> = HashSet::new();
    let mut done = 0u64;
    let mut bytes = 0u64;
    for g in groups {
        let owner_managed = !is_measured(stdout, &g.description);
        let id = format!("{CATEGORY_PREFIX}{}", g.description);
        let cat = cats.entry(id.clone()).or_insert_with(|| PlanCategory {
            id,
            requires_admin: false,
            items: Vec::new(),
            total_bytes: 0,
            skipped_recent: 0,
            skipped_inaccessible: 0,
            force_trash: false,
            permanent: false,
        });
        for path in g.paths {
            ctx.check()?;
            done += 1;
            ctx.progress("scan", done, total_paths, bytes, Some(path.display().to_string()));
            if owner_managed {
                cat.skipped_inaccessible += 1;
                continue;
            }
            if !seen.insert(norm(&path)) {
                continue;
            }
            if !is_strictly_within(&path, home) || is_protected(&path) || is_excluded(&path, exclusions) {
                cat.skipped_inaccessible += 1;
                continue;
            }
            let Ok(meta) = fs::symlink_metadata(&path) else { continue };
            if is_reparse(&meta) {
                cat.skipped_inaccessible += 1;
                continue;
            }
            let (size, is_dir) = if meta.is_dir() {
                (crate::engines::native::scan::dir_size(&path, ctx)?.0, true)
            } else {
                (meta.len(), false)
            };
            bytes += size;
            cat.total_bytes += size;
            // Racine = profil : à l'exécution, le parent réel (jonctions résolues) doit
            // toujours s'y trouver. Les dossiers parents ne sont jamais retirés.
            cat.items.push(PlanItem {
                path,
                size,
                modified: if is_dir { None } else { modified_secs(&meta) },
                is_dir,
                root: home.to_path_buf(),
                marker: None,
                keep_parents: true,
            });
        }
    }
    ctx.progress_now("scan", total_paths, total_paths, bytes, None);
    Ok(ActionPlan {
        id: uuid::Uuid::new_v4().to_string(),
        schema_version: SCHEMA_VERSION,
        engine: ENGINE_ID.into(),
        kind: "clean".into(),
        title: "Mole".into(),
        created_at: chrono::Utc::now().timestamp(),
        categories: cats.into_values().filter(|c| !c.items.is_empty()).collect(),
    })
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
        let cap = |id: &str, enabled: bool, reason: Option<&str>| Capability {
            id: id.into(),
            enabled,
            reason: reason.map(String::from),
        };
        match self.locate() {
            Ok(loc) => EngineInfo {
                id: ENGINE_ID.into(),
                name: "Mole CLI".into(),
                version: loc.version.clone(),
                available: true,
                status: match loc.source {
                    MoleSource::Bundled => "bundled".into(),
                    MoleSource::Updated => "updated".into(),
                    MoleSource::Local => "local".into(),
                },
                location: Some(loc.dir.display().to_string()),
                license: "GPL-3.0".into(),
                provenance: loc.provenance,
                capabilities: vec![
                    cap("clean", true, None),
                    cap("preview_clean", true, None),
                    cap("purge", false, Some("not_integrated")),
                    cap("optimize", false, Some("not_integrated")),
                ],
            },
            Err((status, detail)) => EngineInfo {
                id: ENGINE_ID.into(),
                name: "Mole CLI".into(),
                version: None,
                available: false,
                status,
                location: detail,
                license: "GPL-3.0".into(),
                provenance: None,
                capabilities: vec![cap("clean", false, Some("unavailable"))],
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
        let eng = MoleEngine::new(Some(dir.path().to_path_buf()), Some(dir.path().to_path_buf()), false);
        let info = eng.info();
        assert!(!info.available || info.status == "local");
    }

    #[test]
    fn tampered_bundle_is_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let m = dir.path().join("mole");
        fs::create_dir_all(&m).unwrap();
        fs::write(m.join(ENTRY), b"Write-Host hi").unwrap();
        fs::write(m.join(PROVENANCE), r#"{"files":{"mole.ps1":"00"}}"#).unwrap();
        let eng = MoleEngine::new(Some(dir.path().to_path_buf()), None, false);
        assert_eq!(eng.info().status, "integrity_failed");
    }

    #[test]
    fn newest_verified_copy_wins() {
        let res = tempfile::tempdir().unwrap();
        let data = tempfile::tempdir().unwrap();
        let write = |dir: &Path, ver: &str| {
            fs::create_dir_all(dir).unwrap();
            fs::write(dir.join(ENTRY), ver.as_bytes()).unwrap();
            let h = format!("{:x}", Sha256::digest(ver.as_bytes()));
            fs::write(dir.join(PROVENANCE), format!("\u{feff}{{\"version\":\"{ver}\",\"files\":{{\"mole.ps1\":\"{h}\"}}}}")).unwrap();
        };
        write(&res.path().join("mole"), "1.48.0");
        write(&updates_root(data.path()).join("1.50.0"), "1.50.0");
        let eng = MoleEngine::new(Some(res.path().to_path_buf()), Some(data.path().to_path_buf()), false);
        let loc = eng.locate().ok().unwrap();
        assert_eq!(loc.version.as_deref(), Some("1.50.0"));
        assert_eq!(loc.source, MoleSource::Updated);
    }

    #[test]
    fn versions_compare_numerically() {
        use std::cmp::Ordering::*;
        assert_eq!(cmp_versions("1.48.0", "1.9.0"), Greater);
        assert_eq!(cmp_versions("V1.48.0-windows", "1.48.0"), Equal);
        assert_eq!(cmp_versions("v0.1.0", "0.2.0"), Less);
    }

    #[test]
    fn strips_extended_path_prefix() {
        assert_eq!(plain_path(Path::new(r"\\?\C:\Users\a\mole")), PathBuf::from(r"C:\Users\a\mole"));
        assert_eq!(plain_path(Path::new(r"\\?\UNC\srv\share\mole")), PathBuf::from(r"\\srv\share\mole"));
        assert_eq!(plain_path(Path::new(r"C:\x")), PathBuf::from(r"C:\x"));
    }

    #[test]
    fn quotes_powershell_literals() {
        assert_eq!(ps_quote(r"C:\a'b"), r"'C:\a''b'");
    }

    #[test]
    fn parses_export_list() {
        let base = std::env::temp_dir();
        let p = |n: &str| base.join(n).display().to_string();
        let txt = format!(
            "# Mole Cleanup Preview - 2026\n#\n# How to protect files:\n# 1. Copy any path below\n#\n\n# User temp files (>7d old)\n{}\n{}\nrelative\\ignored.tmp\n\n# uv cache\n{}\n",
            p("x.tmp"),
            p("y.tmp"),
            p("uv")
        );
        let g = parse_clean_list(&txt);
        assert_eq!(g.len(), 2);
        assert_eq!(g[0].description, "User temp files (>7d old)");
        assert_eq!(g[0].paths.len(), 2);
        let out = "  ○ User temp files (>7d old) (145 items, 58,2MB dry)\n  ○ uv cache\n";
        assert!(is_measured(out, "User temp files (>7d old)"));
        assert!(!is_measured(out, "uv cache"));
    }

    #[test]
    fn owner_managed_and_outside_profile_are_never_planned() {
        let home = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        let f = home.path().join("old.log");
        fs::write(&f, b"0123456789").unwrap();
        let owned = home.path().join("uv");
        fs::create_dir_all(&owned).unwrap();
        let far = outside.path().join("far.log");
        fs::write(&far, b"x").unwrap();
        let groups = vec![
            MoleGroup { description: "Old log files".into(), paths: vec![f.clone(), far, f.clone()] },
            MoleGroup { description: "uv cache".into(), paths: vec![owned] },
        ];
        let stdout = "○ Old log files (2 items, 11B dry)\n○ uv cache\n";
        let ctx = JobContext::detached();
        let plan = build_plan(groups, stdout, home.path(), &[], &ctx).unwrap();
        assert_eq!(plan.categories.len(), 1);
        let c = &plan.categories[0];
        assert_eq!(c.id, "mole:Old log files");
        assert_eq!(c.items.len(), 1);
        assert_eq!(c.items[0].size, 10);
        assert_eq!(c.items[0].root, home.path());
        assert!(c.items[0].keep_parents);
    }
}
