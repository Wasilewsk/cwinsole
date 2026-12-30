//! Plugin loader.
//! Plugins are turned off by default. Turn them on in Settings (Plugins: On).
//! A plugin is a JSON file in the `plugins` folder that adds games to the eShop.
//!
//! Example `plugins/mypack.json`:
//! ```json
//! {
//!   "name": "My Pack",
//!   "games": [
//!     {
//!       "id": "my-game",
//!       "title": "My Game",
//!       "description": "A short description.",
//!       "exe": "my-game.exe",
//!       "url": "https://github.com/you/my-game/releases/latest/download/my-game.exe",
//!       "banner": "my-game.png"
//!     }
//!   ]
//! }
//! ```
//! `exe` and `banner` are paths relative to the JSON file. `exe` is the local copy that
//! the eShop uses when the `url` cannot be downloaded (for example before you publish a release).

use serde::Deserialize;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Deserialize)]
struct Manifest {
    #[serde(default)]
    name: String,
    #[serde(default)]
    games: Vec<GameDef>,
}

#[derive(Deserialize)]
struct GameDef {
    #[serde(default)]
    id: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    exe: String,
    #[serde(default)]
    url: String,
    #[serde(default)]
    banner: String,
}

#[derive(Clone, Debug)]
pub struct PluginGame {
    pub plugin: String,
    pub id: String,
    pub title: String,
    pub desc: String,
    pub exe: Option<PathBuf>,
    pub url: String,
    pub banner: Option<PathBuf>,
}

fn resolve(base: &Path, p: &str) -> Option<PathBuf> {
    let p = p.trim();
    if p.is_empty() {
        return None;
    }
    let pb = PathBuf::from(p);
    if pb.is_absolute() {
        Some(pb)
    } else {
        Some(base.join(pb))
    }
}

/// Install a plugin from the Plugin Store into the local `plugins` folder.
pub fn install_store_plugin(root: &Path, p: &crate::cloud::StorePlugin) -> Result<String, String> {
    if p.id.is_empty() || p.exe.is_empty() {
        return Err("This plugin entry is not complete.".into());
    }
    let dir = root.join("plugins");
    let sub = dir.join(&p.id);
    std::fs::create_dir_all(&sub).map_err(|e| format!("Could not make the plugins folder: {}", e))?;
    let manifest = serde_json::json!({
        "name": format!("{} (by {})", p.title, p.author),
        "games": [{
            "id": p.id,
            "title": p.title,
            "description": format!("{} Made by {}.", p.description, p.author),
            "exe": format!("{}/{}", p.id, p.exe),
            "url": p.url,
            "banner": ""
        }]
    });
    let path = dir.join(format!("{}.json", p.id));
    std::fs::write(&path, serde_json::to_string_pretty(&manifest).unwrap_or_default())
        .map_err(|e| format!("Could not save the plugin: {}", e))?;
    Ok(format!("{} by {} is now in cwinsole Games.", p.title, p.author))
}

/// True when a plugin from the store is already in the `plugins` folder.
pub fn store_plugin_installed(root: &Path, id: &str) -> bool {
    root.join("plugins").join(format!("{}.json", id)).is_file()
}

/// Read every `plugins/*.json` file. Bad files are skipped.
pub fn load_plugins(root: &Path) -> Vec<PluginGame> {
    let dir = root.join("plugins");
    let Ok(rd) = fs::read_dir(&dir) else { return Vec::new() };
    let mut files: Vec<PathBuf> = rd
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file() && p.extension().and_then(|e| e.to_str()).map(|e| e.eq_ignore_ascii_case("json")).unwrap_or(false))
        .collect();
    files.sort();
    let mut out = Vec::new();
    for f in files {
        let Ok(text) = fs::read_to_string(&f) else { continue };
        let Ok(m) = serde_json::from_str::<Manifest>(&text) else { continue };
        let base = f.parent().unwrap_or(&dir).to_path_buf();
        let mut pname = m.name.trim().to_string();
        if pname.is_empty() {
            pname = f.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "Plugin".into());
        }
        for g in m.games {
            let title = g.title.trim().to_string();
            if title.is_empty() {
                continue;
            }
            let id = if g.id.trim().is_empty() {
                crate::sanitize(&title).to_lowercase().replace(' ', "-")
            } else {
                g.id.trim().to_string()
            };
            out.push(PluginGame {
                plugin: pname.clone(),
                id,
                title,
                desc: g.description.trim().to_string(),
                exe: resolve(&base, &g.exe),
                url: g.url.trim().to_string(),
                banner: resolve(&base, &g.banner),
            });
        }
    }
    out
}
