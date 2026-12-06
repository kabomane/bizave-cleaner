use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;

use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_32KEY, KEY_WOW64_64KEY};
use winreg::RegKey;

use super::{AppEntry, UninstallOutcome};
use crate::app_core::types::{ActionPlan, PlanCategory, PlanItem, SCHEMA_VERSION};
use crate::app_core::{AppError, AppResult, JobContext};
use crate::engines::native::scan::dir_size;
use crate::platforms;
use crate::security::{is_protected, is_reparse, is_strictly_within};

const UNINSTALL_KEY: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall";
const ERROR_ELEVATION_REQUIRED: i32 = 740;

struct Source {
    tag: &'static str,
    machine: bool,
    flags: u32,
    scope: &'static str,
    arch: &'static str,
}

const SOURCES: &[Source] = &[
    Source { tag: "HKLM64", machine: true, flags: KEY_WOW64_64KEY, scope: "machine", arch: "x64" },
    Source { tag: "HKLM32", machine: true, flags: KEY_WOW64_32KEY, scope: "machine", arch: "x86" },
    Source { tag: "HKCU", machine: false, flags: 0, scope: "user", arch: "x64" },
];

fn open_root(src: &Source) -> Option<RegKey> {
    RegKey::predef(if src.machine { HKEY_LOCAL_MACHINE } else { HKEY_CURRENT_USER })
        .open_subkey_with_flags(UNINSTALL_KEY, KEY_READ | src.flags)
        .ok()
}

