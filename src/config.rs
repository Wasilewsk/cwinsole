use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

/// Default cwinsole Network server URL (the deployed Cloudflare Worker).
/// Set with the URL printed by `wrangler deploy`.
pub const DEFAULT_CLOUD_URL: &str = "https://cwinsole-api.wasilewsk.workers.dev";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    ThreeDs,
    Wii,
    WiiU,
    Ps1,
}

impl Mode {
    pub const ALL: [Mode; 4] = [Mode::ThreeDs, Mode::Wii, Mode::WiiU, Mode::Ps1];

    pub fn id(self) -> &'static str {
        match self {
            Mode::ThreeDs => "3ds",
            Mode::Wii => "wii",
            Mode::WiiU => "wiiu",
            Mode::Ps1 => "ps1",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Mode::ThreeDs => "Nintendo 3DS",
            Mode::Wii => "Nintendo Wii",
            Mode::WiiU => "Nintendo Wii U",
            Mode::Ps1 => "Sony PlayStation",
        }
    }

    pub fn short(self) -> &'static str {
        match self {
            Mode::ThreeDs => "\u{33}DS",
            Mode::Wii => "Wii",
            Mode::WiiU => "Wii U",
            Mode::Ps1 => "PS1",
        }
    }

    pub fn from_id(s: &str) -> Option<Mode> {
        Mode::ALL.iter().copied().find(|m| m.id() == s)
    }

    pub fn dir(self, root: &Path) -> PathBuf {
        root.join("data").join(self.id())
    }

    pub fn banners_dir(self, root: &Path) -> PathBuf {
        self.dir(root).join("banners")
    }

    pub fn miis_dir(self, root: &Path) -> PathBuf {
        self.dir(root).join("miis")
    }

    pub fn exports_dir(self, root: &Path) -> PathBuf {
        self.dir(root).join("exports")
    }

    pub fn downloads_dir(self, root: &Path) -> PathBuf {
        self.dir(root).join("downloads")
    }
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct GlobalConfig {
    pub last_mode: String,
    pub volume: u8,
    pub weather_api_key: String,
    pub weather_provider: String,
    pub itch_api_key: String,
    pub legendary_path: String,
    pub steam_path: String,
    pub nvda_dll: String,
    /// Path of yt-dlp.exe (empty means find it automatically).
    pub ytdlp_path: String,
    pub plugins_enabled: bool,
    /// Base URL of the cwinsole Cloudflare Worker (for example https://cwinsole-api.name.workers.dev).
    pub cloud_url: String,
}

impl Default for GlobalConfig {
    fn default() -> Self {
        GlobalConfig {
            last_mode: String::new(),
            volume: 6,
            weather_api_key: String::new(),
            weather_provider: "open-meteo".to_string(),
            itch_api_key: String::new(),
            legendary_path: String::new(),
            steam_path: String::new(),
            nvda_dll: String::new(),
            ytdlp_path: String::new(),
            plugins_enabled: false,
            cloud_url: DEFAULT_CLOUD_URL.to_string(),
        }
    }
}

impl GlobalConfig {
    pub fn path(root: &Path) -> PathBuf {
        root.join("data").join("config.json")
    }

