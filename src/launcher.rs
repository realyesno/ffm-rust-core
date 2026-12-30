use crate::model::{AppSettings, Flag, LauncherKind};
use crate::parser;
use anyhow::{anyhow, Result};
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Clone, Debug)]
pub struct DetectedInstall {
    pub kind: LauncherKind,
    pub label: String,
    pub exe_path: Option<PathBuf>,
    pub settings_dirs: Vec<PathBuf>,
    pub version_count: usize,
}

impl DetectedInstall {
    pub fn is_found(&self) -> bool {
        self.exe_path.is_some() || !self.settings_dirs.is_empty()
    }
}

pub fn detect_all() -> Vec<DetectedInstall> {
    let mut installs = Vec::new();
    let local = dirs::data_local_dir();

    // Roblox stock
    let mut roblox_dirs = Vec::new();
    let mut roblox_exe = None;
    if let Some(ref base) = local {
        let versions = base.join("Roblox").join("Versions");
        let found = find_roblox_version_dirs(&versions);
        for vdir in &found {
            let candidate = vdir.join("RobloxPlayerBeta.exe");
            if candidate.exists() && roblox_exe.is_none() {
                roblox_exe = Some(candidate);
            }
            roblox_dirs.push(vdir.join("ClientSettings"));
        }
        // Also support global Roblox ClientSettings folder if present or no versions found
        let legacy = base.join("Roblox").join("ClientSettings");
        if legacy.exists() || roblox_dirs.is_empty() {
            roblox_dirs.push(legacy);
        }
    }
    let roblox_version_count = roblox_dirs.len();
    installs.push(DetectedInstall {
        kind: LauncherKind::Roblox,
        label: "Roblox Player".to_string(),
        exe_path: roblox_exe,
        settings_dirs: roblox_dirs,
        version_count: roblox_version_count,
    });

    // Bloxstrap
    installs.push(detect_bootstrapper(
        local.as_deref(),
        LauncherKind::Bloxstrap,
        "Bloxstrap",
        "Bloxstrap",
        "Versions",
        "Bloxstrap.exe",
    ));

    // Fishstrap
    installs.push(detect_bootstrapper(
        local.as_deref(),
        LauncherKind::Fishstrap,
        "Fishstrap",
        "Fishstrap",
        "Versions",
        "Fishstrap.exe",
    ));

    // Voidstrap
    installs.push(detect_bootstrapper(
        local.as_deref(),
        LauncherKind::Voidstrap,
        "Voidstrap",
        "Voidstrap",
        "RblxVersions",
        "Voidstrap.exe",
    ));

    installs
}

fn detect_bootstrapper(
    local: Option<&Path>,
    kind: LauncherKind,
    label: &str,
    folder: &str,
    versions_subdir: &str,
    exe_name: &str,
) -> DetectedInstall {
    let mut exe_path = None;
    let mut settings_dirs = Vec::new();
    let mut version_count = 0;

    if let Some(base) = local {
        let root = base.join(folder);
        let direct_exe = root.join(exe_name);
        if direct_exe.exists() {
            exe_path = Some(direct_exe);
        }
        let mods_cs = root.join("Modifications").join("ClientSettings");
        if root.exists() {
            settings_dirs.push(mods_cs);
        }
        let versions = root.join(versions_subdir);
        let vdirs = find_roblox_version_dirs(&versions);
        version_count = vdirs.len();
        for vdir in vdirs {
            settings_dirs.push(vdir.join("ClientSettings"));
        }
    }

    DetectedInstall {
        kind,
        label: label.to_string(),
        exe_path,
        settings_dirs,
        version_count,
    }
}

fn find_roblox_version_dirs(versions_root: &Path) -> Vec<PathBuf> {
    let Ok(read_dir) = fs::read_dir(versions_root) else {
        return Vec::new();
    };
    let mut dirs_with_time = Vec::new();
    for entry in read_dir.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        if path.join("RobloxPlayerBeta.exe").exists() {
            let mtime = entry
                .metadata()
                .and_then(|m| m.modified())
                .unwrap_or(std::time::SystemTime::UNIX_EPOCH);
            dirs_with_time.push((mtime, path));
        }
    }
    dirs_with_time.sort_by(|a, b| b.0.cmp(&a.0));
    dirs_with_time.into_iter().map(|(_, p)| p).collect()
}

pub fn resolve_target(
    installs: &[DetectedInstall],
    settings: &AppSettings,
) -> (Option<PathBuf>, Vec<PathBuf>, String) {
    match settings.launcher {
        LauncherKind::Custom => {
            let exe = if settings.custom_exe_path.trim().is_empty() {
                None
            } else {
                Some(PathBuf::from(settings.custom_exe_path.trim()))
            };
            let mut dirs = Vec::new();
            if !settings.custom_settings_dir.trim().is_empty() {
                dirs.push(PathBuf::from(settings.custom_settings_dir.trim()));
            } else if let Some(ref e) = exe {
                if let Some(parent) = e.parent() {
                    dirs.push(parent.join("ClientSettings"));
                }
            }
            (exe, dirs, "Custom".to_string())
        }
        LauncherKind::Auto => {
            // Prefer third-party bootstrappers with exe, then Roblox
            for pref in [
                LauncherKind::Fishstrap,
                LauncherKind::Bloxstrap,
                LauncherKind::Voidstrap,
                LauncherKind::Roblox,
            ] {
                if let Some(inst) = installs
                    .iter()
                    .find(|i| i.kind == pref && i.exe_path.is_some())
                {
                    return (
                        inst.exe_path.clone(),
                        inst.settings_dirs.clone(),
                        inst.label.clone(),
                    );
                }
            }
            (None, Vec::new(), "Auto Detect".to_string())
        }
        kind => {
            if let Some(inst) = installs.iter().find(|i| i.kind == kind) {
                (
                    inst.exe_path.clone(),
                    inst.settings_dirs.clone(),
                    inst.label.clone(),
                )
            } else {
                (None, Vec::new(), kind.label().to_string())
            }
        }
    }
}

