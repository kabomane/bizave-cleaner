//! Mises à jour par GitHub Releases, sans serveur ni base de données.
//!
//! - Bizave Cleaner : dernière version publiée du dépôt de l'application. Installation via
//!   l'installateur (version installée) ou remplacement des fichiers (version portable).
//! - Mole : dernière version officielle `V*-windows` de tw93/Mole, téléchargée dans le dossier
//!   de données. Avant d'être utilisée, elle doit passer trois contrôles : empreinte SHA-256
//!   publiée par Mole, signature Authenticode valide de l'éditeur de Mole sur chaque script et
//!   exécutable, puis PROVENANCE.json revérifié à chaque lancement.
//!
//! Aucune requête n'est faite sans action de l'utilisateur ou sans le réglage
//! « vérifier au démarrage ». Rien n'est envoyé hormis la requête HTTP elle-même.
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::app_core::{AppError, AppResult, JobContext};
use crate::engines::mole::{self, cmp_versions};
use crate::security::{is_reparse, safe_remove_dir_all};

pub const APP_REPO: &str = "kabomane/bizave-cleaner";
pub const MOLE_REPO: &str = "tw93/Mole";
/// Éditeur dont la signature est exigée sur chaque fichier exécutable de Mole.
pub const MOLE_SIGNER: &str = "CN=Faberon Technology Limited";
const SUMS: &str = "SHA256SUMS.txt";
const MAX_DOWNLOAD: u64 = 250 * 1024 * 1024;
const PORTABLE_MARKER: &str = ".portable";
const MOLE_KEEP: [&str; 6] = ["mole.ps1", "VERSION", "LICENSE", "appfiles.json", "bin", "lib"];

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Asset {
    pub name: String,
    pub url: String,
    pub size: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Release {
    pub tag: String,
    pub version: String,
    pub name: String,
    pub notes: String,
    pub page: String,
    pub published_at: String,
    #[serde(skip)]
    pub assets: Vec<Asset>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ComponentStatus {
    pub current: Option<String>,
    pub latest: Option<Release>,
    pub update_available: bool,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateStatus {
    pub app: ComponentStatus,
    pub mole: ComponentStatus,
    pub portable: bool,
    pub checked_at: i64,
}

// ------------------------------------------------------------------------ Réseau

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(15))
        .timeout_read(Duration::from_secs(60))
        .user_agent(concat!("BizaveCleaner/", env!("CARGO_PKG_VERSION")))
        .build()
}

fn net(e: ureq::Error) -> AppError {
    match e {
        ureq::Error::Status(404, _) => AppError::Network("dépôt ou version introuvable (dépôt privé ?)".into()),
        ureq::Error::Status(403, _) => AppError::Network("limite de requêtes GitHub atteinte, réessayez plus tard".into()),
        ureq::Error::Status(code, _) => AppError::Network(format!("HTTP {code}")),
        other => AppError::Network(other.to_string()),
    }
}

fn get_text(url: &str) -> AppResult<String> {
    let resp = agent()
        .get(url)
        .set("Accept", "application/vnd.github+json")
        .call()
        .map_err(net)?;
    Ok(resp.into_string()?)
}

fn releases(repo: &str) -> AppResult<Vec<serde_json::Value>> {
    let text = get_text(&format!("https://api.github.com/repos/{repo}/releases?per_page=40"))?;
    serde_json::from_str(&text).map_err(|e| AppError::Network(e.to_string()))
}

fn to_release(v: &serde_json::Value, version: String) -> Release {
    let s = |k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
    let assets = v
        .get("assets")
        .and_then(|a| a.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|x| {
                    Some(Asset {
                        name: x.get("name")?.as_str()?.to_string(),
                        url: x.get("browser_download_url")?.as_str()?.to_string(),
                        size: x.get("size").and_then(|n| n.as_u64()).unwrap_or(0),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    Release {
        tag: s("tag_name"),
        version,
        name: s("name"),
        notes: s("body").chars().take(4000).collect(),
        page: s("html_url"),
        published_at: s("published_at"),
        assets,
    }
}

fn is_version(s: &str) -> bool {
    let parts: Vec<&str> = s.split('.').collect();
    parts.len() == 3 && parts.iter().all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))
}

fn latest(repo: &str, version_of: impl Fn(&str) -> Option<String>) -> AppResult<Option<Release>> {
    Ok(releases(repo)?
        .iter()
        .filter(|r| !r.get("draft").and_then(|d| d.as_bool()).unwrap_or(false))
        .filter(|r| !r.get("prerelease").and_then(|d| d.as_bool()).unwrap_or(false))
        .filter_map(|r| {
            let tag = r.get("tag_name")?.as_str()?;
            let ver = version_of(tag)?;
            Some(to_release(r, ver))
        })
        .max_by(|a, b| cmp_versions(&a.version, &b.version)))
}

pub fn latest_app() -> AppResult<Option<Release>> {
    latest(APP_REPO, |tag| tag.strip_prefix('v').filter(|v| is_version(v)).map(str::to_string))
}

pub fn latest_mole() -> AppResult<Option<Release>> {
    latest(MOLE_REPO, |tag| {
        tag.strip_prefix('V')
            .and_then(|t| t.strip_suffix("-windows"))
            .filter(|v| is_version(v))
            .map(str::to_string)
    })
}

fn component(current: Option<String>, latest: AppResult<Option<Release>>) -> ComponentStatus {
    match latest {
        Ok(l) => {
            let update_available = match (&current, &l) {
                (Some(c), Some(r)) => cmp_versions(&r.version, c) == std::cmp::Ordering::Greater,
                (None, Some(_)) => true,
                _ => false,
            };
            ComponentStatus { current, latest: l, update_available, error: None }
        }
        Err(e) => ComponentStatus { current, latest: None, update_available: false, error: Some(e.to_string()) },
    }
}

pub fn check(mole_current: Option<String>, portable: bool) -> UpdateStatus {
    UpdateStatus {
        app: component(Some(env!("CARGO_PKG_VERSION").to_string()), latest_app()),
        mole: component(mole_current, if cfg!(windows) { latest_mole() } else { Ok(None) }),
        portable,
        checked_at: chrono::Utc::now().timestamp(),
    }
}

// --------------------------------------------------------------- Téléchargement

fn find<'a>(rel: &'a Release, pred: impl Fn(&str) -> bool) -> AppResult<&'a Asset> {
    rel.assets
        .iter()
        .find(|a| pred(&a.name))
        .ok_or_else(|| AppError::NotFound(format!("fichier attendu absent de {}", rel.tag)))
}

/// Empreinte attendue pour `name` dans un fichier au format `sha256sum`.
pub fn expected_hash(sums: &str, name: &str) -> Option<String> {
    for line in sums.lines() {
        let mut it = line.split_whitespace();
        let (Some(h), Some(n)) = (it.next(), it.next()) else { continue };
        if n.trim_start_matches('*') == name && h.len() == 64 && h.chars().all(|c| c.is_ascii_hexdigit()) {
            return Some(h.to_ascii_lowercase());
        }
    }
    None
}

/// Télécharge en calculant le SHA-256 au fil de l'eau.
fn download(asset: &Asset, dest: &Path, ctx: &JobContext) -> AppResult<String> {
    let resp = agent().get(&asset.url).call().map_err(net)?;
    let mut reader = resp.into_reader().take(MAX_DOWNLOAD + 1);
    let mut file = File::create(dest)?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
    let mut total = 0u64;
    loop {
        if ctx.is_cancelled() {
            drop(file);
            let _ = fs::remove_file(dest);
            return Err(AppError::Cancelled);
        }
        let n = reader.read(&mut buf)?;
        if n == 0 {
            break;
        }
        total += n as u64;
        if total > MAX_DOWNLOAD {
            drop(file);
            let _ = fs::remove_file(dest);
            return Err(AppError::Integrity("fichier trop volumineux".into()));
        }
        hasher.update(&buf[..n]);
        file.write_all(&buf[..n])?;
        ctx.progress("download", total, asset.size, total, Some(asset.name.clone()));
    }
    file.flush()?;
    Ok(format!("{:x}", hasher.finalize()))
}

/// Télécharge un fichier de la version et vérifie son empreinte publiée.
fn fetch_verified(rel: &Release, asset: &Asset, dest: &Path, ctx: &JobContext) -> AppResult<String> {
    let sums = get_text(&find(rel, |n| n == SUMS)?.url)?;
    let expected = expected_hash(&sums, &asset.name)
        .ok_or_else(|| AppError::Integrity(format!("empreinte absente pour {}", asset.name)))?;
    let got = download(asset, dest, ctx)?;
    if got != expected {
        let _ = fs::remove_file(dest);
        return Err(AppError::Integrity(format!("empreinte différente pour {}", asset.name)));
    }
    Ok(got)
}

fn zip_err(e: zip::result::ZipError) -> AppError {
    AppError::Integrity(format!("archive illisible : {e}"))
}

/// Extrait une archive ; `keep` filtre sur le chemin relatif. Les chemins sortant du
/// dossier cible sont refusés par `enclosed_name`.
fn extract(archive: &Path, dest: &Path, keep: impl Fn(&Path) -> bool) -> AppResult<()> {
    let mut ar = zip::ZipArchive::new(File::open(archive)?).map_err(zip_err)?;
    let mut total = 0u64;
    for i in 0..ar.len() {
        let mut f = ar.by_index(i).map_err(zip_err)?;
        let Some(rel) = f.enclosed_name() else { continue };
        let rel: PathBuf = rel.to_path_buf();
        if !keep(&rel) {
            continue;
        }
        let out = dest.join(&rel);
        if f.is_dir() {
            fs::create_dir_all(&out)?;
            continue;
        }
        total += f.size();
        if total > MAX_DOWNLOAD * 2 {
            return Err(AppError::Integrity("archive trop volumineuse".into()));
        }
        if let Some(p) = out.parent() {
            fs::create_dir_all(p)?;
        }
        let mut o = File::create(&out)?;
        std::io::copy(&mut f, &mut o)?;
    }
    Ok(())
}

fn remove_tree(p: &Path) {
    if fs::symlink_metadata(p).is_ok() {
        let _ = safe_remove_dir_all(p);
    }
}

fn hash_tree(dir: &Path) -> AppResult<serde_json::Map<String, serde_json::Value>> {
    let mut files = std::collections::BTreeMap::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in fs::read_dir(&d)?.flatten() {
            let p = e.path();
            let m = fs::symlink_metadata(&p)?;
            if is_reparse(&m) {
                return Err(AppError::Integrity(format!("lien inattendu : {}", p.display())));
            }
            if m.is_dir() {
                stack.push(p);
                continue;
            }
            let rel = p.strip_prefix(dir).unwrap_or(&p).to_string_lossy().replace('\\', "/");
            if rel == mole::PROVENANCE {
                continue;
            }
            files.insert(rel, serde_json::Value::String(format!("{:x}", Sha256::digest(fs::read(&p)?))));
        }
    }
    Ok(files.into_iter().collect())
}

