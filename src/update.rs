//! Software updates for cwinsole.
//! The app checks the latest GitHub release of the project, downloads the new
//! `cwinsole.exe`, swaps it in after the app closes and starts cwinsole again.

use serde_json::Value;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

/// GitHub repository that holds the cwinsole source and releases.
pub const REPO: &str = "Wasilewsk/cwinsole";
/// File name of the app in the release assets.
pub const ASSET_NAME: &str = "cwinsole.exe";
/// Version of the running app.
pub const CURRENT: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, Debug, PartialEq)]
pub struct ReleaseInfo {
    pub version: String,
    pub url: String,
    pub notes: String,
}

/// Compare two version strings like `0.2.0` and `0.10.1`. A leading `v` and
/// anything after `-` (for example `-beta`) are ignored.
pub fn is_newer(latest: &str, current: &str) -> bool {
    let parse = |s: &str| -> Vec<u64> {
        let core = s.trim().trim_start_matches('v');
        let core = core.split(['-', '+']).next().unwrap_or("");
        core.split('.').filter_map(|p| p.parse::<u64>().ok()).collect()
    };
    let a = parse(latest);
    let b = parse(current);
    for i in 0..a.len().max(b.len()) {
        let x = a.get(i).copied().unwrap_or(0);
        let y = b.get(i).copied().unwrap_or(0);
        if x != y {
            return x > y;
        }
    }
    false
}

fn user_agent() -> String {
    format!("cwinsole/{}", CURRENT)
}

/// Ask GitHub for the latest release. Returns `None` when the app is already
/// on the newest version.
pub fn check() -> Result<Option<ReleaseInfo>, String> {
    let url = format!("https://api.github.com/repos/{}/releases/latest", REPO);
    let resp = ureq::get(&url)
        .set("User-Agent", &user_agent())
        .set("Accept", "application/json")
        .timeout(Duration::from_secs(15))
        .call()
        .map_err(|e| format!("Could not reach GitHub: {}", e))?;
    let v: Value = resp
        .into_json()
        .map_err(|e| format!("GitHub sent a bad reply: {}", e))?;
    let tag = v.get("tag_name").and_then(|x| x.as_str()).unwrap_or("");
    if tag.is_empty() {
        return Err("The latest GitHub release has no version.".to_string());
    }
    let version = tag.trim_start_matches('v').to_string();
    if !is_newer(&version, CURRENT) {
        return Ok(None);
    }
    let notes = v.get("body").and_then(|x| x.as_str()).unwrap_or("").to_string();
    let mut download = String::new();
    if let Some(assets) = v.get("assets").and_then(|x| x.as_array()) {
        for a in assets {
            let name = a.get("name").and_then(|x| x.as_str()).unwrap_or("");
            if name.eq_ignore_ascii_case(ASSET_NAME) {
                download = a
                    .get("browser_download_url")
                    .and_then(|x| x.as_str())
                    .unwrap_or("")
                    .to_string();
                break;
            }
        }
    }
    if download.is_empty() {
        return Err(format!("Release {} has no {} file.", version, ASSET_NAME));
    }
    Ok(Some(ReleaseInfo { version, url: download, notes }))
}

pub fn download_path() -> PathBuf {
    std::env::temp_dir().join("cwinsole-update.exe")
}

/// Download the new app to `dest`.
pub fn download(url: &str, dest: &Path) -> Result<(), String> {
    let resp = ureq::get(url)
        .set("User-Agent", &user_agent())
        .timeout(Duration::from_secs(180))
        .call()
        .map_err(|e| format!("Could not download the update: {}", e))?;
    let mut f = fs::File::create(dest).map_err(|e| format!("Could not save the update: {}", e))?;
    io::copy(&mut resp.into_reader(), &mut f).map_err(|e| format!("Download stopped: {}", e))?;
    let len = fs::metadata(dest).map(|m| m.len()).unwrap_or(0);
    if len < 100_000 {
        let _ = fs::remove_file(dest);
        return Err("The downloaded update file is too small or broken.".to_string());
    }
    Ok(())
}

/// Write a small Windows script that waits for this app to exit, copies the
/// new exe over the old one and starts cwinsole again.
pub fn install_script(downloaded: &Path, target: &Path) -> Result<PathBuf, String> {
    let script = std::env::temp_dir().join("cwinsole_update.cmd");
    let text = format!(
        "@echo off\r\n\
         ping -n 3 127.0.0.1 >nul\r\n\
         copy /Y \"{}\" \"{}\" >nul\r\n\
         start \"\" \"{}\"\r\n\
         (goto) 2>nul & del \"%~f0\"\r\n",
        downloaded.display(),
        target.display(),
        target.display()
    );
    fs::write(&script, text).map_err(|e| format!("Could not write the update script: {}", e))?;
    Ok(script)
}

/// Run the install script. The caller must close the app right after this.
pub fn apply_and_restart(downloaded: &Path) -> Result<(), String> {
    let target = std::env::current_exe().map_err(|e| format!("Could not find cwinsole.exe: {}", e))?;
    let script = install_script(downloaded, &target)?;
    Command::new("cmd")
        .args(["/C", &script.to_string_lossy()])
        .spawn()
        .map_err(|e| format!("Could not start the update script: {}", e))?;
    Ok(())
}
