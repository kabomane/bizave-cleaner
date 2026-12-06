//! Implémentation Windows : dossiers connus, catégories, élévation ciblée, outils système.
use std::ffi::OsStr;
use std::fs;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::app_core::types::{CategoryGroup, Risk};
use crate::app_core::{AppError, AppResult};
use crate::engines::native::targets::{CleanTarget, TargetMode};

use super::{env_path, home};

pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub fn windows_dir() -> PathBuf {
    env_path("SystemRoot").unwrap_or_else(|| PathBuf::from(r"C:\Windows"))
}

pub fn system32() -> PathBuf {
    windows_dir().join("System32")
}

fn local_app_data() -> Option<PathBuf> {
    env_path("LOCALAPPDATA").or_else(dirs::data_local_dir)
}

fn app_data() -> Option<PathBuf> {
    env_path("APPDATA").or_else(dirs::data_dir)
}

pub fn program_data() -> Option<PathBuf> {
    env_path("ProgramData")
}

pub fn program_files() -> Vec<PathBuf> {
    ["ProgramFiles", "ProgramFiles(x86)", "ProgramW6432"]
        .iter()
        .filter_map(|v| env_path(v))
        .collect()
}

/// Dossiers qui ne peuvent jamais être supprimés eux-mêmes (ni leurs ancêtres).
pub fn protected_dirs() -> Vec<PathBuf> {
    let mut v = vec![windows_dir(), system32()];
    v.extend(program_files());
    v.extend(program_data());
    v.extend(local_app_data());
    v.extend(app_data());
    if let Some(h) = home() {
        v.push(h.clone());
        for d in [
            "Documents", "Desktop", "Pictures", "Videos", "Music", "Downloads", "OneDrive",
            ".ssh", ".gnupg", "source", "repos",
        ] {
            v.push(h.join(d));
        }
    }
    for d in [
        dirs::document_dir(),
        dirs::desktop_dir(),
        dirs::picture_dir(),
        dirs::video_dir(),
        dirs::audio_dir(),
        dirs::download_dir(),
    ]
    .into_iter()
    .flatten()
    {
        v.push(d);
    }
    if let Some(od) = env_path("OneDrive") {
        v.push(od);
    }
    v
}

/// Sous-dossiers de profils Chromium contenant un dossier de cache donné.
fn chromium_profiles(user_data: &Path, sub: &[&str]) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let Ok(rd) = fs::read_dir(user_data) else {
        return out;
    };
    for e in rd.flatten() {
        let p = e.path();
        let name = e.file_name().to_string_lossy().to_string();
        if !(name == "Default" || name.starts_with("Profile ") || name == "Guest Profile") {
            continue;
        }
        for s in sub {
            let c = p.join(s);
            if c.is_dir() {
                out.push(c);
            }
        }
    }
    out
}

fn existing(paths: Vec<PathBuf>) -> Vec<PathBuf> {
    paths.into_iter().filter(|p| p.is_dir()).collect()
}

fn target(
    id: &'static str,
    group: CategoryGroup,
    risk: Risk,
    requires_admin: bool,
    min_age_hours: u64,
    roots: Vec<PathBuf>,
) -> CleanTarget {
    CleanTarget {
        id,
        group,
        risk,
        requires_admin,
        min_age_hours,
        mode: TargetMode::Files,
        roots,
    }
}