/// Exige une signature Authenticode valide de l'éditeur de Mole sur chaque script et exécutable.
fn verify_signatures(dir: &Path) -> AppResult<()> {
    if !cfg!(windows) {
        return Ok(());
    }
    let script = format!(
        "Get-ChildItem -LiteralPath {} -Recurse -File -Include *.ps1,*.psm1,*.exe | ForEach-Object {{ $s = Get-AuthenticodeSignature -LiteralPath $_.FullName; '{{0}}|{{1}}|{{2}}' -f $_.FullName, $s.Status, $s.SignerCertificate.Subject }}",
        mole::ps_quote(&dir.to_string_lossy())
    );
    let (out, _, _) = mole::run_powershell(&script, None, Duration::from_secs(180), None)?;
    let mut checked = 0;
    for line in out.lines().filter(|l| l.contains('|')) {
        let parts: Vec<&str> = line.splitn(3, '|').collect();
        if parts.len() != 3 || parts[1].trim() != "Valid" || !parts[2].contains(MOLE_SIGNER) {
            return Err(AppError::Integrity(format!("signature non valide : {}", parts[0])));
        }
        checked += 1;
    }
    if checked == 0 {
        return Err(AppError::Integrity("aucune signature vérifiable".into()));
    }
    Ok(())
}