fn s(key: &RegKey, name: &str) -> Option<String> {
    key.get_value::<String, _>(name)
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

fn entry_from(src: &Source, key_name: &str, key: &RegKey) -> Option<AppEntry> {
    let name = s(key, "DisplayName")?;
    if key.get_value::<u32, _>("SystemComponent").unwrap_or(0) == 1 {
        return None;
    }
    if s(key, "ParentKeyName").is_some() || s(key, "ReleaseType").is_some() {
        return None; // mises à jour et composants dépendants
    }
    let uninstall = s(key, "UninstallString");
    Some(AppEntry {
        id: format!("{}|{}", src.tag, key_name),
        name,
        publisher: s(key, "Publisher"),
        version: s(key, "DisplayVersion"),
        size_bytes: key
            .get_value::<u32, _>("EstimatedSize")
            .ok()
            .map(|kb| kb as u64 * 1024),
        install_date: s(key, "InstallDate"),
        install_location: s(key, "InstallLocation"),
        can_uninstall: uninstall.is_some() && key.get_value::<u32, _>("NoRemove").unwrap_or(0) != 1,
        is_msi: key.get_value::<u32, _>("WindowsInstaller").unwrap_or(0) == 1,
        scope: src.scope.into(),
        arch: src.arch.into(),
    })
}

pub fn list_apps() -> AppResult<Vec<AppEntry>> {
    let mut out: Vec<AppEntry> = Vec::new();
    for src in SOURCES {
        let Some(root) = open_root(src) else { continue };
        for key_name in root.enum_keys().flatten() {
            if let Ok(k) = root.open_subkey_with_flags(&key_name, KEY_READ | src.flags) {
                if let Some(e) = entry_from(src, &key_name, &k) {
                    let dup = out.iter().any(|o| {
                        o.name.eq_ignore_ascii_case(&e.name) && o.version == e.version
                    });
                    if !dup {
                        out.push(e);
                    }
                }
            }
        }
    }
    out.sort_by_key(|a| a.name.to_lowercase());
    Ok(out)
}

fn open_by_id(id: &str) -> AppResult<(RegKey, &'static Source)> {
    let (tag, key_name) = id.split_once('|').ok_or_else(|| AppError::Invalid(id.into()))?;
    if key_name.is_empty() || key_name.contains('\\') || key_name.contains('/') {
        return Err(AppError::Invalid(id.into()));
    }
    let src = SOURCES
        .iter()
        .find(|s| s.tag == tag)
        .ok_or_else(|| AppError::Invalid(id.into()))?;
    let root = open_root(src).ok_or_else(|| AppError::NotFound(id.into()))?;
    let key = root
        .open_subkey_with_flags(key_name, KEY_READ | src.flags)
        .map_err(|_| AppError::NotFound(id.into()))?;
    Ok((key, src))
}

fn msi_guid(s: &str) -> Option<String> {
    let start = s.find('{')?;
    let end = s[start..].find('}')? + start;
    let g = &s[start..=end];
    let ok = g.len() == 38 && g[1..37].chars().all(|c| c.is_ascii_hexdigit() || c == '-');
    ok.then(|| g.to_string())
}

/// Découpe une UninstallString en exécutable + arguments bruts, sans passer par un shell.
fn parse_command(cmdline: &str) -> AppResult<(PathBuf, String)> {
    let t = cmdline.trim();
    let lower = t.to_lowercase();
    if lower.starts_with("msiexec") || lower.contains("\\msiexec.exe") {
        let guid = msi_guid(t).ok_or_else(|| AppError::Invalid("GUID MSI introuvable".into()))?;
        return Ok((platforms::system32().join("msiexec.exe"), format!("/x {guid}")));
    }
    let (exe, rest) = if let Some(stripped) = t.strip_prefix('"') {
        let end = stripped.find('"').ok_or_else(|| AppError::Invalid("guillemet non fermé".into()))?;
        (stripped[..end].to_string(), stripped[end + 1..].trim().to_string())
    } else {
        let idx = lower.find(".exe").ok_or_else(|| AppError::Invalid("exécutable introuvable".into()))?;
        (t[..idx + 4].to_string(), t[idx + 4..].trim().to_string())
    };
    let mut exe = PathBuf::from(exe.trim());
    if !exe.is_absolute() {
        exe = platforms::system32().join(exe);
    }
    if !exe.is_file() {
        return Err(AppError::NotFound(exe.display().to_string()));
    }
    Ok((exe, rest))
}

/// Lance le désinstalleur officiel de l'application (avec son interface) et attend sa fin.
pub fn uninstall(id: &str) -> AppResult<UninstallOutcome> {
    let (key, _) = open_by_id(id)?;
    let cmdline = s(&key, "UninstallString")
        .ok_or_else(|| AppError::Unsupported("aucun désinstalleur déclaré".into()))?;
    drop(key);
    let (exe, args) = parse_command(&cmdline)?;
    let mut cmd = Command::new(&exe);
    if !args.is_empty() {
        cmd.raw_arg(&args);
    }
    let exit_code = match cmd.spawn() {
        Ok(mut child) => child.wait()?.code(),
        Err(e) if e.raw_os_error() == Some(ERROR_ELEVATION_REQUIRED) => {
            Some(platforms::shell_execute_wait(&exe, &args, "runas", false)?)
        }
        Err(e) => return Err(e.into()),
    };
    // Certains désinstalleurs se relancent dans un autre processus : on vérifie le registre.
    std::thread::sleep(std::time::Duration::from_millis(800));
    let still_installed = open_by_id(id).is_ok();
    Ok(UninstallOutcome { exit_code, still_installed })
}

const GENERIC_NAMES: &[&str] = &[
    "microsoft", "windows", "common files", "packages", "temp", "programs", "google", "mozilla",
    "nvidia", "amd", "intel", "apple", "adobe", "steam", "java", "python", "node", "npm",
];

fn valid_name(n: &str) -> Option<String> {
    let n = n.trim();
    if n.len() < 3
        || n.contains(['\\', '/', ':', '*', '?', '"', '<', '>', '|'])
        || n.contains("..")
        || GENERIC_NAMES.contains(&n.to_lowercase().as_str())
    {
        None
    } else {
        Some(n.to_string())
    }
}

/// Recherche des résidus après désinstallation : uniquement des dossiers portant exactement
/// le nom de l'application dans des emplacements connus. Envoi forcé vers la Corbeille.
pub fn scan_leftovers(
    name: &str,
    publisher: Option<&str>,
    install_location: Option<&str>,
    ctx: &JobContext,
) -> AppResult<ActionPlan> {
    let name = valid_name(name).ok_or_else(|| AppError::Invalid("nom d'application trop générique".into()))?;
    if list_apps()?.iter().any(|a| a.name.eq_ignore_ascii_case(&name)) {
        return Err(AppError::Invalid("application toujours installée".into()));
    }
    let publisher = publisher.and_then(valid_name);

    let mut roots: Vec<PathBuf> = Vec::new();
    for v in ["APPDATA", "LOCALAPPDATA"] {
        if let Some(p) = platforms::env_path(v) {
            roots.push(p);
        }
    }
    roots.extend(platforms::program_data());
    let pf = platforms::program_files();

    let mut candidates: Vec<(PathBuf, PathBuf)> = Vec::new();
    for r in roots.iter().chain(pf.iter()) {
        candidates.push((r.join(&name), r.clone()));
        if let Some(p) = &publisher {
            candidates.push((r.join(p).join(&name), r.clone()));
        }
    }
    if let Some(loc) = install_location.map(|l| PathBuf::from(l.trim().trim_matches('"'))) {
        if let Some(root) = pf.iter().find(|r| is_strictly_within(&loc, r)) {
            candidates.push((loc.clone(), root.clone()));
        }
    }

    let mut items = Vec::new();
    let mut total = 0;
    for (path, root) in candidates {
        ctx.check()?;
        if items.iter().any(|i: &PlanItem| i.path == path) || is_protected(&path) {
            continue;
        }
        let Ok(meta) = std::fs::symlink_metadata(&path) else { continue };
        if !meta.is_dir() || is_reparse(&meta) || !is_strictly_within(&path, &root) {
            continue;
        }
        let (bytes, _) = dir_size(&path, ctx)?;
        total += bytes;
        items.push(PlanItem {
            path,
            size: bytes,
            modified: None,
            is_dir: true,
            root,
            marker: None,
            keep_parents: false,
        });
    }

    Ok(ActionPlan {
        id: uuid::Uuid::new_v4().to_string(),
        schema_version: SCHEMA_VERSION,
        engine: "native".into(),
        kind: "leftovers".into(),
        title: name,
        created_at: chrono::Utc::now().timestamp(),
        categories: vec![PlanCategory {
            id: "app_leftovers".into(),
            requires_admin: false,
            items,
            total_bytes: total,
            skipped_recent: 0,
            skipped_inaccessible: 0,
            force_trash: true,
        }],
    })
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_msi_guid() {
        let (exe, args) = parse_command("MsiExec.exe /X{12345678-1234-1234-1234-1234567890AB}").unwrap();
        assert!(exe.ends_with("msiexec.exe"));
        assert_eq!(args, "/x {12345678-1234-1234-1234-1234567890AB}");
    }

    #[test]
    fn rejects_generic_names() {
        assert!(valid_name("Microsoft").is_none());
        assert!(valid_name("..\\x").is_none());
        assert_eq!(valid_name(" Foo App ").as_deref(), Some("Foo App"));
    }
}