/// Catégories prises en charge par le moteur natif sous Windows.
/// Seuls des caches et fichiers temporaires reconstruisibles sont visés.
pub fn targets() -> Vec<CleanTarget> {
    let lad = local_app_data();
    let ad = app_data();
    let h = home();
    let win = windows_dir();
    let mut t = Vec::new();

    // --- Système et utilisateur -------------------------------------------------
    let mut temp_roots = Vec::new();
    if let Some(tmp) = env_path("TEMP") {
        temp_roots.push(tmp);
    } else if let Some(l) = &lad {
        temp_roots.push(l.join("Temp"));
    }
    t.push(target("user_temp", CategoryGroup::Clean, Risk::Low, false, 24, existing(temp_roots)));

    t.push(target(
        "windows_temp",
        CategoryGroup::Clean,
        Risk::Low,
        true,
        24,
        existing(vec![win.join("Temp")]),
    ));

    let mut browser = Vec::new();
    if let Some(l) = &lad {
        let chromium_sub = ["Cache", "Code Cache", "GPUCache", "Service Worker\\CacheStorage"];
        for ud in [
            l.join(r"Google\Chrome\User Data"),
            l.join(r"Microsoft\Edge\User Data"),
            l.join(r"BraveSoftware\Brave-Browser\User Data"),
            l.join(r"Vivaldi\User Data"),
        ] {
            browser.extend(chromium_profiles(&ud, &chromium_sub));
        }
        if let Ok(rd) = fs::read_dir(l.join(r"Mozilla\Firefox\Profiles")) {
            for e in rd.flatten() {
                let c = e.path().join("cache2");
                if c.is_dir() {
                    browser.push(c);
                }
            }
        }
    }
    t.push(target("browser_cache", CategoryGroup::Clean, Risk::Low, false, 0, browser));

    let mut shader = Vec::new();
    if let Some(l) = &lad {
        for s in [
            "D3DSCache",
            r"NVIDIA\DXCache",
            r"NVIDIA\GLCache",
            r"AMD\DxCache",
            r"AMD\DxcCache",
            r"AMD\VkCache",
            r"Intel\ShaderCache",
        ] {
            shader.push(l.join(s));
        }
    }
    t.push(target("shader_cache", CategoryGroup::Clean, Risk::Low, false, 0, existing(shader)));

    let mut crash = Vec::new();
    if let Some(l) = &lad {
        crash.push(l.join("CrashDumps"));
        crash.push(l.join(r"Microsoft\Windows\WER\ReportArchive"));
        crash.push(l.join(r"Microsoft\Windows\WER\ReportQueue"));
    }
    t.push(target("crash_reports", CategoryGroup::Clean, Risk::Low, false, 0, existing(crash)));

    t.push(target(
        "windows_update_cache",
        CategoryGroup::Clean,
        Risk::Medium,
        true,
        72,
        existing(vec![win.join(r"SoftwareDistribution\Download")]),
    ));

    // --- Développement ----------------------------------------------------------
    let dev = |id: &'static str, risk: Risk, roots: Vec<PathBuf>| {
        target(id, CategoryGroup::Dev, risk, false, 0, existing(roots))
    };
    if let Some(l) = &lad {
        t.push(dev("dev_npm", Risk::Low, vec![l.join(r"npm-cache\_cacache")]));
        t.push(dev("dev_yarn", Risk::Low, vec![l.join(r"Yarn\Cache")]));
        t.push(dev("dev_pip", Risk::Low, vec![l.join(r"pip\Cache")]));
        t.push(dev("dev_go", Risk::Low, vec![l.join("go-build")]));
        t.push(dev(
            "dev_nuget",
            Risk::Low,
            vec![l.join(r"NuGet\v3-cache"), l.join(r"NuGet\plugins-cache")],
        ));
    }
    if let Some(h) = &h {
        t.push(dev(
            "dev_cargo",
            Risk::Low,
            vec![h.join(r".cargo\registry\cache"), h.join(r".cargo\registry\src")],
        ));
        t.push(dev("dev_gradle", Risk::Medium, vec![h.join(r".gradle\caches")]));
    }
    if let Some(a) = &ad {
        t.push(dev(
            "dev_vscode",
            Risk::Low,
            ["Cache", "CachedData", "Code Cache", "GPUCache", "CachedExtensionVSIXs"]
                .iter()
                .map(|s| a.join("Code").join(s))
                .collect(),
        ));
    }
    t.push(CleanTarget {
        id: "dev_projects",
        group: CategoryGroup::Dev,
        risk: Risk::Medium,
        requires_admin: false,
        min_age_hours: 0,
        mode: TargetMode::ProjectArtifacts,
        roots: Vec::new(),
    });
    t
}

/// Racines autorisées pour l'exécution en mode élevé (bornage strict).
pub fn admin_roots() -> Vec<PathBuf> {
    let win = windows_dir();
    vec![win.join("Temp"), win.join(r"SoftwareDistribution\Download")]
}

fn wide(s: &OsStr) -> Vec<u16> {
    s.encode_wide().chain(std::iter::once(0)).collect()
}

pub fn is_elevated() -> bool {
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::Security::{GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY};
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
    unsafe {
        let mut token: HANDLE = std::ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return false;
        }
        let mut elevation = TOKEN_ELEVATION { TokenIsElevated: 0 };
        let mut ret = 0u32;
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            &mut elevation as *mut _ as *mut core::ffi::c_void,
            std::mem::size_of::<TOKEN_ELEVATION>() as u32,
            &mut ret,
        );
        CloseHandle(token);
        ok != 0 && elevation.TokenIsElevated != 0
    }
}