/// Télécharge, vérifie et installe la dernière version de Mole dans le dossier de données.
pub fn update_mole(data_dir: &Path, ctx: &JobContext) -> AppResult<String> {
    if !cfg!(windows) {
        return Err(AppError::Unsupported("Mole Windows uniquement".into()));
    }
    let rel = latest_mole()?.ok_or_else(|| AppError::NotFound("version de Mole".into()))?;
    let zip_name = format!("mole-{}-x64.zip", rel.version);
    let asset = find(&rel, |n| n == zip_name)?.clone();
    let root = mole::updates_root(data_dir);
    fs::create_dir_all(&root)?;
    let archive = root.join("download.zip");
    let archive_sha = fetch_verified(&rel, &asset, &archive, ctx)?;

    ctx.progress_now("verify", 0, 0, 0, None);
    let staging = root.join(format!(".staging-{}", rel.version));
    remove_tree(&staging);
    fs::create_dir_all(&staging)?;
    let result = (|| {
        extract(&archive, &staging, |rel| {
            let first = rel.components().next().map(|c| c.as_os_str().to_string_lossy().to_string()).unwrap_or_default();
            MOLE_KEEP.contains(&first.as_str()) && rel.extension().map(|e| e != "go").unwrap_or(true)
        })?;
        if !staging.join("mole.ps1").is_file() {
            return Err(AppError::Integrity("mole.ps1 absent de l'archive".into()));
        }
        verify_signatures(&staging)?;
        let files = hash_tree(&staging)?;
        let prov = serde_json::json!({
            "source": "github-release",
            "repository": format!("https://github.com/{MOLE_REPO}"),
            "tag": rel.tag,
            "version": rel.version,
            "archive": asset.name,
            "archiveSha256": archive_sha,
            "signer": MOLE_SIGNER,
            "fetchedAt": chrono::Utc::now().to_rfc3339(),
            "license": "GPL-3.0",
            "files": files,
        });
        fs::write(staging.join(mole::PROVENANCE), serde_json::to_vec_pretty(&prov).unwrap_or_default())?;
        mole::verify_bundle(&staging)?;
        Ok(())
    })();
    let _ = fs::remove_file(&archive);
    if let Err(e) = result {
        remove_tree(&staging);
        return Err(e);
    }

    let final_dir = root.join(&rel.version);
    remove_tree(&final_dir);
    fs::rename(&staging, &final_dir)?;
    // Une seule copie téléchargée est conservée.
    if let Ok(rd) = fs::read_dir(&root) {
        for e in rd.flatten() {
            let p = e.path();
            if p != final_dir && p.is_dir() {
                remove_tree(&p);
            }
        }
    }
    Ok(rel.version)
}