    pub fn load(root: &Path) -> GlobalConfig {
        let p = Self::path(root);
        match fs::read_to_string(&p) {
            Ok(s) => {
                let mut c: GlobalConfig = serde_json::from_str(&s).unwrap_or_default();
                if c.cloud_url.trim().is_empty() && !DEFAULT_CLOUD_URL.is_empty() {
                    c.cloud_url = DEFAULT_CLOUD_URL.to_string();
                }
                c
            }
            Err(_) => GlobalConfig::default(),
        }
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
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct ModeSettings {
    pub eshop_setup_done: bool,
    pub use_steam: bool,
    pub use_epic: bool,
    pub use_itch: bool,
    pub use_manual: bool,
    pub city: String,
    pub music: bool,
    pub sound: bool,
    pub accent: u8,
    pub player_name: String,
    // console setup wizard state
    pub setup_done: bool,
    pub language: String,
    pub region: String,
    pub aspect: String,
    pub user_select_on_boot: bool,
    pub internet_ok: bool,
    // cwinsole Network account (Cloudflare Worker)
    pub cloud_email: String,
    pub cloud_token: String,
    pub cloud_friend_code: String,
}

impl Default for ModeSettings {
    fn default() -> Self {
        ModeSettings {
            eshop_setup_done: false,
            use_steam: true,
            use_epic: true,
            use_itch: true,
            use_manual: true,
            city: "New York".to_string(),
            music: true,
            sound: true,
            accent: 0,
            player_name: "Player".to_string(),
            setup_done: false,
            language: "English".to_string(),
            region: "United States".to_string(),
            aspect: "16:9".to_string(),
            user_select_on_boot: true,
            internet_ok: false,
            cloud_email: String::new(),
            cloud_token: String::new(),
            cloud_friend_code: String::new(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct GameEntry {
    pub id: String,
    pub title: String,
    pub source: String,
    pub source_id: String,
    pub launch: String,
    pub banner: String,
    #[serde(default)]
    pub installed: bool,
}

/// Local cwinsole account profile. This replaces Nintendo Network ID / Nintendo Account.
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Profile {
    pub id: String,
    pub name: String,
    /// cwinsole ID handle (unique per mode), like a Nintendo Network ID.
    pub account_id: String,
    pub color: u8,
    pub skin: u8,
    pub hair: u8,
    pub hair_color: u8,
    pub eye: u8,
    pub shirt: u8,
    pub created: String,
    pub play_minutes: u64,
    pub launches: u64,
    /// Optional 4 digit PIN for this profile. Empty means no PIN.
    pub pin: String,
    /// Local achievement ids unlocked by this profile.
    pub achievements: Vec<String>,
}

impl Default for Profile {
    fn default() -> Self {
        Profile {
            id: String::new(),
            name: "Player".to_string(),
            account_id: String::new(),
            color: 0,
            skin: 0,
            hair: 0,
            hair_color: 0,
            eye: 0,
            shirt: 2,
            created: String::new(),
            play_minutes: 0,
            launches: 0,
            pin: String::new(),
            achievements: Vec::new(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct PlayStat {
    pub title: String,
    pub launches: u64,
    pub last_played: String,
    pub profile: String,
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct ModeData {
    pub settings: ModeSettings,
    pub library: Vec<GameEntry>,
    pub miis: Vec<String>,
    pub profiles: Vec<Profile>,
    pub current_profile: String,
    pub stats: Vec<PlayStat>,
    pub notifications: Vec<String>,
}

impl Default for ModeData {
    fn default() -> Self {
        ModeData {
            settings: ModeSettings::default(),
            library: Vec::new(),
            miis: Vec::new(),
            profiles: Vec::new(),
            current_profile: String::new(),
            stats: Vec::new(),
            notifications: Vec::new(),
        }
    }
}

impl ModeData {
    pub fn path(mode: Mode, root: &Path) -> PathBuf {
        mode.dir(root).join("data.json")
    }

    pub fn load(mode: Mode, root: &Path) -> ModeData {
        let p = Self::path(mode, root);
        match fs::read_to_string(&p) {
            Ok(s) => serde_json::from_str(&s).unwrap_or_default(),
            Err(_) => ModeData::default(),
        }
    }

    pub fn save(&self, mode: Mode, root: &Path) {
        let p = Self::path(mode, root);
        if let Some(d) = p.parent() {
            let _ = fs::create_dir_all(d);
        }
        if let Ok(s) = serde_json::to_string_pretty(self) {
            let _ = fs::write(p, s);
        }
    }

    pub fn profile(&self, id: &str) -> Option<&Profile> {
        self.profiles.iter().find(|p| p.id == id)
    }

    pub fn profile_mut(&mut self, id: &str) -> Option<&mut Profile> {
        self.profiles.iter_mut().find(|p| p.id == id)
    }

    pub fn current(&self) -> Option<&Profile> {
        if !self.current_profile.is_empty() {
            if let Some(p) = self.profile(&self.current_profile) {
                return Some(p);
            }
        }
        self.profiles.first()
    }

    pub fn notify(&mut self, text: String) {
        let stamp = chrono::Local::now().format("%m/%d %H:%M").to_string();
        self.notifications.insert(0, format!("[{}] {}", stamp, text));
        if self.notifications.len() > 40 {
            self.notifications.truncate(40);
        }
    }
}

pub fn reset_mode(mode: Mode, root: &Path) {
    let _ = fs::remove_dir_all(mode.dir(root));
}

pub fn reset_all(root: &Path) {
    let _ = fs::remove_dir_all(root.join("data"));
}