pub fn apply_flags(
    installs: &[DetectedInstall],
    settings: &AppSettings,
    flags: &[Flag],
) -> Result<String> {
    let (_, dirs, label) = resolve_target(installs, settings);
    if dirs.is_empty() {
        return Err(anyhow!(
            "No ClientSettings folder found for {label}. Choose a custom folder in Launch & Settings."
        ));
    }

    let enabled_map = parser::export_roblox_map(flags);
    let mut written = 0usize;

    for dir in &dirs {
        fs::create_dir_all(dir)?;
        let file_path = dir.join("ClientAppSettings.json");
        let final_map: BTreeMap<String, String> = if settings.merge_on_apply {
            let mut merged = read_existing_map(&file_path);
            for (k, v) in &enabled_map {
                merged.insert(k.clone(), v.clone());
            }
            merged
        } else {
            enabled_map.clone()
        };
        let json = serde_json::to_string_pretty(&final_map)?;
        fs::write(&file_path, json)?;
        written += 1;
    }

    Ok(format!(
        "Applied {} enabled flag(s) to {} location(s) ({label})",
        enabled_map.len(),
        written
    ))
}

pub fn clear_client_settings(
    installs: &[DetectedInstall],
    settings: &AppSettings,
) -> Result<String> {
    let (_, dirs, label) = resolve_target(installs, settings);
    if dirs.is_empty() {
        return Err(anyhow!("No ClientSettings folder found for {label}"));
    }
    let mut cleared = 0usize;
    for dir in &dirs {
        let file_path = dir.join("ClientAppSettings.json");
        if file_path.exists() {
            fs::write(&file_path, "{}")?;
            cleared += 1;
        }
    }
    Ok(format!(
        "Cleared ClientAppSettings.json in {cleared} location(s) ({label})"
    ))
}

pub fn launch_target(installs: &[DetectedInstall], settings: &AppSettings) -> Result<String> {
    let (exe_opt, _, label) = resolve_target(installs, settings);
    if let Some(exe) = exe_opt {
        if exe.exists() {
            spawn_detached(&exe)?;
            return Ok(format!("Launched {label}: {}", exe.display()));
        }
    }
    // Fallback to standard URI launch for Roblox
    open_uri("roblox-player://")?;
    Ok("Launched Roblox via roblox-player:// protocol".to_string())
}

pub fn open_folder(path: &Path) -> Result<()> {
    let _ = fs::create_dir_all(path);
    #[cfg(target_os = "windows")]
    {
        Command::new("explorer.exe").arg(path).spawn()?;
        Ok(())
    }
    #[cfg(target_os = "macos")]
    {
        Command::new("open").arg(path).spawn()?;
        Ok(())
    }
    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    {
        Command::new("xdg-open").arg(path).spawn()?;
        Ok(())
    }
}

#[cfg(target_os = "windows")]
fn pin_production_channel() -> Result<()> {
    use winreg::{enums::HKEY_CURRENT_USER, RegKey};

    let (key, _) = RegKey::predef(HKEY_CURRENT_USER)
        .create_subkey(r"SOFTWARE\ROBLOX Corporation\Environments\RobloxPlayer\Channel")?;
    key.set_value("www.roblox.com", &"")?;
    Ok(())
}

fn spawn_detached(exe: &Path) -> Result<()> {
    let mut cmd = Command::new(exe);
    if let Some(parent) = exe.parent() {
        cmd.current_dir(parent);
    }
    if exe
        .file_name()
        .map_or(false, |n| n.eq_ignore_ascii_case("RobloxPlayerBeta.exe"))
    {
        // A failed channel pin must not block the launch.
        #[cfg(target_os = "windows")]
        let _ = pin_production_channel();
        // Without an argument the player exits immediately.
        cmd.arg("-app");
    }
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0000_0008); // DETACHED_PROCESS
    }
    cmd.spawn()?;
    Ok(())
}

fn open_uri(uri: &str) -> Result<()> {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        Command::new("cmd")
            .args(["/C", "start", "", uri])
            .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
            .spawn()?;
        Ok(())
    }
    #[cfg(target_os = "macos")]
    {
        Command::new("open").arg(uri).spawn()?;
        Ok(())
    }
    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    {
        Command::new("xdg-open").arg(uri).spawn()?;
        Ok(())
    }
}

fn read_existing_map(path: &Path) -> BTreeMap<String, String> {
    let Ok(raw) = fs::read_to_string(path) else {
        return BTreeMap::new();
    };
    let Ok(Value::Object(obj)) = serde_json::from_str::<Value>(&raw) else {
        return BTreeMap::new();
    };
    obj.into_iter()
        .map(|(k, v)| {
            let s = match v {
                Value::String(s) => s,
                Value::Bool(true) => "True".to_string(),
                Value::Bool(false) => "False".to_string(),
                other => other.to_string(),
            };
            (k, s)
        })
        .collect()
}