// ------------------------------------------------------------------ Application

/// Dossier de l'exécutable si l'application tourne en mode portable (fichier `.portable`).
pub fn portable_dir() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?.to_path_buf();
    dir.join(PORTABLE_MARKER).is_file().then_some(dir)
}

/// Supprime les restes d'une mise à jour portable précédente.
pub fn cleanup_after_update(dir: &Path) {
    if let Ok(rd) = fs::read_dir(dir) {
        for e in rd.flatten() {
            let p = e.path();
            if p.extension().map(|x| x == "old").unwrap_or(false) {
                if p.is_dir() {
                    remove_tree(&p);
                } else {
                    let _ = fs::remove_file(&p);
                }
            }
        }
    }
    remove_tree(&dir.join(".update"));
}

/// Prépare la mise à jour de l'application. Retourne `true` si l'application doit quitter.
pub fn update_app(portable: Option<&Path>, ctx: &JobContext) -> AppResult<bool> {
    let rel = latest_app()?.ok_or_else(|| AppError::NotFound("version publiée".into()))?;
    if cmp_versions(&rel.version, env!("CARGO_PKG_VERSION")) != std::cmp::Ordering::Greater {
        return Err(AppError::Invalid("déjà à jour".into()));
    }
    // Seule la version portable est publiée désormais : sans installateur dans la version,
    // l'exécutable est mis à jour sur place, quel que soit son mode.
    let has_setup = rel.assets.iter().any(|a| a.name.ends_with("-x64-setup.exe"));
    let exe_dir = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf));
    let portable = match (portable, has_setup) {
        (Some(d), _) => Some(d.to_path_buf()),
        (None, false) => Some(exe_dir.ok_or_else(|| AppError::NotFound("dossier de l'exécutable".into()))?),
        (None, true) => None,
    };
    match portable.as_deref() {
        Some(dir) => {
            let asset = find(&rel, |n| n.ends_with("-x64-portable.zip"))?.clone();
            let work = dir.join(".update");
            remove_tree(&work);
            fs::create_dir_all(&work)?;
            let archive = work.join(&asset.name);
            fetch_verified(&rel, &asset, &archive, ctx)?;
            let staging = work.join("staging");
            fs::create_dir_all(&staging)?;
            extract(&archive, &staging, |_| true)?;
            apply_portable(dir, &staging)?;
            Ok(true)
        }
        None => {
            let asset = find(&rel, |n| n.ends_with("-x64-setup.exe"))?.clone();
            let work = std::env::temp_dir().join("bizave-cleaner-update");
            fs::create_dir_all(&work)?;
            let setup = work.join(&asset.name);
            fetch_verified(&rel, &asset, &setup, ctx)?;
            std::process::Command::new(&setup).spawn()?;
            Ok(true)
        }
    }
}

