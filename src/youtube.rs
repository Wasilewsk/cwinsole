//! YouTube client: search videos with yt-dlp, keep favorites and history,
//! download a video to `data/videos` and play it in an ffplay window.

use crate::net::BgMsg;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::Sender;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
pub struct YtVideo {
    pub id: String,
    pub title: String,
    pub channel: String,
    /// Length in seconds. 0 means unknown or live.
    pub duration: i64,
    pub views: i64,
    pub url: String,
    pub description: String,
}

/// Saved YouTube lists (`data/youtube.json`), shared by all modes.
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct YtStore {
    pub history: Vec<YtVideo>,
    pub favorites: Vec<YtVideo>,
}

impl YtStore {
    pub fn path(root: &Path) -> PathBuf {
        root.join("data").join("youtube.json")
    }

    pub fn load(root: &Path) -> YtStore {
        fs::read_to_string(Self::path(root))
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, root: &Path) {
        let p = Self::path(root);
        if let Some(d) = p.parent() {
            let _ = fs::create_dir_all(d);
        }
        if let Ok(s) = serde_json::to_string_pretty(self) {
            let _ = fs::write(p, s);
        }
    }

    /// Put a video at the front of the history list.
    pub fn add_history(&mut self, v: &YtVideo) {
        self.history.retain(|x| x.id != v.id);
        self.history.insert(0, v.clone());
        if self.history.len() > 50 {
            self.history.truncate(50);
        }
    }

    pub fn is_favorite(&self, id: &str) -> bool {
        self.favorites.iter().any(|x| x.id == id)
    }

    /// Add or remove a favorite. Returns true when the video is now a favorite.
    pub fn toggle_favorite(&mut self, v: &YtVideo) -> bool {
        if self.is_favorite(&v.id) {
            self.favorites.retain(|x| x.id != v.id);
            false
        } else {
            self.favorites.insert(0, v.clone());
            true
        }
    }

    pub fn remove_history(&mut self, id: &str) {
        self.history.retain(|x| x.id != id);
    }
}

fn hidden(cmd: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
}

/// Find yt-dlp. A path from Settings wins, then the PATH, then common install folders.
pub fn find_ytdlp(custom: &str) -> Option<PathBuf> {
    let mut cands: Vec<PathBuf> = Vec::new();
    if !custom.trim().is_empty() {
        cands.push(PathBuf::from(custom.trim()));
        cands.push(PathBuf::from(custom.trim()).join("yt-dlp.exe"));
    }
    cands.push(PathBuf::from("yt-dlp"));
    if let Ok(home) = std::env::var("USERPROFILE") {
        cands.push(PathBuf::from(&home).join("scoop").join("shims").join("yt-dlp.exe"));
        cands.push(PathBuf::from(&home).join("scoop").join("apps").join("yt-dlp").join("current").join("yt-dlp.exe"));
    }
    if let Ok(app) = std::env::var("LOCALAPPDATA") {
        cands.push(PathBuf::from(&app).join("Programs").join("yt-dlp").join("yt-dlp.exe"));
        cands.push(PathBuf::from(&app).join("Microsoft").join("WinGet").join("Links").join("yt-dlp.exe"));
    }
    if let Ok(pd) = std::env::var("ProgramData") {
        cands.push(PathBuf::from(&pd).join("chocolatey").join("bin").join("yt-dlp.exe"));
    }
    for c in cands {
        let mut cmd = Command::new(&c);
        cmd.arg("--version").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        hidden(&mut cmd);
        if cmd.status().map(|s| s.success()).unwrap_or(false) {
            return Some(c);
        }
    }
    None
}

/// Find ffplay (part of FFmpeg) to show the video in its own window.
pub fn find_ffplay() -> Option<PathBuf> {
    let mut cands: Vec<PathBuf> = vec![PathBuf::from("ffplay")];
    if let Ok(home) = std::env::var("USERPROFILE") {
        cands.push(PathBuf::from(&home).join("scoop").join("shims").join("ffplay.exe"));
    }
    if let Ok(pd) = std::env::var("ProgramData") {
        cands.push(PathBuf::from(&pd).join("chocolatey").join("bin").join("ffplay.exe"));
    }
    for c in cands {
        let mut cmd = Command::new(&c);
        cmd.arg("-version").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        hidden(&mut cmd);
        if cmd.status().map(|s| s.success()).unwrap_or(false) {
            return Some(c);
        }
    }
    None
}

pub fn format_duration(secs: i64) -> String {
    if secs <= 0 {
        return String::new();
    }
    let h = secs / 3600;
    let m = (secs % 3600) / 60;
    let s = secs % 60;
    if h > 0 {
        format!("{}:{:02}:{:02}", h, m, s)
    } else {
        format!("{}:{:02}", m, s)
    }
}

pub fn format_views(views: i64) -> String {
    if views <= 0 {
        return String::new();
    }
    if views >= 1_000_000 {
        format!("{:.1}M views", views as f64 / 1_000_000.0)
    } else if views >= 1_000 {
        format!("{:.1}K views", views as f64 / 1_000.0)
    } else {
        format!("{} views", views)
    }
}