/// Lance un exécutable via ShellExecuteEx (déclenche UAC avec le verbe `runas`) et attend sa fin.
pub fn shell_execute_wait(file: &Path, params: &str, verb: &str, hidden: bool) -> AppResult<i32> {
    shell_execute_wait_pid(file, params, verb, hidden).map(|(code, _)| code)
}

/// Comme `shell_execute_wait`, et renvoie aussi l'identifiant du processus lancé.
pub fn shell_execute_wait_pid(file: &Path, params: &str, verb: &str, hidden: bool) -> AppResult<(i32, u32)> {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{GetExitCodeProcess, GetProcessId, WaitForSingleObject, INFINITE};
    use windows_sys::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW};
    use windows_sys::Win32::UI::WindowsAndMessaging::{SW_HIDE, SW_SHOWNORMAL};

    let verb_w = wide(OsStr::new(verb));
    let file_w = wide(file.as_os_str());
    let params_w = wide(OsStr::new(params));
    unsafe {
        let mut info: SHELLEXECUTEINFOW = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
        info.fMask = SEE_MASK_NOCLOSEPROCESS;
        info.lpVerb = verb_w.as_ptr();
        info.lpFile = file_w.as_ptr();
        info.lpParameters = if params.is_empty() { std::ptr::null() } else { params_w.as_ptr() };
        info.nShow = if hidden { SW_HIDE as i32 } else { SW_SHOWNORMAL as i32 };
        if ShellExecuteExW(&mut info) == 0 || info.hProcess.is_null() {
            return Err(AppError::ElevationFailed);
        }
        let pid = GetProcessId(info.hProcess);
        WaitForSingleObject(info.hProcess, INFINITE);
        let mut code = 1u32;
        GetExitCodeProcess(info.hProcess, &mut code);
        CloseHandle(info.hProcess);
        Ok((code as i32, pid))
    }
}

/// Relance l'application elle-même avec UAC pour exécuter un plan administrateur borné.
/// Retourne le code de sortie de l'assistant élevé.
pub fn run_elevated_helper(payload: &Path) -> AppResult<i32> {
    let exe = std::env::current_exe()?;
    let p = payload.to_string_lossy();
    if p.contains('"') {
        return Err(AppError::PathRejected(p.to_string()));
    }
    shell_execute_wait(&exe, &format!("--bizave-elevated-exec \"{}\"", p), "runas", true)
}

/// Affiche un élément dans l'Explorateur. Le chemin doit exister.
pub fn reveal(path: &Path) -> AppResult<()> {
    if !path.exists() {
        return Err(AppError::NotFound(path.display().to_string()));
    }
    let s = path.to_string_lossy();
    if s.contains('"') {
        return Err(AppError::PathRejected(s.to_string()));
    }
    Command::new(windows_dir().join("explorer.exe"))
        .raw_arg(format!("/select,\"{}\"", s))
        .spawn()?;
    Ok(())
}

/// Outils système Windows lancés tels quels (aucun argument provenant de l'interface).
pub fn launch_tool(tool: &str) -> AppResult<()> {
    let s32 = system32();
    let mut cmd = match tool {
        "disk_cleanup" => Command::new(s32.join("cleanmgr.exe")),
        "defrag" => Command::new(s32.join("dfrgui.exe")),
        "storage_sense" => {
            let mut c = Command::new(windows_dir().join("explorer.exe"));
            c.arg("ms-settings:storagesense");
            c
        }
        "resource_monitor" => {
            let mut c = Command::new(s32.join("perfmon.exe"));
            c.arg("/res");
            c
        }
        _ => return Err(AppError::Invalid(tool.into())),
    };
    cmd.spawn()?;
    Ok(())
}

/// Vide le cache DNS du résolveur (ne nécessite pas d'élévation).
pub fn flush_dns() -> AppResult<String> {
    let out = Command::new(system32().join("ipconfig.exe"))
        .arg("/flushdns")
        .creation_flags(CREATE_NO_WINDOW)
        .output()?;
    if out.status.success() {
        Ok("ok".into())
    } else {
        Err(AppError::Other(format!("ipconfig a échoué ({})", out.status)))
    }
}