/// Remplace l'exécutable (renommé en .old, possible même en cours d'exécution) et le moteur
/// embarqué, puis relance. En cas d'échec, l'ancien exécutable est remis en place.
fn apply_portable(dir: &Path, staging: &Path) -> AppResult<()> {
    let current = std::env::current_exe()?;
    let new_exe = fs::read_dir(staging)?
        .flatten()
        .map(|e| e.path())
        .find(|p| p.is_file() && p.extension().map(|x| x.eq_ignore_ascii_case("exe")).unwrap_or(false))
        .ok_or_else(|| AppError::Integrity("exécutable absent de l'archive".into()))?;
    let old = current.with_extension("exe.old");
    let _ = fs::remove_file(&old);
    fs::rename(&current, &old)?;
    if let Err(e) = fs::rename(&new_exe, &current) {
        let _ = fs::rename(&old, &current);
        return Err(e.into());
    }
    let new_mole = staging.join("mole");
    if new_mole.is_dir() {
        let cur_mole = dir.join("mole");
        let old_mole = dir.join("mole.old");
        remove_tree(&old_mole);
        if cur_mole.exists() {
            let _ = fs::rename(&cur_mole, &old_mole);
        }
        let _ = fs::rename(&new_mole, &cur_mole);
    }
    std::process::Command::new(&current).current_dir(dir).spawn()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_sha256sums() {
        let sums = "589749c3d32897ae67093db193d1c1d5a901488b4098abfb31031ce9e16fd7f7  mole-1.48.0-x64.zip\n\nABCDEF0123456789abcdef0123456789abcdef0123456789abcdef0123456789 *status.exe\n";
        assert_eq!(
            expected_hash(sums, "mole-1.48.0-x64.zip").as_deref(),
            Some("589749c3d32897ae67093db193d1c1d5a901488b4098abfb31031ce9e16fd7f7")
        );
        assert!(expected_hash(sums, "status.exe").unwrap().starts_with("abcdef"));
        assert!(expected_hash(sums, "absent.zip").is_none());
    }

    #[test]
    fn only_plain_versions_are_accepted() {
        assert!(is_version("1.48.0"));
        assert!(!is_version("1.48"));
        assert!(!is_version("1.48.0-beta"));
    }

    #[test]
    fn update_detection() {
        let rel = |v: &str| Release {
            tag: format!("v{v}"),
            version: v.into(),
            name: String::new(),
            notes: String::new(),
            page: String::new(),
            published_at: String::new(),
            assets: Vec::new(),
        };
        assert!(component(Some("0.1.0".into()), Ok(Some(rel("0.2.0")))).update_available);
        assert!(!component(Some("0.2.0".into()), Ok(Some(rel("0.2.0")))).update_available);
        assert!(component(None, Ok(Some(rel("1.0.0")))).update_available);
        let err = component(Some("0.1.0".into()), Err(AppError::Network("x".into())));
        assert!(!err.update_available && err.error.is_some());
    }
}