/// Read the JSON from `yt-dlp --flat-playlist --dump-single-json ytsearchN:query`.
pub fn parse_search_json(text: &str) -> Vec<YtVideo> {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(text) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let entries = v
        .get("entries")
        .and_then(|e| e.as_array())
        .cloned()
        .or_else(|| if v.is_array() { v.as_array().cloned() } else { None })
        .unwrap_or_default();
    for e in entries {
        let id = e.get("id").and_then(|x| x.as_str()).unwrap_or("").to_string();
        if id.is_empty() {
            continue;
        }
        let title = e.get("title").and_then(|x| x.as_str()).unwrap_or("Untitled").to_string();
        let channel = e
            .get("channel")
            .and_then(|x| x.as_str())
            .or_else(|| e.get("uploader").and_then(|x| x.as_str()))
            .unwrap_or("")
            .to_string();
        let duration = e.get("duration").and_then(|x| x.as_i64()).unwrap_or(0);
        let views = e.get("view_count").and_then(|x| x.as_i64()).unwrap_or(0);
        let mut url = e
            .get("webpage_url")
            .and_then(|x| x.as_str())
            .or_else(|| e.get("url").and_then(|x| x.as_str()))
            .unwrap_or("")
            .to_string();
        if !url.starts_with("http") {
            url = format!("https://www.youtube.com/watch?v={}", id);
        }
        let description = e.get("description").and_then(|x| x.as_str()).unwrap_or("").to_string();
        out.push(YtVideo { id, title, channel, duration, views, url, description });
    }
    out
}

/// Search YouTube for up to `limit` videos.
pub fn search(ytdlp: &Path, query: &str, limit: usize) -> Result<Vec<YtVideo>, String> {
    let mut cmd = Command::new(ytdlp);
    cmd.args([
        "--no-warnings",
        "--flat-playlist",
        "--dump-single-json",
        "--playlist-end",
        &limit.to_string(),
        &format!("ytsearch{}:{}", limit, query),
    ])
    .stdin(Stdio::null())
    .stderr(Stdio::piped())
    .stdout(Stdio::piped());
    hidden(&mut cmd);
    let out = cmd.output().map_err(|e| format!("Could not start yt-dlp: {}", e))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        let last = err.lines().filter(|l| !l.trim().is_empty()).last().unwrap_or("yt-dlp failed");
        return Err(format!("YouTube search failed: {}", last.trim()));
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let list = parse_search_json(&text);
    if list.is_empty() {
        return Err("No videos found. Try other words.".to_string());
    }
    Ok(list)
}

pub fn video_path(root: &Path, id: &str) -> PathBuf {
    let safe: String = id.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').collect();
    root.join("data").join("videos").join(format!("{}.mp4", if safe.is_empty() { "video".to_string() } else { safe }))
}

/// Download a video as MP4 and send progress messages. The video is at most 720p.
pub fn download(
    ytdlp: &Path,
    url: &str,
    dest: &Path,
    id: &str,
    title: &str,
    tx: &Sender<BgMsg>,
) -> Result<PathBuf, String> {
    if let Some(d) = dest.parent() {
        fs::create_dir_all(d).map_err(|e| format!("Could not make the video folder: {}", e))?;
    }
    // yt-dlp adds the final file extension to the output name. End the name with ".mp4"
    // so the merged file keeps the exact path that we rename below.
    let part = dest.with_extension("part.mp4");
    let _ = fs::remove_file(&part);
    let mut cmd = Command::new(ytdlp);
    cmd.args([
        "--no-warnings",
        "--no-playlist",
        "--newline",
        "-f",
        "bv*[height<=720][ext=mp4]+ba[ext=m4a]/b[height<=720][ext=mp4]/b[height<=720]/b",
        "--merge-output-format",
        "mp4",
        "-o",
        &part.to_string_lossy(),
        url,
    ])
    .stdin(Stdio::null())
    .stdout(Stdio::null())
    .stderr(Stdio::piped());
    hidden(&mut cmd);
    let mut child = cmd.spawn().map_err(|e| format!("Could not start yt-dlp: {}", e))?;
    let mut last_lines: Vec<String> = Vec::new();
    if let Some(err) = child.stderr.take() {
        let reader = BufReader::new(err);
        for line in reader.lines().map_while(Result::ok) {
            let l = line.trim().to_string();
            if l.is_empty() {
                continue;
            }
            last_lines.push(l.clone());
            if last_lines.len() > 4 {
                last_lines.remove(0);
            }
            if l.starts_with("[download]") {
                if let Some(pct) = l.find('%') {
                    let num: String = l[..pct].chars().rev().take_while(|c| c.is_ascii_digit() || *c == '.').collect::<String>().chars().rev().collect();
                    if let Ok(p) = num.parse::<f32>() {
                        let _ = tx.send(BgMsg::YtProgress { id: id.to_string(), percent: p });
                    }
                }
            }
        }
    }
    let status = child.wait().map_err(|e| format!("yt-dlp failed: {}", e))?;
    let len = fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
    if status.success() && len > 10_000 {
        let _ = fs::remove_file(dest);
        fs::rename(&part, dest).map_err(|e| format!("Could not save the video: {}", e))?;
        Ok(dest.to_path_buf())
    } else {
        let _ = fs::remove_file(&part);
        let reason = last_lines
            .iter()
            .rev()
            .find(|l| l.to_ascii_lowercase().contains("error"))
            .cloned()
            .or_else(|| last_lines.last().cloned())
            .unwrap_or_else(|| format!("yt-dlp failed for {}", title));
        Err(format!("Could not get the video. {}", reason))
    }
}

/// Start the video window with ffplay. Returns the player process when ffplay is used.
pub fn play(path: &Path, ffplay: Option<&Path>) -> Result<Option<Child>, String> {
    if let Some(p) = ffplay {
        let mut cmd = Command::new(p);
        cmd.args(["-autoexit", "-loglevel", "quiet", "-window_title", "cwinsole YouTube", "-x", "960", "-y", "540"])
            .arg(path)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        let child = cmd.spawn().map_err(|e| format!("Could not start ffplay: {}", e))?;
        return Ok(Some(child));
    }
    open::that(path).map_err(|e| format!("Could not open the video: {}", e))?;
    Ok(None)
}
