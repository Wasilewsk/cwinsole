mod audio;
mod cloud;
mod config;
mod draw;
mod flowtest;
mod net;
mod nvda;
mod plugins;
mod sfx;
mod ui;
mod update;
mod voice;
mod youtube;

use audio::Audio;
use cloud::CloudEvent;
use config::*;
use draw::{rgb, Canvas, Img, Text, H, W};
use minifb::{Key, KeyRepeat, Window, WindowOptions};
use net::{BgMsg, SearchItem, WeatherInfo};
use nvda::Nvda;
use plugins::load_plugins;
use sfx::{build_playlists, load_sounds, pick_sfx, sfx_ctx_for, SfxKind};
use youtube::{YtStore, YtVideo};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

// The account form (setup wizard and cwinsole Network screen) has three fields
// and two buttons. Up and Down move between all five controls.
const AUTH_FIELDS: usize = 3;
const AUTH_SIGN_IN: usize = 3;
const AUTH_CREATE: usize = 4;
const AUTH_FOCUS_COUNT: usize = 5;

fn auth_focus_label(field: usize) -> &'static str {
    match field {
        0 => "Email",
        1 => "Password",
        2 => "User name",
        AUTH_SIGN_IN => "Sign in button. Press Enter to sign in.",
        _ => "Create account button. Press Enter to create your account.",
    }
}

// ---------------- helpers ----------------

fn find_file(dir: &Path, name: &str) -> Option<PathBuf> {
    let rd = fs::read_dir(dir).ok()?;
    for e in rd.flatten() {
        let p = e.path();
        if p.is_file() {
            if p.file_name()
                .map(|f| f.to_string_lossy().eq_ignore_ascii_case(name))
                .unwrap_or(false)
            {
                return Some(p);
            }
        } else if p.is_dir() {
            if let Some(f) = find_file(&p, name) {
                return Some(f);
            }
        }
    }
    None
}

fn sanitize(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        if c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == ' ' {
            out.push(c);
        } else {
            out.push('_');
        }
    }
    let trimmed = out.trim().to_string();
    if trimmed.is_empty() {
        "item".to_string()
    } else {
        trimmed
    }
}

fn key_char(k: Key, shift: bool) -> Option<char> {
    let c = match k {
        Key::A => 'a',
        Key::B => 'b',
        Key::C => 'c',
        Key::D => 'd',
        Key::E => 'e',
        Key::F => 'f',
        Key::G => 'g',
        Key::H => 'h',
        Key::I => 'i',
        Key::J => 'j',
        Key::K => 'k',
        Key::L => 'l',
        Key::M => 'm',
        Key::N => 'n',
        Key::O => 'o',
        Key::P => 'p',
        Key::Q => 'q',
        Key::R => 'r',
        Key::S => 's',
        Key::T => 't',
        Key::U => 'u',
        Key::V => 'v',
        Key::W => 'w',
        Key::X => 'x',
        Key::Y => 'y',
        Key::Z => 'z',
        Key::Key0 => '0',
        Key::Key1 => '1',
        Key::Key2 => '2',
        Key::Key3 => '3',
        Key::Key4 => '4',
        Key::Key5 => '5',
        Key::Key6 => '6',
        Key::Key7 => '7',
        Key::Key8 => '8',
        Key::Key9 => '9',
        Key::Space => ' ',
        Key::Minus => '-',
        Key::Period => '.',
        Key::Comma => ',',
        Key::Slash => '/',
        Key::Semicolon => ';',
        Key::Apostrophe => '\'',
        Key::Equal => '=',
        _ => return None,
    };
    if shift {
        Some(c.to_ascii_uppercase())
    } else {
        Some(c)
    }
}

fn grid_move(sel: usize, len: usize, cols: usize, k: Key) -> Option<usize> {
    if len == 0 {
        return None;
    }
    match k {
        Key::Left => Some(if sel % cols == 0 { sel } else { sel - 1 }),
        Key::Right => Some(if sel % cols == cols - 1 || sel + 1 >= len {
            sel
        } else {
            sel + 1
        }),
        Key::Up => Some(if sel < cols { sel } else { sel - cols }),
        Key::Down => {
            if sel + cols < len {
                Some(sel + cols)
            } else {
                Some(sel)
            }
        }
        _ => None,
    }
}

fn now_clock() -> String {
    chrono::Local::now().format("%H:%M").to_string()
}

fn now_date() -> String {
    chrono::Local::now().format("%A, %B %-d").to_string()
}

// ---------------- app state ----------------

#[derive(Clone, Copy, PartialEq)]
enum HomeApp {
    EShop,
    Weather,
    MiiMaker,
    Profiles,
    ActivityLog,
    Notifications,
    Chat,
    Friends,
    Settings,
    Downloads,
    YouTube,
    Game(usize),
}

struct HomeItem {
    title: String,
    desc: String,
    app: HomeApp,
    color: u32,
}

#[derive(Clone, Copy, PartialEq)]
enum ShopAct {
    SearchSteam,
    SearchEpic,
    SearchItch,
    Popular,
    Manual,
    FreeGames,
    PluginStore,
    Wizard,
    Downloads,
    Back,
}

#[derive(Clone, Copy, PartialEq)]
enum SettingAct {
    ToggleMusic,
    ToggleSound,
    Volume,
    Accent,
    PlayerName,
    City,
    WeatherProvider,
    WeatherKey,
    ItchKey,
    ToggleSteam,
    ToggleEpic,
    ToggleItch,
    ToggleManual,
    TogglePlugins,
    Language,
    Region,
    Aspect,
    DateTimeInfo,
    InternetSettings,
    TestNet,
    CloudSignIn,
    CloudUrl,
    OpenFriends,
    CheckUpdate,
    PickBanner,
    RedoEShop,
    RedoSetup,
    OpenProfiles,
    ToggleUserSelect,
    ResetMode,
    ResetAll,
    ChangeMode,
    Exit,
    SteamPath,
    LegendaryPath,
    NvdaDll,
    YtdlpPath,
    Back,
}

#[derive(Clone, PartialEq)]
enum InputAct {
    City,
    PlayerName,
    WeatherKey,
    ItchKey,
    NvdaDll,
    LegendaryPath,
    SteamPath,
    BannerFor(usize),
    CloudUrl,
    FriendCode,
    AccountUsername,
    AccountPassword,
    YtdlpPath,
}

#[derive(Clone, PartialEq)]
enum ConfirmAct {
    ResetMode(Mode),
    ResetAll,
    DeleteProfile(String),
    ClearStats,
    ClearNotifications,
    EnablePlugins,
    CloudSignOut,
    CloudDeleteAccount,
    InstallUpdate(update::ReleaseInfo),
}

#[derive(Clone, Copy, PartialEq)]
enum AccountAct {
    Details,
    SignIn,
    Username,
    Password,
    SignOut,
    Delete,
    Back,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum SetupStep {
    Welcome,
    Safety,
    Wrist,
    Language,
    Region,
    Aspect,
    DateTime,
    Internet,
    ProfileName,
    AccountId,
    AccountType,
    AccountForm,
    Pin,
    PinConfirm,
    Complete,
}

pub(crate) const LANGS: [&str; 8] = ["English", "Español", "Français", "Deutsch", "Italiano", "Português", "Nederlands", "日本語"];
pub(crate) const REGIONS: [&str; 6] = ["United States", "Canada", "United Kingdom", "Europe", "Australia", "Japan"];
pub(crate) const ASPECTS: [&str; 2] = ["16:9 (widescreen)", "4:3 (standard)"];

pub(crate) fn setup_steps(mode: Mode) -> Vec<SetupStep> {
    match mode {
        // Nintendo 3DS initial setup: language, region, date/time, internet, profile
        Mode::ThreeDs => vec![
            SetupStep::Welcome,
            SetupStep::Language,
            SetupStep::Region,
            SetupStep::DateTime,
            SetupStep::Internet,
            SetupStep::ProfileName,
            SetupStep::AccountId,
            SetupStep::AccountType,
            SetupStep::AccountForm,
            SetupStep::Pin,
            SetupStep::PinConfirm,
            SetupStep::Complete,
        ],
        // Wii system setup: health & safety, wrist strap, language, TV aspect, date/time, internet, profile
        Mode::Wii => vec![
            SetupStep::Welcome,
            SetupStep::Safety,
            SetupStep::Wrist,
            SetupStep::Language,
            SetupStep::Aspect,
            SetupStep::DateTime,
            SetupStep::Internet,
            SetupStep::ProfileName,
            SetupStep::AccountId,
            SetupStep::AccountType,
            SetupStep::AccountForm,
            SetupStep::Pin,
            SetupStep::PinConfirm,
            SetupStep::Complete,
        ],
        // Wii U initial setup: language, country, date/time, TV aspect, internet, user/profile
        Mode::WiiU => vec![
            SetupStep::Welcome,
            SetupStep::Language,
            SetupStep::Region,
            SetupStep::DateTime,
            SetupStep::Aspect,
            SetupStep::Internet,
            SetupStep::ProfileName,
            SetupStep::AccountId,
            SetupStep::AccountType,
            SetupStep::AccountForm,
            SetupStep::Pin,
            SetupStep::PinConfirm,
            SetupStep::Complete,
        ],
        // PlayStation setup: language, country, date/time, internet, profile and cwinsole account.
        Mode::Ps1 => vec![
            SetupStep::Welcome,
            SetupStep::Language,
            SetupStep::Region,
            SetupStep::DateTime,
            SetupStep::Internet,
            SetupStep::ProfileName,
            SetupStep::AccountId,
            SetupStep::AccountType,
            SetupStep::AccountForm,
            SetupStep::Pin,
            SetupStep::PinConfirm,
            SetupStep::Complete,
        ],
    }
}

#[derive(Clone)]
struct EditProfile {
    id: String,
    name: String,
    account_id: String,
    color: u8,
    skin: u8,
    hair: u8,
    hair_color: u8,
    eye: u8,
    shirt: u8,
}

impl EditProfile {
    fn from_profile(p: &Profile) -> EditProfile {
        EditProfile {
            id: p.id.clone(),
            name: p.name.clone(),
            account_id: p.account_id.clone(),
            color: p.color,
            skin: p.skin,
            hair: p.hair,
            hair_color: p.hair_color,
            eye: p.eye,
            shirt: p.shirt,
        }
    }
    fn to_profile(&self, created: String) -> Profile {
        Profile {
            id: self.id.clone(),
            name: self.name.trim().to_string(),
            account_id: self.account_id.trim().to_string(),
            color: self.color,
            skin: self.skin,
            hair: self.hair,
            hair_color: self.hair_color,
            eye: self.eye,
            shirt: self.shirt,
            created,
            play_minutes: 0,
            launches: 0,
            pin: String::new(),
            achievements: Vec::new(),
        }
    }
}

enum Screen {
    Choose { sel: usize },
    Reset { sel: usize },
    Setup { step: usize, lang: usize, region: usize, aspect: usize, name: String, account_id: String, acct: u8, email: String, pass: String, user: String, amode: u8, afield: usize, abusy: bool, pin: String, pin2: String, net: u8, err: String },
    Profiles { sel: usize },
    ProfileEdit { edit: EditProfile, field: usize, is_new: bool, err: String },
    ProfileDelete { sel: usize },
    ActivityLog { sel: usize },
    Notifications { sel: usize },
    Home { sel: usize },
    ShopWizard { step: usize, use_steam: bool, use_epic: bool, use_itch: bool, use_manual: bool },
    Shop { sel: usize },
    Popular { sel: usize },
    FreeShop { sel: usize },
    PluginStore { sel: usize, loading: bool, err: String },
    Online { sel: usize, game: u8, room: Option<cloud::RoomState>, invites: Vec<cloud::InviteInfo>, msg: String, busy: bool },
    VoiceCall { friend: String, status: String },
    Search { source: String, query: String, items: Vec<SearchItem>, sel: usize, focus: usize, loading: bool, error: String },
    ManualForm { title: String, path: String, banner: String, focus: usize, error: String },
    Weather { info: Option<WeatherInfo>, error: String, loading: bool },
    Mii { name: String, field: usize, skin: u8, hair: u8, hair_color: u8, eye: u8, shirt: u8, msg: String },
    Settings { cat: usize, sel: usize },
    Chat { input: String, loading: bool, err: String },
    Friends { sel: usize, loading: bool, err: String },
    CloudAuth { mode: u8, email: String, password: String, username: String, field: usize, busy: bool, err: String },
    AccountSettings { sel: usize },
    ChannelLaunch { sel: usize, button: usize },
    InternetSettings { sel: usize, adapters: Vec<net::NetAdapter>, msg: String },
    BannerPick { sel: usize },
    Downloads { sel: usize },
    YtHome { sel: usize },
    YtSearch { query: String, items: Vec<YtVideo>, sel: usize, focus: usize, loading: bool, error: String },
    YtList { kind: u8, sel: usize, msg: String },
    Input { title: String, value: String, action: InputAct },
    Confirm { msg: String, action: ConfirmAct, yes: bool },
    Message { title: String, body: String },
}

#[derive(Clone)]
struct DownloadItem {
    id: String,
    title: String,
    source: String,
    appid: String,
    percent: f32,
    status: String,
    done: bool,
    ok: bool,
}

const GAMES_BASE_URL: &str = "https://github.com/Wasilewsk/cwinsole/releases/latest/download";

/// Free games made for cwinsole. The eShop downloads the exe (from GitHub when published)
/// and, if that fails, uses the local copy in the `games` folder.
const FREE_GAMES: [(&str, &str, &str, &str, &str); 2] = [
    (
        "kart",
        "Turbo Kart: Mushroom Rally",
        "A kart race for 1 player: steer with Left and Right, collect item boxes, use mushrooms, bananas and green shells to beat three rivals in a 3 lap race. Speech and sounds tell you everything.",
        "cwinsole-kart.exe",
        "kart.png",
    ),
    (
        "quest",
        "Mushroom Quest",
        "A side-scrolling platform game: run and jump, collect 12 golden mushrooms and stomp on Grumps. Three hearts, pits and platforms. Speech and sounds guide you.",
        "cwinsole-mushroom.exe",
        "quest.png",
    ),
];

#[derive(Clone)]
struct FreeGame {
    id: String,
    title: String,
    desc: String,
    source: String,
    url: String,
    local: Option<PathBuf>,
    banner: String,
    file: String,
}

/// Build the cwinsole Games list for a project folder.
fn free_games_list(root: &Path, plugins_enabled: bool) -> Vec<FreeGame> {
    let games_dir = root.join("games");
    let ban_dir = root.join("assets").join("games").join("banners");
    let mut out = Vec::new();
    for (id, title, desc, exe, banner) in FREE_GAMES.iter() {
        out.push(FreeGame {
            id: id.to_string(),
            title: title.to_string(),
            desc: desc.to_string(),
            source: "cwinsole".into(),
            url: format!("{}/{}", GAMES_BASE_URL, exe),
            local: Some(games_dir.join(exe)),
            banner: ban_dir.join(banner).to_string_lossy().to_string(),
            file: exe.to_string(),
        });
    }
    if plugins_enabled {
        for pg in load_plugins(root) {
            let pid = sanitize(&format!("{}-{}", pg.plugin, pg.id)).to_lowercase().replace(' ', "-");
            let file = pg
                .exe
                .as_ref()
                .and_then(|p| p.file_name().map(|f| f.to_string_lossy().to_string()))
                .or_else(|| Path::new(&pg.url).file_name().map(|f| f.to_string_lossy().to_string()))
                .unwrap_or_else(|| format!("{}.exe", sanitize(&pg.title)));
            let desc = if pg.desc.is_empty() {
                format!("Plugin game from {}.", pg.plugin)
            } else {
                format!("{}. Plugin game from {}.", pg.desc, pg.plugin)
            };
            out.push(FreeGame {
                id: format!("plugin-{}", pid),
                title: pg.title.clone(),
                desc,
                source: "plugin".into(),
                url: pg.url.clone(),
                local: pg.exe.clone(),
                banner: pg.banner.as_ref().filter(|p| p.is_file()).map(|p| p.to_string_lossy().to_string()).unwrap_or_default(),
                file,
            });
        }
    }
    out
}

/// List for the eShop screen: title, description and install state.
pub(crate) fn free_games_for_draw(ctx: &ui::DrawCtx) -> Vec<(String, String, String)> {
    let list = free_games_list(ctx.root, ctx.cfg.plugins_enabled);
    let lib = ctx.data.map(|d| &d.library);
    list.into_iter()
        .map(|g| {
            let gid = format!("free-{}", g.id);
            let installed = lib.map(|l| l.iter().any(|x| x.id == gid && x.installed)).unwrap_or(false);
            let status = if installed { "Installed".to_string() } else { "Free".to_string() };
            (g.title, g.desc, status)
        })
        .collect()
}

const POPULAR: [(&str, &str); 8] = [
    ("Counter-Strike 2", "730"),
    ("Dota 2", "570"),
    ("Team Fortress 2", "440"),
    ("Apex Legends", "1172470"),
    ("Warframe", "230410"),
    ("Destiny 2", "1085660"),
    ("Marvel Rivals", "2767030"),
    ("Once Human", "2139460"),
];

struct App {
    root: PathBuf,
    canvas: Canvas,
    text: Text,
    nvda: Nvda,
    audio: Audio,
    cfg: GlobalConfig,
    mode: Option<Mode>,
    data: Option<ModeData>,
    sounds: Option<sfx::SoundBank>,
    home_tracks: Vec<PathBuf>,
    eshop_tracks: Vec<PathBuf>,
    setup_tracks: Vec<PathBuf>,
    settings_tracks: Vec<PathBuf>,
    account_tracks: Vec<PathBuf>,
    music_phase: u8,
    channel_track: Vec<PathBuf>,
    skip_channel_launch: bool,
    chat_msgs: Vec<cloud::ChatMsg>,
    chat_since: u64,
    friends: Vec<cloud::FriendInfo>,
    cloud_busy: bool,
    music_ctx: u8,
    sfx_ctx: u8,
    screen: Screen,
    banners: HashMap<String, Img>,
    tx: Sender<BgMsg>,
    rx: Receiver<BgMsg>,
    downloads: Vec<DownloadItem>,
    tick: u64,
    toast: String,
    toast_until: u64,
    muted: bool,
    quit: bool,
    yt_store: YtStore,
    yt_child: Option<std::process::Child>,
    yt_title: String,
    plugin_store: Vec<cloud::StorePlugin>,
    incoming_call: Option<(String, String)>,
    voice_active: Option<voice::VoiceHandle>,
}

impl App {
    fn new(root: PathBuf) -> App {
        let cfg = GlobalConfig::load(&root);
        let nvda = Nvda::load(&cfg.nvda_dll);
        let audio = Audio::new();
        let (tx, rx) = mpsc::channel();
        let yt_store = YtStore::load(&root);
        App {
            root,
            canvas: Canvas::new(W, H),
            text: Text::load(),
            nvda,
            audio,
            cfg,
            mode: None,
            data: None,
            sounds: None,
            home_tracks: Vec::new(),
            eshop_tracks: Vec::new(),
            setup_tracks: Vec::new(),
            settings_tracks: Vec::new(),
            account_tracks: Vec::new(),
            music_phase: 0,
            channel_track: Vec::new(),
            skip_channel_launch: false,
            chat_msgs: Vec::new(),
            chat_since: 0,
            friends: Vec::new(),
            cloud_busy: false,
            music_ctx: 0,
            sfx_ctx: 0,
            screen: Screen::Choose { sel: 0 },
            banners: HashMap::new(),
            tx,
            rx,
            downloads: Vec::new(),
            tick: 0,
            toast: String::new(),
            toast_until: 0,
            muted: false,
            quit: false,
            yt_store,
            yt_child: None,
            yt_title: String::new(),
            plugin_store: Vec::new(),
            incoming_call: None,
            voice_active: None,
        }
    }

    fn say(&self, s: &str) {
        self.nvda.speak(s);
    }

    /// Name of the shop for the current console.
    fn shop_word(&self) -> &'static str {
        match self.mode {
            Some(Mode::Wii) => "Wii Shop Channel",
            Some(Mode::Ps1) => "PlayStation Store",
            _ => "eShop",
        }
    }

    fn toast_msg(&mut self, s: &str) {
        self.toast = s.to_string();
        self.toast_until = self.tick + 180;
    }

    fn sfx(&mut self, kind: SfxKind) {
        let ctx = self.sfx_ctx;
        let p = match &self.sounds {
            Some(sb) => pick_sfx(sb, ctx, kind),
            None => None,
        };
        if let Some(path) = p {
            self.audio.play_sfx(&path);
        }
    }

    /// Play the correct sound for opening a home menu app.
    /// On the 3DS the real HOME Menu plays a short banner sound for apps like eShop and Mii Maker.
    fn sfx_home_open(&mut self, app: HomeApp) {
        let mode = self.mode.unwrap_or(Mode::ThreeDs);
        let kind = match (mode, app) {
            (Mode::ThreeDs, HomeApp::EShop) => SfxKind::OpenApp("Nintendo eShop"),
            (Mode::ThreeDs, HomeApp::MiiMaker) => SfxKind::OpenApp("Mii Maker"),
            (Mode::ThreeDs, HomeApp::Settings) => SfxKind::OpenApp("System Settings"),
            (Mode::ThreeDs, HomeApp::ActivityLog) => SfxKind::OpenApp("Activity Log"),
            (Mode::ThreeDs, HomeApp::Notifications) => SfxKind::OpenApp("Activity Log"),
            _ => SfxKind::Open,
        };
        self.sfx(kind);
    }

    /// Change music track with Page Up / Page Down.
    fn skip_track(&mut self, delta: i32) {
        if self.mode.is_none() || self.audio.playlist.is_empty() {
            return;
        }
        let name = self.audio.next_track(delta);
        let msg = format!("Music track. {}", name);
        self.toast_msg(&msg);
        self.say(&msg);
    }

    fn save_mode(&self) {
        if let (Some(m), Some(d)) = (self.mode, &self.data) {
            d.save(m, &self.root);
        }
    }

    fn apply_audio_settings(&mut self) {
        if let Some(d) = &self.data {
            self.audio.music = d.settings.music;
            self.audio.enabled = d.settings.sound;
        }
        self.audio.volume = self.cfg.volume as f32 / 10.0;
        if self.muted {
            self.audio.music = false;
            self.audio.enabled = false;
        }
        self.audio.tick();
    }

    fn start_mode(&mut self, mode: Mode) {
        self.mode = Some(mode);
        self.data = Some(ModeData::load(mode, &self.root));
        self.sounds = Some(load_sounds(&self.root, mode));
        self.cfg.last_mode = mode.id().to_string();
        self.cfg.save(&self.root);
        self.apply_audio_settings();
        self.load_banners();
        let start = self.sounds.as_ref().and_then(|s| s.start.clone());
        if let Some(p) = start {
            self.audio.play_sfx(&p);
        }
        // Music playlists: every track of the mode's music folders, the eShop soundtrack,
        // and the console's setup/boot music for the first-time setup.
        let (home_tracks, eshop_tracks, setup_tracks, settings_tracks) = build_playlists(&self.root, mode);
        self.home_tracks = home_tracks;
        self.eshop_tracks = eshop_tracks;
        self.setup_tracks = setup_tracks;
        self.settings_tracks = settings_tracks;
        self.account_tracks = sfx::account_tracks(&self.home_tracks, mode);
        // The update loop picks the right playlist for the screen (setup, home or eShop).
        self.music_ctx = 0;
        self.music_phase = 255;
        self.audio.set_playlist(Vec::new(), 0);
        let setup_done = self.data.as_ref().map(|d| d.settings.setup_done).unwrap_or(false);
        if !setup_done {
            self.open_setup();
            return;
        }
        let select_user = self
            .data
            .as_ref()
            .map(|d| d.settings.user_select_on_boot && d.profiles.len() > 1)
            .unwrap_or(false);
        if select_user {
            let cur = self
                .data
                .as_ref()
                .map(|d| d.profiles.iter().position(|p| p.id == d.current_profile).unwrap_or(0))
                .unwrap_or(0);
            self.say("Who is using this console? Up and Down to choose a profile, Enter to start.");
            self.screen = Screen::Profiles { sel: cur };
        } else {
            self.screen = Screen::Home { sel: 0 };
            self.announce_home(0);
        }
    }

    fn open_setup(&mut self) {
        let Some(mode) = self.mode else { return };
        self.screen = Screen::Setup {
            step: 0,
            lang: 0,
            region: 0,
            aspect: 0,
            name: String::new(),
            account_id: String::new(),
            acct: 0,
            email: String::new(),
            pass: String::new(),
            user: String::new(),
            amode: 1,
            afield: 0,
            abusy: false,
            pin: String::new(),
            pin2: String::new(),
            net: 0,
            err: String::new(),
        };
        let s = self.setup_say(mode, 0, 0, 0, 0, "", "", 0, "", "", "", "", 0);
        self.say(&s);
    }

    fn setup_say(&self, mode: Mode, step: usize, lang: usize, region: usize, aspect: usize, name: &str, account_id: &str, acct: u8, email: &str, pass: &str, pin: &str, pin2: &str, net: u8) -> String {
        let steps = setup_steps(mode);
        let cur = steps[step.min(steps.len() - 1)];
        match cur {
            SetupStep::Welcome => match mode {
                Mode::ThreeDs => "Welcome to your Nintendo 3DS. This setup helps you choose language, region, date and time, Internet, and your profile. Press Enter to begin.".to_string(),
                Mode::Wii => "Welcome to your Nintendo Wii. This setup helps you with Health and Safety, language, TV settings, Internet and your profile. Press Enter to begin.".to_string(),
                Mode::WiiU => "Welcome to your Wii U. Let us set up your language, country, date and time, TV, Internet and your user. Press Enter to begin.".to_string(),
                Mode::Ps1 => "Welcome to your Sony PlayStation. This setup helps you choose language, region, date and time, Internet, and your profile. Press Enter to begin.".to_string(),
            },
            SetupStep::Safety => "Health and Safety. Take a short break every hour. Stop playing if you feel unwell. Keep the volume low. Press Enter to continue.".to_string(),
            SetupStep::Wrist => "Wrist strap. Put the strap on your wrist before you play. Hold the controller firmly. Press Enter to continue.".to_string(),
            SetupStep::Language => format!("Language: {}. Left and Right change it. Press Enter to continue.", LANGS[lang % LANGS.len()]),
            SetupStep::Region => format!(
                "{}: {}. Left and Right change it. Press Enter to continue.",
                if mode == Mode::WiiU { "Country" } else { "Country or region" },
                REGIONS[region % REGIONS.len()]
            ),
            SetupStep::Aspect => format!(
                "TV aspect ratio: {}. Left and Right change it. Press Enter to continue.",
                ASPECTS[aspect % ASPECTS.len()]
            ),
            SetupStep::DateTime => format!(
                "Date and time: {}, {}. cwinsole uses your Windows date and time. Press Enter to continue.",
                now_date(),
                now_clock()
            ),
            SetupStep::Internet => match net {
                1 => "Testing your Internet connection...".to_string(),
                2 => "Connection test successful. Press Enter to continue.".to_string(),
                3 => "Connection test failed. Press Enter to continue without Internet, or press R to try again.".to_string(),
                _ => "Internet connection test. Press Enter to start the test.".to_string(),
            },
            SetupStep::ProfileName => {
                if name.is_empty() {
                    "Create your profile. Type your name, then press Enter.".to_string()
                } else {
                    format!("Profile name: {}. Type to edit, then press Enter. Backspace deletes.", name)
                }
            }
            SetupStep::AccountId => {
                if account_id.is_empty() {
                    "Create your cwinsole ID. This is your local account name, like a Nintendo Network ID. Use letters and numbers, then press Enter.".to_string()
                } else {
                    format!("cwinsole ID: {}. Type to edit, then press Enter.", account_id)
                }
            }
            SetupStep::AccountType => {
                if acct == 0 {
                    "cwinsole Account: Local profile only. Left and Right change it. Press Enter to continue. Local profiles stay on this PC and need no account.".to_string()
                } else {
                    "cwinsole Account: Sign in with email. Left and Right change it. Press Enter to continue. You can sign in to cwinsole Network for friends, chat and achievements on your profile.".to_string()
                }
            }
            SetupStep::AccountForm => {
                if acct == 0 {
                    "Local profile. Press Enter to continue.".to_string()
                } else {
                    "cwinsole Account. Type your email, password and user name. Up and Down move between the fields and the two buttons, Sign in and Create account. Enter on a field moves to the next one. Enter on a button sends it.".to_string()
                }
            }
            SetupStep::Pin => {
                if pin.is_empty() {
                    "Set a PIN for your profile. Type 4 digits, then press Enter. Or press Enter to skip the PIN.".to_string()
                } else {
                    format!("PIN: {} digits typed. Backspace deletes. Press Enter to continue.", pin.len())
                }
            }
            SetupStep::PinConfirm => {
                if pin.is_empty() {
                    "No PIN set. Press Enter to skip, or Backspace to set a PIN.".to_string()
                } else {
                    format!("Type the same 4 digit PIN again to confirm it. {} digits typed.", pin2.len())
                }
            }
            SetupStep::Complete => format!(
                "Setup complete. Press Enter to open the {}.",
                match mode {
                    Mode::ThreeDs => "HOME Menu",
                    Mode::Wii => "Wii Menu",
                    Mode::WiiU => "Wii U Menu",
                    Mode::Ps1 => "PlayStation Menu",
                }
            ),
        }
    }

    fn start_net_test(&mut self) {
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let ok = net::test_connection();
            let _ = tx.send(BgMsg::NetTest(ok));
        });
    }

    fn stop_to_chooser(&mut self, sel: usize) {
        self.audio.stop_bgm();
        self.audio.set_playlist(Vec::new(), 0);
        self.music_ctx = 0;
        self.mode = None;
        self.data = None;
        self.sounds = None;
        self.banners.clear();
        self.screen = Screen::Choose { sel };
    }

    fn load_banners(&mut self) {
        self.banners.clear();
        let Some(m) = self.mode else { return };
        let Some(d) = &self.data else { return };
        for g in &d.library {
            let p = PathBuf::from(&g.banner);
            if p.is_file() {
                if let Some(img) = draw::load_image(&p, 520, 300) {
                    self.banners.insert(g.id.clone(), img);
                }
            }
        }
        let _ = m;
    }

    fn steamapps_dirs(&self) -> Vec<PathBuf> {
        let mut dirs: Vec<PathBuf> = Vec::new();
        let mut roots: Vec<PathBuf> = Vec::new();
        if !self.cfg.steam_path.trim().is_empty() {
            let p = PathBuf::from(self.cfg.steam_path.trim());
            if p.ends_with("steamapps") {
                roots.push(p.parent().map(|x| x.to_path_buf()).unwrap_or(p.clone()));
            } else {
                roots.push(p);
            }
        }
        roots.push(PathBuf::from(r"C:\Program Files (x86)\Steam"));
        roots.push(PathBuf::from(r"C:\Program Files\Steam"));
        for r in roots {
            let sa = r.join("steamapps");
            if sa.is_dir() {
                if !dirs.contains(&sa) {
                    dirs.push(sa.clone());
                }
                if let Ok(vdf) = fs::read_to_string(sa.join("libraryfolders.vdf")) {
                    for line in vdf.lines() {
                        let l = line.trim();
                        if l.starts_with("\"path\"") {
                            if let Some(rest) = l.split('"').nth(3) {
                                let p = PathBuf::from(rest).join("steamapps");
                                if p.is_dir() && !dirs.contains(&p) {
                                    dirs.push(p);
                                }
                            }
                        }
                    }
                }
            }
        }
        dirs
    }

    fn steam_found(&self) -> bool {
        !self.steamapps_dirs().is_empty()
    }

    fn find_acf(&self, appid: &str) -> Option<PathBuf> {
        for d in self.steamapps_dirs() {
            let p = d.join(format!("appmanifest_{}.acf", appid));
            if p.is_file() {
                return Some(p);
            }
        }
        None
    }

    fn legendary_exe(&self) -> Option<PathBuf> {
        if !self.cfg.legendary_path.trim().is_empty() {
            let p = PathBuf::from(self.cfg.legendary_path.trim());
            if p.is_file() {
                return Some(p);
            }
        }
        let candidates = [
            r"C:\Users\natan\AppData\Local\Packages\PythonSoftwareFoundation.Python.3.12_qbz5n2kfra8p0\LocalCache\local-packages\Python312\Scripts\legendary.exe",
            r"C:\Users\natan\AppData\Local\Programs\Python\Python312\Scripts\legendary.exe",
            r"C:\Users\natan\AppData\Local\Programs\Python\Python311\Scripts\legendary.exe",
        ];
        for c in candidates {
            let p = PathBuf::from(c);
            if p.is_file() {
                return Some(p);
            }
        }
        if let Ok(paths) = std::env::var("PATH") {
            for dir in std::env::split_paths(&paths) {
                let p = dir.join("legendary.exe");
                if p.is_file() {
                    return Some(p);
                }
                let p2 = dir.join("legendary.cmd");
                if p2.is_file() {
                    return Some(p2);
                }
            }
        }
        if let Ok(home) = std::env::var("USERPROFILE") {
            let base = PathBuf::from(home).join(r"AppData\Local\Packages");
            if let Ok(rd) = fs::read_dir(base) {
                for e in rd.flatten() {
                    let p = e
                        .path()
                        .join(r"LocalCache\local-packages\Python312\Scripts\legendary.exe");
                    if p.is_file() {
                        return Some(p);
                    }
                }
            }
        }
        None
    }

    fn app_info(&self) -> [(&'static str, &'static str, u32); 11] {
        let m = self.mode.unwrap_or(Mode::ThreeDs);
        match m {
            Mode::ThreeDs => [
                ("eShop", "Search Steam, Epic Games and itch.io. Add games and watch downloads.", rgb(240, 145, 0)),
                ("Weather", "Show the weather for your city.", rgb(0, 145, 210)),
                ("Mii Maker", "Make a Mii and save it as a picture.", rgb(0, 166, 81)),
                ("User Profiles", "Switch, create, edit or delete local profiles.", rgb(225, 130, 50)),
                ("Activity Log", "See launch counts and last played times.", rgb(95, 140, 220)),
                ("Notifications", "Read your messages and alerts.", rgb(90, 170, 90)),
                ("Everyone Chat", "Global chat with cwinsole players. Sign in to cwinsole Network to send messages.", rgb(60, 160, 180)),
                ("Friends", "Friends list and friend codes. Sign in to cwinsole Network to add friends.", rgb(215, 105, 150)),
                ("Downloads", "See download progress for Steam, Epic and itch.io games.", rgb(70, 120, 220)),
                ("System Settings", "Change sound, theme, banners, API keys, setup, and reset data.", rgb(130, 130, 145)),
                ("YouTube", "Search YouTube and watch videos. Keep favorites and history.", rgb(255, 0, 0)),
            ],
            Mode::Wii => [
                ("Wii Shop Channel", "Search Steam, Epic Games and itch.io. Add games and watch downloads.", rgb(240, 145, 0)),
                ("Forecast Channel", "Show the weather for your city.", rgb(0, 145, 210)),
                ("Mii Channel", "Make a Mii and save it as a picture.", rgb(0, 166, 100)),
                ("Users", "Switch, create, edit or delete local users.", rgb(230, 140, 60)),
                ("Today", "Activity Log. See launch counts and last played times.", rgb(110, 150, 220)),
                ("Messages", "Message Board. Read your messages and alerts.", rgb(80, 170, 160)),
                ("Wii Chat", "Global chat with cwinsole players. Sign in to cwinsole Network to send messages.", rgb(60, 160, 180)),
                ("Friends", "Friends list and friend codes. Sign in to cwinsole Network to add friends.", rgb(215, 105, 150)),
                ("Downloads", "See download progress for Steam, Epic and itch.io games.", rgb(70, 120, 220)),
                ("Wii Options", "Change sound, theme, banners, API keys, setup, and reset data.", rgb(115, 130, 150)),
                ("YouTube", "Search YouTube and watch videos. Keep favorites and history.", rgb(255, 0, 0)),
            ],
            Mode::WiiU => [
                ("eShop", "Search Steam, Epic Games and itch.io. Add games and watch downloads.", rgb(240, 145, 0)),
                ("Weather", "Show the weather for your city.", rgb(0, 145, 210)),
                ("Mii Maker", "Make a Mii and save it as a picture.", rgb(0, 166, 81)),
                ("User Profiles", "Switch, create, edit or delete local profiles.", rgb(225, 130, 50)),
                ("Activity Log", "See launch counts and last played times.", rgb(95, 140, 220)),
                ("Notifications", "Read your messages and alerts.", rgb(90, 170, 90)),
                ("Everyone Chat", "Global chat with cwinsole players. Sign in to cwinsole Network to send messages.", rgb(60, 160, 180)),
                ("Friends", "Friends list and friend codes. Sign in to cwinsole Network to add friends.", rgb(215, 105, 150)),
                ("Downloads", "See download progress for Steam, Epic and itch.io games.", rgb(70, 120, 220)),
                ("System Settings", "Change sound, theme, banners, API keys, setup, and reset data.", rgb(130, 130, 145)),
                ("YouTube", "Search YouTube and watch videos. Keep favorites and history.", rgb(255, 0, 0)),
            ],
            Mode::Ps1 => [
                ("PlayStation Store", "Search Steam, Epic Games and itch.io. Add games and watch downloads.", rgb(240, 145, 0)),
                ("Weather", "Show the weather for your city.", rgb(0, 145, 210)),
                ("Character Maker", "Make a character and save it as a picture.", rgb(0, 166, 81)),
                ("Profiles", "Switch, create, edit or delete local profiles.", rgb(225, 130, 50)),
                ("Activity Log", "See launch counts and last played times.", rgb(95, 140, 220)),
                ("Notifications", "Read your messages and alerts.", rgb(90, 170, 90)),
                ("Everyone Chat", "Global chat with cwinsole players. Sign in to cwinsole Network to send messages.", rgb(60, 160, 180)),
                ("Friends", "Friends list and friend codes. Sign in to cwinsole Network to add friends.", rgb(215, 105, 150)),
                ("Downloads", "See download progress for Steam, Epic and itch.io games.", rgb(70, 120, 220)),
                ("Console Settings", "Change sound, theme, banners, API keys, setup, and reset data.", rgb(130, 130, 145)),
                ("YouTube", "Search YouTube and watch videos. Keep favorites and history.", rgb(255, 0, 0)),
            ],
        }
    }

    fn home_items(&self) -> Vec<HomeItem> {
        let apps = [HomeApp::EShop, HomeApp::Weather, HomeApp::MiiMaker, HomeApp::Profiles, HomeApp::ActivityLog, HomeApp::Notifications, HomeApp::Chat, HomeApp::Friends, HomeApp::Downloads, HomeApp::Settings, HomeApp::YouTube];
        let mut items = Vec::new();
        for (i, (title, desc, color)) in self.app_info().iter().enumerate() {
            items.push(HomeItem { title: title.to_string(), desc: desc.to_string(), app: apps[i], color: *color });
        }
        if let Some(d) = &self.data {
            for (i, g) in d.library.iter().enumerate() {
                let color = match g.source.as_str() {
                    "steam" => rgb(27, 40, 56),
                    "epic" => rgb(45, 45, 50),
                    "itch" => rgb(250, 92, 92),
                    "cwinsole" => rgb(200, 40, 50),
                    "plugin" => rgb(130, 90, 200),
                    _ => rgb(60, 110, 90),
                };
                items.push(HomeItem {
                    title: g.title.clone(),
                    desc: format!(
                        "{} game. Press Enter to launch.",
                        match g.source.as_str() {
                            "steam" => "Steam",
                            "epic" => "Epic Games",
                            "itch" => "itch.io",
                            "cwinsole" => "cwinsole",
                            "plugin" => "Plugin",
                            _ => "Manual",
                        }
                    ),
                    app: HomeApp::Game(i),
                    color,
                });
            }
        }
        items
    }

    fn announce_home(&mut self, sel: usize) {
        let items = self.home_items();
        if items.is_empty() {
            return;
        }
        let i = sel.min(items.len() - 1);
        let mode_name = self.mode.map(|m| m.title()).unwrap_or("Home");
        let s = format!(
            "{} home menu. {} of {}. {}. {}",
            mode_name,
            i + 1,
            items.len(),
            items[i].title,
            items[i].desc
        );
        self.say(&s);
    }

    fn shop_items(&self) -> Vec<(String, ShopAct)> {
        let mut v = Vec::new();
        let s = self.data.as_ref().map(|d| d.settings.clone()).unwrap_or_default();
        v.push(("cwinsole Games".to_string(), ShopAct::FreeGames));
        v.push(("Plugin Store".to_string(), ShopAct::PluginStore));
        if s.use_steam {
            v.push(("Search Steam".to_string(), ShopAct::SearchSteam));
        }
        if s.use_epic {
            v.push(("Search Epic Games".to_string(), ShopAct::SearchEpic));
        }
        if s.use_itch {
            v.push(("Search itch.io".to_string(), ShopAct::SearchItch));
        }
        v.push(("Popular free games".to_string(), ShopAct::Popular));
        if s.use_manual {
            v.push(("Add a game manually".to_string(), ShopAct::Manual));
        }
        v.push((format!("{} setup", self.shop_word()), ShopAct::Wizard));
        v.push(("Downloads".to_string(), ShopAct::Downloads));
        v.push(("Back to home".to_string(), ShopAct::Back));
        v
    }

    fn settings_cats(&self) -> Vec<(String, String)> {
        vec![
            ("Console and sound".into(), "Sound, language, country, screen aspect and date and time".into()),
            ("Profile and Network ID".into(), "Profile, sign in, cloud server, friends and achievements".into()),
            ("Internet and Weather".into(), "Windows internet settings, connection test, weather city and key".into()),
            (format!("{} and downloads", self.shop_word()), format!("{} sources, itch.io key, banners and setup", self.shop_word())),
            ("System".into(), "Console setup, reset, change mode and exit".into()),
            ("Advanced".into(), "Steam, Legendary, NVDA DLL and plugins".into()),
        ]
    }

    fn settings_items(&self, cat: usize) -> Vec<(String, String, SettingAct)> {
        let Some(d) = &self.data else { return Vec::new() };
        let s = &d.settings;
        let onoff = |b: bool| if b { "On".to_string() } else { "Off".to_string() };
        let secret = |b: &str| if b.trim().is_empty() { "Not set".to_string() } else { "Set".to_string() };
        let pname = match d.current() {
            Some(p) => format!("{} ({})", p.name, p.account_id),
            None => s.player_name.clone(),
        };
        match cat {
            1 => vec![
                ("Music".into(), onoff(s.music), SettingAct::ToggleMusic),
                ("Sound effects".into(), onoff(s.sound), SettingAct::ToggleSound),
                ("Volume".into(), format!("{} of 10", self.cfg.volume), SettingAct::Volume),
                ("Theme accent".into(), format!("{} of 4", (s.accent % 4) + 1), SettingAct::Accent),
                ("Language".into(), s.language.clone(), SettingAct::Language),
                ("Country or region".into(), s.region.clone(), SettingAct::Region),
                ("Screen aspect".into(), s.aspect.clone(), SettingAct::Aspect),
                ("Date and time".into(), "Windows time".into(), SettingAct::DateTimeInfo),
                ("Back".into(), String::new(), SettingAct::Back),
            ],
            2 => {
                let acct = if s.cloud_email.trim().is_empty() { "Not signed in".to_string() } else { format!("{} ({})", s.cloud_email, if s.cloud_friend_code.is_empty() { "no friend code" } else { &s.cloud_friend_code }) };
                vec![
                    ("Current profile".into(), pname, SettingAct::OpenProfiles),
                    ("Ask for a profile at start".into(), onoff(s.user_select_on_boot), SettingAct::ToggleUserSelect),
                    ("cwinsole Network account".into(), acct, SettingAct::CloudSignIn),
                    ("Cloud server URL".into(), if self.cfg.cloud_url.trim().is_empty() { "Not set".into() } else { self.cfg.cloud_url.clone() }, SettingAct::CloudUrl),
                    ("Friends".into(), format!("{} friends", self.friends.len()), SettingAct::OpenFriends),
                    ("Back".into(), String::new(), SettingAct::Back),
                ]
            }
            3 => vec![
                ("Internet Settings".into(), "on or off".into(), SettingAct::InternetSettings),
                ("Test Internet connection".into(), "Test".into(), SettingAct::TestNet),
                ("Weather city".into(), s.city.clone(), SettingAct::City),
                ("Weather provider".into(), self.cfg.weather_provider.clone(), SettingAct::WeatherProvider),
                ("Weather API key (OpenWeatherMap)".into(), secret(&self.cfg.weather_api_key), SettingAct::WeatherKey),
                ("Back".into(), String::new(), SettingAct::Back),
            ],
            4 => vec![
                ("itch.io API key".into(), secret(&self.cfg.itch_api_key), SettingAct::ItchKey),
                (format!("{} source: Steam", self.shop_word()), onoff(s.use_steam), SettingAct::ToggleSteam),
                (format!("{} source: Epic Games (Legendary)", self.shop_word()), onoff(s.use_epic), SettingAct::ToggleEpic),
                (format!("{} source: itch.io", self.shop_word()), onoff(s.use_itch), SettingAct::ToggleItch),
                (format!("{} source: Manual add", self.shop_word()), onoff(s.use_manual), SettingAct::ToggleManual),
                ("Change game banners".into(), "Open".into(), SettingAct::PickBanner),
                (format!("Run {} setup again", self.shop_word()), "Open".into(), SettingAct::RedoEShop),
                ("Back".into(), String::new(), SettingAct::Back),
            ],
            5 => vec![
                ("Check for updates".into(), format!("Version {}", update::CURRENT), SettingAct::CheckUpdate),
                ("Run console setup again".into(), "Open".into(), SettingAct::RedoSetup),
                ("Reset this mode's data".into(), "Reset".into(), SettingAct::ResetMode),
                ("Reset all data".into(), "Reset".into(), SettingAct::ResetAll),
                ("Change mode".into(), "Choose mode".into(), SettingAct::ChangeMode),
                ("Exit cwinsole".into(), "Exit".into(), SettingAct::Exit),
                ("Back".into(), String::new(), SettingAct::Back),
            ],
            6 => vec![
                ("Steam folder (advanced)".into(), if self.cfg.steam_path.trim().is_empty() { "Auto".into() } else { self.cfg.steam_path.clone() }, SettingAct::SteamPath),
                ("Legendary path (advanced)".into(), if self.cfg.legendary_path.trim().is_empty() { "Auto".into() } else { self.cfg.legendary_path.clone() }, SettingAct::LegendaryPath),
                ("NVDA client DLL (advanced)".into(), if self.cfg.nvda_dll.trim().is_empty() { "Auto".into() } else { self.cfg.nvda_dll.clone() }, SettingAct::NvdaDll),
                ("Plugins (advanced)".into(), onoff(self.cfg.plugins_enabled), SettingAct::TogglePlugins),
                ("yt-dlp path (advanced)".into(), if self.cfg.ytdlp_path.trim().is_empty() { "Auto".into() } else { self.cfg.ytdlp_path.clone() }, SettingAct::YtdlpPath),
                ("Back".into(), String::new(), SettingAct::Back),
            ],
            _ => vec![("Back".into(), String::new(), SettingAct::Back)],
        }
    }

    /// Add an achievement to the current profile and send it to the cloud profile when signed in.
    fn unlock_achievement(&mut self, id: &str, title: &str) {
        let Some(d) = &mut self.data else { return };
        let cur = if !d.current_profile.is_empty() {
            d.current_profile.clone()
        } else {
            d.profiles.first().map(|p| p.id.clone()).unwrap_or_default()
        };
        let Some(p) = d.profile_mut(&cur) else { return };
        if p.achievements.iter().any(|a| a == id) {
            return;
        }
        p.achievements.push(id.to_string());
        d.notify(format!("Achievement unlocked: {}.", title));
        self.save_mode();
        self.sfx(SfxKind::Done);
        self.say(&format!("Achievement unlocked. {}", title));
        let token = self.data.as_ref().map(|d| d.settings.cloud_token.clone()).unwrap_or_default();
        let base = self.cfg.cloud_url.clone();
        if !token.is_empty() && !base.is_empty() {
            let tx = self.tx.clone();
            let (id, title) = (id.to_string(), title.to_string());
            std::thread::spawn(move || {
                let r = cloud::push_achievement(&base, &token, &id, &title);
                let _ = r;
                let _ = tx;
            });
        }
    }

    fn cloud_signed_in(&self) -> Option<(String, String)> {
        let d = self.data.as_ref()?;
        if d.settings.cloud_token.trim().is_empty() {
            return None;
        }
        Some((self.cfg.cloud_url.clone(), d.settings.cloud_token.clone()))
    }

    /// Find the Wii channel banner music for a channel title.
    fn banner_music_for(&self, title: &str) -> Vec<PathBuf> {
        let mut dir = self.root.join("assets").join("wii").join("software-music");
        if !dir.is_dir() {
            dir = PathBuf::from("assets/wii/software-music");
        }
        let keys: [(&str, &str); 9] = [
            ("Wii Shop", "Wii Shop Channel"),
            ("Forecast", "Forecast Channel"),
            ("Mii Channel", "Mii Channel"),
            ("Users", "Mii Channel"),
            ("Photo", "Photo Channel"),
            ("Messages", "Wii Message Board"),
            ("Wii Chat", "Wii Chat"),
            ("Friends", "Friends"),
            ("Wii Options", "Wii Options"),
        ];
        let mut words: Vec<&str> = Vec::new();
        for (k, v) in keys {
            if title.contains(k) {
                words.push(v);
            }
        }
        if words.is_empty() {
            words.push(title.split_whitespace().next().unwrap_or("Wii"));
        }
        let Ok(rd) = fs::read_dir(&dir) else { return Vec::new() };
        let mut files: Vec<(String, PathBuf)> = rd.flatten().map(|e| e.path()).filter(|p| p.is_file()).map(|p| (p.file_name().map(|f| f.to_string_lossy().to_ascii_lowercase()).unwrap_or_default(), p)).collect();
        files.sort_by(|a, b| a.0.cmp(&b.0));
        let mut out: Vec<PathBuf> = Vec::new();
        for w in &words {
            let wl = w.to_ascii_lowercase();
            if let Some((_, p)) = files.iter().find(|(n, _)| n.contains(&wl) && n.contains("banner")) {
                if !out.contains(p) {
                    out.push(p.clone());
                }
            }
        }
        if out.is_empty() {
            for w in &words {
                let wl = w.to_ascii_lowercase();
                if let Some((_, p)) = files.iter().find(|(n, _)| n.contains(&wl)) {
                    if !out.contains(p) {
                        out.push(p.clone());
                    }
                }
            }
        }
        out
    }

    fn refresh_chat(&mut self) {
        if self.cloud_busy {
            return;
        }
        let base = self.cfg.cloud_url.clone();
        if base.trim().is_empty() {
            if let Screen::Chat { err, loading, .. } = &mut self.screen {
                *err = "No cloud server URL is set. Open Settings, Profile and Network ID, Cloud server URL.".into();
                *loading = false;
            }
            return;
        }
        self.cloud_busy = true;
        if let Screen::Chat { loading, .. } = &mut self.screen {
            *loading = true;
        }
        let tx = self.tx.clone();
        let since = self.chat_since;
        std::thread::spawn(move || {
            let r = cloud::chat_fetch(&base, since);
            match r {
                Ok(list) => {
                    let _ = tx.send(BgMsg::Cloud(CloudEvent::Chat(list)));
                }
                Err(e) => {
                    let _ = tx.send(BgMsg::Cloud(CloudEvent::ChatErr(e)));
                }
            }
        });
    }

    fn refresh_friends(&mut self) {
        if self.cloud_busy {
            return;
        }
        let Some((base, token)) = self.cloud_signed_in() else {
            if let Screen::Friends { err, loading, .. } = &mut self.screen {
                *err = "Sign in to cwinsole Network in Settings to use friends.".into();
                *loading = false;
            }
            return;
        };
        self.cloud_busy = true;
        if let Screen::Friends { loading, .. } = &mut self.screen {
            *loading = true;
        }
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let r = cloud::friends(&base, &token);
            let _ = tx.send(BgMsg::Cloud(CloudEvent::Friends(r)));
        });
    }

    fn say_profiles_line(&self, sel: usize) -> String {
        let Some(d) = &self.data else { return String::new() };
        if sel < d.profiles.len() {
            let p = &d.profiles[sel];
            let cur = if p.id == d.current_profile { " Current profile." } else { "" };
            let ach = if p.achievements.is_empty() { " No achievements yet.".to_string() } else { format!(" {} achievements: {}.", p.achievements.len(), p.achievements.join(", ")) };
            format!("Profile {} of {}. {}. cwinsole ID {}.{}{}", sel + 1, d.profiles.len(), p.name, p.account_id, cur, ach)
        } else {
            let label = match sel - d.profiles.len() {
                0 => "Edit current profile",
                1 => "Create new profile",
                2 => "Delete a profile",
                3 => "Friends",
                _ => "Back",
            };
            label.to_string()
        }
    }

    fn say_friend(&self, sel: usize) {
        if let Some(f) = self.friends.get(sel) {
            self.say(&format!("{} of {}. {} Friend code {}. {} achievements.", sel + 1, self.friends.len(), f.username, f.code, f.achievements));
        } else {
            self.say("No friends yet. Press A to add a friend with a friend code.");
        }
    }

    fn account_items(&self) -> Vec<(String, String, AccountAct)> {
        let Some(d) = &self.data else { return Vec::new() };
        let s = &d.settings;
        if s.cloud_email.trim().is_empty() {
            vec![
                ("Sign in or create account".into(), "Open".into(), AccountAct::SignIn),
                ("Back".into(), String::new(), AccountAct::Back),
            ]
        } else {
            let code = if s.cloud_friend_code.is_empty() { "no friend code".to_string() } else { s.cloud_friend_code.clone() };
            vec![
                ("Account details".into(), s.cloud_email.clone(), AccountAct::Details),
                ("Change user name".into(), "Change".into(), AccountAct::Username),
                ("Change password".into(), "Change".into(), AccountAct::Password),
                ("Sign out".into(), "Sign out".into(), AccountAct::SignOut),
                ("Delete account".into(), "Delete".into(), AccountAct::Delete),
                ("Back".into(), String::new(), AccountAct::Back),
            ]
        }
    }

    fn cloud_auth_open(&mut self) {
        let signed = self.data.as_ref().map(|d| d.settings.cloud_email.clone()).unwrap_or_default();
        self.say("cwinsole Network. Type your email, password and user name. Up and Down move between the fields and the two buttons, Sign in and Create account. Enter on a field moves to the next one. Enter on a button sends it. Escape goes back.");
        self.screen = Screen::CloudAuth { mode: 0, email: signed, password: String::new(), username: String::new(), field: 0, busy: false, err: String::new() };
    }

    fn add_game(&mut self, entry: GameEntry, banner_url: &str) {
        let Some(m) = self.mode else { return };
        if let Some(d) = &mut self.data {
            if let Some(existing) = d.library.iter_mut().find(|g| g.id == entry.id) {
                existing.title = entry.title.clone();
                if !banner_url.is_empty() {
                    let dest = m.banners_dir(&self.root).join(format!("{}.png", sanitize(&entry.id)));
                    existing.banner = dest.to_string_lossy().to_string();
                }
            } else {
                let mut e = entry.clone();
                if !banner_url.is_empty() {
                    let dest = m.banners_dir(&self.root).join(format!("{}.png", sanitize(&entry.id)));
                    e.banner = dest.to_string_lossy().to_string();
                }
                let t = e.title.clone();
                d.library.push(e);
                d.notify(format!("{} was added to your library.", t));
            }
            d.save(m, &self.root);
        }
        let count = self.data.as_ref().map(|d| d.library.len()).unwrap_or(0);
        if count >= 3 {
            self.unlock_achievement("collector", "Three games");
        }
        if !banner_url.is_empty() {
            let dest = m.banners_dir(&self.root).join(format!("{}.png", sanitize(&entry.id)));
            net::spawn_banner_download(
                banner_url.to_string(),
                dest,
                entry.id.clone(),
                self.tx.clone(),
            );
        }
    }

    fn start_steam_install(&mut self, appid: &str, title: &str) {
        let allowed = self.data.as_ref().map(|d| d.settings.use_steam).unwrap_or(true);
        if !allowed {
                            self.say(&format!("Steam is turned off in {} setup.", self.shop_word()));
            return;
        }
        let id = format!("steam-{}", appid);
        if !self.downloads.iter().any(|d| d.id == id) {
            self.downloads.push(DownloadItem {
                id: id.clone(),
                title: title.to_string(),
                source: "steam".into(),
                appid: appid.to_string(),
                percent: 0.0,
                status: "Waiting for Steam...".into(),
                done: false,
                ok: false,
            });
        }
        self.toast_msg(&format!("Asking Steam to install {}.", title));
        self.say(&format!("Asking Steam to install {}. Progress shows in Downloads.", title));
        net::steam_install(appid, self.tx.clone(), id);
    }

    fn start_epic_install(&mut self, slug: &str, title: &str) {
        let allowed = self.data.as_ref().map(|d| d.settings.use_epic).unwrap_or(true);
        if !allowed {
                            self.say(&format!("Epic Games is turned off in {} setup.", self.shop_word()));
            return;
        }
        let Some(leg) = self.legendary_exe() else {
            self.say("Legendary was not found. Install Legendary and run legendary auth first.");
            self.toast_msg("Legendary not found. Set its path or install it.");
            return;
        };
        let Some(m) = self.mode else { return };
        let id = format!("epic-{}", slug);
        if !self.downloads.iter().any(|d| d.id == id) {
            self.downloads.push(DownloadItem {
                id: id.clone(),
                title: title.to_string(),
                source: "epic".into(),
                appid: slug.to_string(),
                percent: 0.0,
                status: "Starting Legendary...".into(),
                done: false,
                ok: false,
            });
        }
        let dest = m.downloads_dir(&self.root).join("epic");
        self.say(&format!("Starting Legendary install for {}.", title));
        net::spawn_legendary_install(
            leg.to_string_lossy().to_string(),
            slug.to_string(),
            title.to_string(),
            dest,
            self.tx.clone(),
            id,
        );
    }

    fn start_itch_install(&mut self, game_id: &str, title: &str, url: &str) {
        let allowed = self.data.as_ref().map(|d| d.settings.use_itch).unwrap_or(true);
        if !allowed {
                            self.say(&format!("itch.io is turned off in {} setup.", self.shop_word()));
            return;
        }
        let key = self.cfg.itch_api_key.clone();
        if key.trim().is_empty() {
            let _ = open::that(url);
            self.say(&format!(
                "Added {}. No itch.io API key is set, so I opened the game page in your browser. Add a key in Settings to download in the app.",
                title
            ));
            return;
        }
        let Some(m) = self.mode else { return };
        let id = format!("itch-{}", game_id);
        if !self.downloads.iter().any(|d| d.id == id) {
            self.downloads.push(DownloadItem {
                id: id.clone(),
                title: title.to_string(),
                source: "itch".into(),
                appid: game_id.to_string(),
                percent: 0.0,
                status: "Starting itch.io download...".into(),
                done: false,
                ok: false,
            });
        }
        let dest = m.downloads_dir(&self.root).join("itch");
        self.say(&format!("Starting itch.io download for {}.", title));
        net::spawn_itch_download(
            game_id.to_string(),
            title.to_string(),
            key,
            dest,
            self.tx.clone(),
            id,
        );
    }

    fn launch_game(&mut self, idx: usize) {
        let Some(d) = &self.data else { return };
        let Some(g) = d.library.get(idx) else { return };
        let g = g.clone();
        let res: Result<(), String> = match g.source.as_str() {
            "steam" => open::that(format!("steam://rungameid/{}", g.source_id))
                .map_err(|e| format!("Steam could not be opened: {}", e)),
            "epic" => {
                if let Some(leg) = self.legendary_exe() {
                    match Command::new(leg).args(["launch", &g.source_id]).spawn() {
                        Ok(_) => Ok(()),
                        Err(e) => Err(format!("Legendary launch failed: {}", e)),
                    }
                } else {
                    Err("Legendary was not found.".to_string())
                }
            }
            "itch" => {
                if Path::new(&g.launch).is_file() {
                    open::that(&g.launch).map_err(|e| e.to_string())
                } else {
                    open::that(&g.source_id).map_err(|e| e.to_string())
                }
            }
            _ => {
                if Path::new(&g.launch).is_file() {
                    open::that(&g.launch).map_err(|e| e.to_string())
                } else {
                    Err(format!("File not found: {}", g.launch))
                }
            }
        };
        match res {
            Ok(_) => {
                self.sfx(SfxKind::Select);
                let stamp = chrono::Local::now().format("%Y-%m-%d %H:%M").to_string();
                let who = self
                    .data
                    .as_ref()
                    .and_then(|d| d.current().map(|p| p.name.clone()))
                    .unwrap_or_default();
                if let Some(d) = &mut self.data {
                    if let Some(st) = d.stats.iter_mut().find(|s| s.title == g.title) {
                        st.launches += 1;
                        st.last_played = stamp;
                        st.profile = who;
                    } else {
                        d.stats.push(PlayStat { title: g.title.clone(), launches: 1, last_played: stamp, profile: who });
                    }
                    let cur = d.current_profile.clone();
                    if let Some(p) = d.profile_mut(&cur) {
                        p.launches += 1;
                    }
                }
                self.save_mode();
                let launches_now = self.data.as_ref().and_then(|d| d.current().map(|p| p.launches)).unwrap_or(0);
                self.unlock_achievement("first-launch", "First launch");
                if launches_now >= 5 {
                    self.unlock_achievement("five-launches", "Five launches");
                }
                self.say(&format!("Launching {}.", g.title));
                self.toast_msg(&format!("Launching {}.", g.title));
            }
            Err(e) => {
                self.sfx(SfxKind::Error);
                self.say(&e);
                self.toast_msg(&e);
            }
        }
    }

    fn refresh_weather(&mut self) {
        let (city, provider, key) = self
            .data
            .as_ref()
            .map(|d| {
                (
                    d.settings.city.clone(),
                    self.cfg.weather_provider.clone(),
                    self.cfg.weather_api_key.clone(),
                )
            })
            .unwrap_or_else(|| ("New York".into(), "open-meteo".into(), String::new()));
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let r = net::fetch_weather(&city, &provider, &key);
            let _ = tx.send(BgMsg::Weather(r));
        });
    }

    fn weather_summary(info: &WeatherInfo) -> String {
        let mut s = format!(
            "Weather in {}. {} degrees Celsius, {}. Feels like {}. Humidity {}. Wind {}.",
            info.place, info.temp, info.desc, info.feels, info.humidity, info.wind
        );
        for d in &info.days {
            s.push_str(&format!(" {}: {} to {} degrees, {}.", d.name, d.lo, d.hi, d.desc));
        }
        s
    }

    fn refresh_downloads_from_library(&mut self) {
        let Some(d) = &self.data else { return };
        let games = d.library.clone();
        for g in games {
            if (g.source == "steam" || g.source == "epic") && !self.downloads.iter().any(|x| x.id == g.id) {
                self.downloads.push(DownloadItem {
                    id: g.id.clone(),
                    title: g.title.clone(),
                    source: g.source.clone(),
                    appid: g.source_id.clone(),
                    percent: 0.0,
                    status: "Not started in this session".into(),
                    done: true,
                    ok: true,
                });
            }
        }
    }

    fn poll_steam_downloads(&mut self) {
        let mut newly_done: Vec<String> = Vec::new();
        for i in 0..self.downloads.len() {
            if self.downloads[i].source != "steam" || self.downloads[i].done {
                continue;
            }
            let appid = self.downloads[i].appid.clone();
            let Some(acf) = self.find_acf(&appid) else {
                continue;
            };
            let Some(m) = net::read_steam_manifest(&acf) else {
                continue;
            };
            let pct = if m.bytes_to_download > 0 {
                (m.bytes_downloaded as f32 / m.bytes_to_download as f32 * 100.0).clamp(0.0, 100.0)
            } else if m.state_flags & 4 != 0 {
                100.0
            } else {
                0.0
            };
            let done = (m.state_flags & 4 != 0)
                && (m.bytes_to_download == 0 || m.bytes_downloaded >= m.bytes_to_download);
            let status = if done {
                "Installed".to_string()
            } else if m.bytes_to_download > 0 {
                format!(
                    "Downloading - {:.1} MB of {:.1} MB",
                    m.bytes_downloaded as f64 / 1048576.0,
                    m.bytes_to_download as f64 / 1048576.0
                )
            } else if m.state_flags & 1024 != 0 {
                "Preparing install in Steam...".to_string()
            } else {
                "Waiting for Steam...".to_string()
            };
            self.downloads[i].percent = pct;
            self.downloads[i].status = status;
            if done {
                self.downloads[i].done = true;
                self.downloads[i].ok = true;
                newly_done.push(self.downloads[i].title.clone());
                if let (Some(md), Some(d)) = (self.mode, &mut self.data) {
                    if let Some(g) = d.library.iter_mut().find(|g| g.source == "steam" && g.source_id == appid) {
                        g.installed = true;
                    }
                    d.save(md, &self.root);
                }
            }
        }
        for t in newly_done {
            self.sfx(SfxKind::Done);
            self.say(&format!("{} finished installing on Steam.", t));
            self.toast_msg(&format!("{} installed.", t));
            if let Some(d) = &mut self.data {
                d.notify(format!("{} finished installing.", t));
            }
            self.save_mode();
        }
    }

    fn apply_input(&mut self, act: InputAct, value: String) {
        let v = value.trim().to_string();
        match act {
            InputAct::City => {
                if let Some(d) = &mut self.data {
                    d.settings.city = v.clone();
                }
                self.save_mode();
                self.say(&format!("Weather city set to {}.", v));
            }
            InputAct::PlayerName => {
                if let Some(d) = &mut self.data {
                    d.settings.player_name = if v.is_empty() { "Player".to_string() } else { v.clone() };
                }
                self.save_mode();
                self.say(&format!("Player name set to {}.", v));
            }
            InputAct::WeatherKey => {
                self.cfg.weather_api_key = v.clone();
                self.cfg.save(&self.root);
                self.say("Weather API key saved.");
            }
            InputAct::ItchKey => {
                self.cfg.itch_api_key = v.clone();
                self.cfg.save(&self.root);
                self.say("itch.io API key saved.");
            }
            InputAct::NvdaDll => {
                self.cfg.nvda_dll = v.clone();
                self.cfg.save(&self.root);
                self.nvda = Nvda::load(&self.cfg.nvda_dll);
                self.say("NVDA client reloaded.");
            }
            InputAct::LegendaryPath => {
                self.cfg.legendary_path = v.clone();
                self.cfg.save(&self.root);
                self.say("Legendary path saved.");
            }
            InputAct::SteamPath => {
                self.cfg.steam_path = v.clone();
                self.cfg.save(&self.root);
                self.say("Steam path saved.");
            }
            InputAct::CloudUrl => {
                let mut url = v.trim().trim_end_matches('/').to_string();
                if url.is_empty() && !DEFAULT_CLOUD_URL.is_empty() {
                    url = DEFAULT_CLOUD_URL.to_string();
                }
                self.cfg.cloud_url = url;
                self.cfg.save(&self.root);
                let msg = if self.cfg.cloud_url.is_empty() { "Cloud server URL cleared.".to_string() } else { format!("Cloud server URL set to {}.", self.cfg.cloud_url) };
                self.say(&msg);
            }
            InputAct::FriendCode => {
                if v.trim().is_empty() {
                    self.say("No friend code typed.");
                } else if let Some((base, token)) = self.cloud_signed_in() {
                    if self.cloud_busy {
                        self.say("Please wait. The cloud server is busy.");
                    } else {
                        self.cloud_busy = true;
                        let tx = self.tx.clone();
                        let code = v.trim().to_string();
                        self.say(&format!("Adding friend {}.", code));
                        std::thread::spawn(move || {
                            let r = cloud::friend_add(&base, &token, &code);
                            let _ = tx.send(BgMsg::Cloud(CloudEvent::Friends(r)));
                        });
                    }
                } else {
                    self.say("Sign in to cwinsole Network first.");
                }
                self.screen = Screen::Friends { sel: 0, loading: false, err: String::new() };
            }
            InputAct::AccountUsername => {
                let name = v.trim().to_string();
                if name.len() < 2 || name.len() > 16 || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                    self.say("The user name must be 2 to 16 letters, digits or _.");
                } else if let Some((base, token)) = self.cloud_signed_in() {
                    self.cloud_busy = true;
                    let tx = self.tx.clone();
                    self.say("Changing your user name.");
                    std::thread::spawn(move || {
                        let r = cloud::account_username(&base, &token, &name);
                        let msg = match r {
                            Ok(m) => m,
                            Err(e) => format!("Could not change the user name: {}", e),
                        };
                        let _ = tx.send(BgMsg::Cloud(CloudEvent::Msg(msg)));
                    });
                } else {
                    self.say("Sign in to cwinsole Network first.");
                }
            }
            InputAct::AccountPassword => {
                if v.len() < 6 {
                    self.say("The password needs at least 6 characters.");
                } else if let Some((base, token)) = self.cloud_signed_in() {
                    // The new password is typed as "current,new" only when changing; otherwise ask for the current password too.
                    let parts: Vec<&str> = v.splitn(2, ',').collect();
                    if parts.len() == 2 {
                        let (current, newpw) = (parts[0].to_string(), parts[1].to_string());
                        if newpw.len() < 6 {
                            self.say("The new password needs at least 6 characters. Type the current password, a comma, then the new password.");
                        } else {
                            self.cloud_busy = true;
                            let tx = self.tx.clone();
                            self.say("Changing your password.");
                            std::thread::spawn(move || {
                                let r = cloud::account_password(&base, &token, &current, &newpw);
                                let msg = match r {
                                    Ok(m) => m,
                                    Err(e) => format!("Could not change the password: {}", e),
                                };
                                let _ = tx.send(BgMsg::Cloud(CloudEvent::Msg(msg)));
                            });
                        }
                    } else {
                        self.say("Type the current password, then a comma, then the new password.");
                    }
                } else {
                    self.say("Sign in to cwinsole Network first.");
                }
            }
            InputAct::YtdlpPath => {
                self.cfg.ytdlp_path = v.trim().to_string();
                self.cfg.save(&self.root);
                match youtube::find_ytdlp(&self.cfg.ytdlp_path) {
                    Some(p) => self.say(&format!("yt-dlp path saved. Found {}.", p.display())),
                    None => self.say("yt-dlp path saved, but yt-dlp was not found there. YouTube needs yt-dlp."),
                }
            }
            InputAct::BannerFor(idx) => {
                let p = PathBuf::from(&v);
                if v.is_empty() || p.is_file() {
                    if let Some(d) = &mut self.data {
                        if let Some(g) = d.library.get_mut(idx) {
                            g.banner = v.clone();
                            let gid = g.id.clone();
                            self.save_mode();
                            if p.is_file() {
                                if let Some(img) = draw::load_image(&p, 520, 300) {
                                    self.banners.insert(gid, img);
                                }
                            }
                            self.say("Banner saved.");
                        }
                    }
                } else {
                    self.say("That banner image file was not found.");
                }
            }
        }
    }

    fn do_confirm(&mut self, act: ConfirmAct, yes: bool) {
        if !yes {
            self.sfx(SfxKind::Back);
            self.say("Cancelled.");
            match &act {
                ConfirmAct::DeleteProfile(_) => self.screen = Screen::Profiles { sel: 0 },
                ConfirmAct::ClearStats => self.screen = Screen::ActivityLog { sel: 0 },
                ConfirmAct::ClearNotifications => self.screen = Screen::Notifications { sel: 0 },
                ConfirmAct::EnablePlugins => {
                    self.say("Plugins stay off.");
                    self.screen = Screen::Settings { cat: 6, sel: 3 };
                }
                ConfirmAct::CloudSignOut => {
                    self.say("Sign out cancelled.");
                    self.screen = Screen::AccountSettings { sel: 0 };
                }
                ConfirmAct::CloudDeleteAccount => {
                    self.say("Account delete cancelled.");
                    self.screen = Screen::AccountSettings { sel: 0 };
                }
                ConfirmAct::InstallUpdate(_) => {
                    self.say("Update cancelled.");
                    self.screen = Screen::Settings { cat: 5, sel: 0 };
                }
                _ => self.screen = Screen::Settings { cat: 0, sel: 0 },
            }
            return;
        }
        match act {
            ConfirmAct::ResetMode(m) => {
                reset_mode(m, &self.root);
                self.sfx(SfxKind::Notify);
                self.say(&format!("{} data was reset.", m.title()));
                self.stop_to_chooser(0);
            }
            ConfirmAct::ResetAll => {
                reset_all(&self.root);
                self.cfg = GlobalConfig::default();
                self.cfg.save(&self.root);
                self.audio.stop_bgm();
                self.sfx(SfxKind::Notify);
                self.say("All cwinsole data was reset.");
                self.stop_to_chooser(0);
            }
            ConfirmAct::DeleteProfile(id) => {
                if let Some(d) = &mut self.data {
                    d.profiles.retain(|p| p.id != id);
                    if d.current_profile == id {
                        d.current_profile = d.profiles.first().map(|p| p.id.clone()).unwrap_or_default();
                        d.settings.player_name = d.profiles.first().map(|p| p.name.clone()).unwrap_or_else(|| "Player".into());
                    }
                }
                self.save_mode();
                self.sfx(SfxKind::Notify);
                self.say("Profile deleted.");
                self.screen = Screen::Profiles { sel: 0 };
            }
            ConfirmAct::ClearStats => {
                if let Some(d) = &mut self.data {
                    d.stats.clear();
                }
                self.save_mode();
                self.sfx(SfxKind::Notify);
                self.say("Activity Log cleared.");
                self.screen = Screen::ActivityLog { sel: 0 };
            }
            ConfirmAct::ClearNotifications => {
                if let Some(d) = &mut self.data {
                    d.notifications.clear();
                }
                self.save_mode();
                self.sfx(SfxKind::Notify);
                self.say("Messages cleared.");
                self.screen = Screen::Notifications { sel: 0 };
            }
            ConfirmAct::EnablePlugins => {
                self.sfx(SfxKind::Select);
                self.setting_adjust(SettingAct::TogglePlugins, 1);
                self.screen = Screen::Settings { cat: 6, sel: 3 };
            }
            ConfirmAct::CloudSignOut => {
                if let Some(d) = &mut self.data {
                    d.settings.cloud_email.clear();
                    d.settings.cloud_token.clear();
                    d.settings.cloud_friend_code.clear();
                }
                self.friends.clear();
                self.save_mode();
                self.sfx(SfxKind::Notify);
                self.say("Signed out of cwinsole Network.");
                self.screen = Screen::AccountSettings { sel: 0 };
            }
            ConfirmAct::CloudDeleteAccount => {
                if let Some((base, token)) = self.cloud_signed_in() {
                    if self.cloud_busy {
                        self.say("Please wait. The cloud server is busy.");
                        self.screen = Screen::AccountSettings { sel: 0 };
                    } else {
                        self.cloud_busy = true;
                        let tx = self.tx.clone();
                        self.say("Deleting your cwinsole Network account.");
                        std::thread::spawn(move || {
                            let r = cloud::account_delete(&base, &token);
                            let _ = tx.send(BgMsg::Cloud(CloudEvent::Deleted(r)));
                        });
                        self.screen = Screen::AccountSettings { sel: 0 };
                    }
                } else {
                    self.say("Not signed in.");
                    self.screen = Screen::AccountSettings { sel: 0 };
                }
            }
            ConfirmAct::InstallUpdate(rel) => {
                self.say(&format!("Downloading cwinsole {}. The app starts again when the update is ready.", rel.version));
                self.toast_msg("Downloading update...");
                self.screen = Screen::Home { sel: 0 };
                let tx = self.tx.clone();
                std::thread::spawn(move || {
                    let dest = update::download_path();
                    let r = update::download(&rel.url, &dest).and_then(|_| update::apply_and_restart(&dest));
                    let _ = tx.send(BgMsg::UpdateInstalling(r));
                });
            }
        }
    }

    fn announce_profiles(&self, sel: usize) {
        let s = self.say_profiles_line(sel);
        self.say(&s);
    }

    fn stat_say(&self, sel: usize) -> String {
        let Some(d) = &self.data else { return String::new() };
        if sel < d.stats.len() {
            let st = &d.stats[sel];
            let who = if st.profile.is_empty() { String::new() } else { format!(" Last used by {}.", st.profile) };
            format!("{} of {}. {}. Played {} times. Last played {}.{}", sel + 1, d.stats.len(), st.title, st.launches, st.last_played, who)
        } else if sel == d.stats.len() {
            if d.stats.is_empty() { "Clear Activity Log".to_string() } else { "Clear Activity Log".to_string() }
        } else {
            "Back".to_string()
        }
    }

    fn notification_say(&self, sel: usize) -> String {
        let Some(d) = &self.data else { return String::new() };
        if sel < d.notifications.len() {
            format!("{} of {}. {}", sel + 1, d.notifications.len(), d.notifications[sel])
        } else if sel == d.notifications.len() {
            "Clear messages".to_string()
        } else {
            "Back".to_string()
        }
    }

    fn setting_activate(&mut self, act: SettingAct) {
        let mode = self.mode;
        match act {
            SettingAct::ToggleMusic => {
                if let Some(d) = &mut self.data {
                    d.settings.music = !d.settings.music;
                }
                self.save_mode();
                self.apply_audio_settings();
                self.say(&format!(
                    "Music is now {}.",
                    if self.audio.music { "on" } else { "off" }
                ));
            }
            SettingAct::ToggleSound => {
                if let Some(d) = &mut self.data {
                    d.settings.sound = !d.settings.sound;
                }
                self.save_mode();
                self.apply_audio_settings();
                self.say(&format!(
                    "Sound effects are now {}.",
                    if self.audio.enabled { "on" } else { "off" }
                ));
            }
            SettingAct::Volume => {}
            SettingAct::Accent => {
                if let Some(d) = &mut self.data {
                    d.settings.accent = (d.settings.accent + 1) % 4;
                }
                self.save_mode();
                self.sfx(SfxKind::Move);
            }
            SettingAct::OpenProfiles => {
                let selp = self
                    .data
                    .as_ref()
                    .map(|d| d.profiles.iter().position(|p| p.id == d.current_profile).unwrap_or(0))
                    .unwrap_or(0);
                self.screen = Screen::Profiles { sel: selp };
                self.announce_profiles(selp);
            }
            SettingAct::ToggleUserSelect => {
                if let Some(d) = &mut self.data {
                    d.settings.user_select_on_boot = !d.settings.user_select_on_boot;
                }
                self.save_mode();
                let on = self.data.as_ref().map(|d| d.settings.user_select_on_boot).unwrap_or(false);
                self.say(&format!("Ask for a profile at start is now {}.", if on { "on" } else { "off" }));
            }
            SettingAct::PlayerName => {
                let cur = self
                    .data
                    .as_ref()
                    .map(|d| d.settings.player_name.clone())
                    .unwrap_or_default();
                self.screen = Screen::Input {
                    title: "Player name".into(),
                    value: cur,
                    action: InputAct::PlayerName,
                };
                self.say("Edit player name. Type the name, then press Enter.");
            }
            SettingAct::City => {
                let cur = self
                    .data
                    .as_ref()
                    .map(|d| d.settings.city.clone())
                    .unwrap_or_default();
                self.screen = Screen::Input {
                    title: "Weather city".into(),
                    value: cur,
                    action: InputAct::City,
                };
                self.say("Edit weather city. Type the city name, then press Enter.");
            }
            SettingAct::WeatherProvider => {
                self.cfg.weather_provider = if self.cfg.weather_provider == "open-meteo" {
                    "openweathermap".to_string()
                } else {
                    "open-meteo".to_string()
                };
                self.cfg.save(&self.root);
                self.say(&format!("Weather provider is now {}.", self.cfg.weather_provider));
            }
            SettingAct::WeatherKey => {
                self.screen = Screen::Input {
                    title: "OpenWeatherMap API key".into(),
                    value: self.cfg.weather_api_key.clone(),
                    action: InputAct::WeatherKey,
                };
                self.say("Edit weather API key. Type the key, then press Enter.");
            }
            SettingAct::ItchKey => {
                self.screen = Screen::Input {
                    title: "itch.io API key".into(),
                    value: self.cfg.itch_api_key.clone(),
                    action: InputAct::ItchKey,
                };
                self.say("Edit itch.io API key. Type the key, then press Enter.");
            }
            SettingAct::ToggleSteam => {
                if let Some(d) = &mut self.data {
                    d.settings.use_steam = !d.settings.use_steam;
                }
                self.save_mode();
                self.sfx(SfxKind::Move);
            }
            SettingAct::ToggleEpic => {
                if let Some(d) = &mut self.data {
                    d.settings.use_epic = !d.settings.use_epic;
                }
                self.save_mode();
                self.sfx(SfxKind::Move);
            }
            SettingAct::ToggleItch => {
                if let Some(d) = &mut self.data {
                    d.settings.use_itch = !d.settings.use_itch;
                }
                self.save_mode();
                self.sfx(SfxKind::Move);
            }
            SettingAct::ToggleManual => {
                if let Some(d) = &mut self.data {
                    d.settings.use_manual = !d.settings.use_manual;
                }
                self.save_mode();
                self.sfx(SfxKind::Move);
            }
            SettingAct::TogglePlugins => {
                if self.cfg.plugins_enabled {
                    self.setting_adjust(SettingAct::TogglePlugins, 1);
                } else {
                    let msg = "Enabling plugins may allow malicious code to execute on your device. Please be careful what plugins you install and what plugin installers you run, and you must click OK to continue.";
                    self.say(msg);
                    self.screen = Screen::Confirm { msg: msg.into(), action: ConfirmAct::EnablePlugins, yes: false };
                }
            }
            SettingAct::Language | SettingAct::Region | SettingAct::Aspect => {
                self.setting_adjust(act, 1);
            }
            SettingAct::DateTimeInfo => {
                let s = format!("Date and time. Today is {}. The time is {}. cwinsole uses the Windows date and time.", now_date(), now_clock());
                self.say(&s);
                self.screen = Screen::Message { title: "Date and time".into(), body: s };
            }
            SettingAct::InternetSettings => {
                let adapters = net::list_adapters();
                let msg = if adapters.is_empty() { "No network adapters were found. Open Windows network settings.".to_string() } else { "Up and Down choose an adapter. Enter turns it on or off.".to_string() };
                self.say(&format!("Internet Settings. {} adapters. {}", adapters.len(), msg));
                self.screen = Screen::InternetSettings { sel: 0, adapters, msg };
            }
            SettingAct::TestNet => {
                self.say("Testing your Internet connection.");
                self.toast_msg("Testing Internet connection...");
                let tx = self.tx.clone();
                std::thread::spawn(move || {
                    let ok = net::test_connection();
                    let _ = tx.send(BgMsg::NetCheck(ok));
                });
            }
            SettingAct::CloudSignIn => {
                self.screen = Screen::AccountSettings { sel: 0 };
                let items = self.account_items();
                let first = items.first().map(|it| format!("{}: {}", it.0, it.1)).unwrap_or_default();
                self.say(&format!("cwinsole Network ID settings. {}", first));
            }
            SettingAct::CloudUrl => {
                self.say("Type the cloud server URL, for example your Cloudflare Worker address, then press Enter.");
                self.screen = Screen::Input { title: "Cloud server URL".into(), value: self.cfg.cloud_url.clone(), action: InputAct::CloudUrl };
            }
            SettingAct::OpenFriends => {
                self.friends.clear();
                let signed = self.data.as_ref().map(|d| !d.settings.cloud_token.trim().is_empty()).unwrap_or(false);
                self.say(if signed { "Friends. Loading your friends list." } else { "Friends. Sign in to cwinsole Network in Settings to use friends." });
                self.screen = Screen::Friends { sel: 0, loading: signed, err: String::new() };
                if signed {
                    self.refresh_friends();
                }
            }
            SettingAct::PickBanner => {
                self.screen = Screen::BannerPick { sel: 0 };
                self.say("Pick a game to change its banner.");
            }
            SettingAct::RedoEShop => {
                if let Some(d) = &mut self.data {
                    d.settings.eshop_setup_done = false;
                }
                self.save_mode();
                let s = self.data.as_ref().map(|d| d.settings.clone()).unwrap_or_default();
                let steam = self.steam_found();
                let epic = self.legendary_exe().is_some();
                self.screen = Screen::ShopWizard {
                    step: 0,
                    use_steam: steam || s.use_steam,
                    use_epic: epic || s.use_epic,
                    use_itch: s.use_itch,
                    use_manual: s.use_manual,
                };
                self.say(&format!("{} setup. Question 1 of 4. Do you have Steam installed? Use Left or Right to choose, then Enter.", self.shop_word()));
            }
            SettingAct::RedoSetup => {
                if let Some(d) = &mut self.data {
                    d.settings.setup_done = false;
                }
                self.save_mode();
                self.open_setup();
            }
            SettingAct::ResetMode => {
                let name = mode.map(|m| m.title()).unwrap_or("mode");
                self.screen = Screen::Confirm {
                    msg: format!("Reset all data for {}? Games, Miis, banners and settings for this mode are deleted.", name),
                    action: ConfirmAct::ResetMode(mode.unwrap_or(Mode::ThreeDs)),
                    yes: false,
                };
                self.say("Are you sure? Left or Right to choose, Enter to confirm.");
            }
            SettingAct::ResetAll => {
                self.screen = Screen::Confirm {
                    msg: "Reset all cwinsole data? All modes, all games, Miis and settings are deleted.".into(),
                    action: ConfirmAct::ResetAll,
                    yes: false,
                };
                self.say("Are you sure? Left or Right to choose, Enter to confirm.");
            }
            SettingAct::ChangeMode => {
                let sel = mode.map(|m| Mode::ALL.iter().position(|x| *x == m).unwrap_or(0)).unwrap_or(0);
                self.stop_to_chooser(sel);
                self.say("Choose mode. Use Up and Down, then press Enter.");
            }
            SettingAct::Exit => {
                std::process::exit(0);
            }
            SettingAct::SteamPath => {
                self.screen = Screen::Input {
                    title: "Steam folder or steamapps path".into(),
                    value: self.cfg.steam_path.clone(),
                    action: InputAct::SteamPath,
                };
                self.say("Type the Steam folder or steamapps folder path, then press Enter. Leave it empty for automatic detection.");
            }
            SettingAct::LegendaryPath => {
                self.screen = Screen::Input {
                    title: "Legendary program path".into(),
                    value: self.cfg.legendary_path.clone(),
                    action: InputAct::LegendaryPath,
                };
                self.say("Type the full path of legendary.exe, then press Enter. Leave it empty for automatic detection.");
            }
            SettingAct::NvdaDll => {
                self.screen = Screen::Input {
                    title: "NVDA client DLL path".into(),
                    value: self.cfg.nvda_dll.clone(),
                    action: InputAct::NvdaDll,
                };
                self.say("Type the full path of nvdaControllerClient64.dll, then press Enter. Leave it empty for automatic detection.");
            }
            SettingAct::CheckUpdate => {
                self.say("Checking for updates.");
                self.toast_msg("Checking for updates...");
                let tx = self.tx.clone();
                std::thread::spawn(move || {
                    let r = update::check();
                    let _ = tx.send(BgMsg::Update(r));
                });
            }
            SettingAct::YtdlpPath => {
                self.screen = Screen::Input {
                    title: "yt-dlp program path".into(),
                    value: self.cfg.ytdlp_path.clone(),
                    action: InputAct::YtdlpPath,
                };
                self.say("Type the full path of yt-dlp.exe, then press Enter. Leave it empty to find yt-dlp automatically.");
            }
            SettingAct::Back => {
                self.sfx(SfxKind::Back);
                self.screen = Screen::Home { sel: 0 };
                self.announce_home(0);
            }
        }
    }

    fn setting_adjust(&mut self, act: SettingAct, delta: i32) {
        match act {
            SettingAct::Volume => {
                let v = self.cfg.volume as i32 + delta;
                self.cfg.volume = v.clamp(0, 10) as u8;
                self.cfg.save(&self.root);
                self.audio.volume = self.cfg.volume as f32 / 10.0;
                self.apply_audio_settings();
                self.say(&format!("Volume {} of 10.", self.cfg.volume));
            }
            SettingAct::Accent => {
                if let Some(d) = &mut self.data {
                    let a = (d.settings.accent as i32 + delta).rem_euclid(4);
                    d.settings.accent = a as u8;
                }
                self.save_mode();
                self.sfx(SfxKind::Move);
            }
            SettingAct::Language => {
                if let Some(d) = &mut self.data {
                    let v = (LANGS.iter().position(|x| *x == d.settings.language).unwrap_or(0) as i32 + delta).rem_euclid(LANGS.len() as i32) as usize;
                    d.settings.language = LANGS[v].to_string();
                    self.save_mode();
                    self.sfx(SfxKind::Move);
                    self.say(LANGS[v]);
                }
            }
            SettingAct::Region => {
                if let Some(d) = &mut self.data {
                    let v = (REGIONS.iter().position(|x| *x == d.settings.region).unwrap_or(0) as i32 + delta).rem_euclid(REGIONS.len() as i32) as usize;
                    d.settings.region = REGIONS[v].to_string();
                    self.save_mode();
                    self.sfx(SfxKind::Move);
                    self.say(REGIONS[v]);
                }
            }
            SettingAct::Aspect => {
                if let Some(d) = &mut self.data {
                    let cur = if d.settings.aspect.starts_with("4:3") { 1 } else { 0 };
                    let v = (cur as i32 + delta).rem_euclid(ASPECTS.len() as i32) as usize;
                    d.settings.aspect = ASPECTS[v].to_string();
                    self.save_mode();
                    self.sfx(SfxKind::Move);
                    self.say(ASPECTS[v]);
                }
            }
            SettingAct::TogglePlugins => {
                self.cfg.plugins_enabled = !self.cfg.plugins_enabled;
                self.cfg.save(&self.root);
                self.sfx(SfxKind::Move);
                if self.cfg.plugins_enabled {
                    let n = load_plugins(&self.root).len();
                    let dir = self.root.join("plugins");
                    let _ = fs::create_dir_all(&dir);
                    if n == 0 {
                        self.say("Plugins are now on. No plugins found. Put plugin JSON files in the plugins folder.");
                    } else {
                        self.say(&format!("Plugins are now on. {} plugin games loaded. They show in the eShop under cwinsole Games.", n));
                    }
                } else {
                    self.say("Plugins are now off.");
                }
            }
            _ => {}
        }
    }

    fn open_wizard(&mut self) {
        let s = self.data.as_ref().map(|d| d.settings.clone()).unwrap_or_default();
        let steam = self.steam_found();
        let epic = self.legendary_exe().is_some();
        self.screen = Screen::ShopWizard {
            step: 0,
            use_steam: if s.eshop_setup_done { s.use_steam } else { steam },
            use_epic: if s.eshop_setup_done { s.use_epic } else { epic },
            use_itch: if s.eshop_setup_done { s.use_itch } else { true },
            use_manual: if s.eshop_setup_done { s.use_manual } else { true },
        };
        self.say(&format!("{} setup. Question 1 of 4. Do you have Steam installed? Use Left or Right to choose, then Enter.", self.shop_word()));
    }

    // ---------------- key handling ----------------

    fn handle_key(&mut self, k: Key, shift: bool) {
        if k == Key::PageDown {
            self.skip_track(1);
            return;
        }
        if k == Key::PageUp {
            self.skip_track(-1);
            return;
        }
        // An incoming voice call waits for Y (answer) or N (decline).
        if let Some((id, from)) = self.incoming_call.clone() {
            if k == Key::Y {
                self.incoming_call = None;
                self.sfx(SfxKind::Select);
                self.say(&format!("Answering {}.", from));
                self.screen = Screen::VoiceCall { friend: from.clone(), status: "Connecting...".into() };
                if let Some((base, token)) = self.cloud_signed_in() {
                    let tx = self.tx.clone();
                    let (cid, cfrom) = (id.clone(), from.clone());
                    std::thread::spawn(move || {
                        match cloud::voice_answer(&base, &token, &cid, true) {
                            Ok(()) => {
                                let _ = tx.send(BgMsg::VoiceAccepted(cid, cfrom));
                            }
                            Err(e) => {
                                let _ = tx.send(BgMsg::VoiceEvent(format!("CALL_ENDED:Could not answer. {}", e)));
                            }
                        }
                    });
                }
                return;
            } else if k == Key::N {
                self.incoming_call = None;
                if let Some((base, token)) = self.cloud_signed_in() {
                    let cid = id.clone();
                    std::thread::spawn(move || {
                        let _ = cloud::voice_answer(&base, &token, &cid, false);
                    });
                }
                self.say("Call declined.");
                return;
            }
        }
        let sc = std::mem::replace(&mut self.screen, Screen::Choose { sel: 0 });
        self.sfx_ctx = sfx_ctx_for(&sc);
        match sc {
            Screen::Choose { sel } => {
                let mut sel = sel;
                let labels = ["Nintendo 3DS mode", "Nintendo Wii mode", "Nintendo Wii U mode", "Sony PlayStation mode", "Reset data"];
                match k {
                    Key::Up | Key::Left => {
                        sel = (sel + 4) % 5;
                        self.sfx(SfxKind::Move);
                        self.say(labels[sel]);
                        self.screen = Screen::Choose { sel };
                    }
                    Key::Down | Key::Right => {
                        sel = (sel + 1) % 5;
                        self.sfx(SfxKind::Move);
                        self.say(labels[sel]);
                        self.screen = Screen::Choose { sel };
                    }
                    Key::Enter => {
                        self.sfx(SfxKind::Select);
                        if sel < 4 {
                            self.start_mode(Mode::ALL[sel]);
                        } else {
                            self.say("Reset data. Choose 3DS, Wii, Wii U, PlayStation, all data, or back.");
                            self.screen = Screen::Reset { sel: 0 };
                        }
                    }
                    _ => self.screen = Screen::Choose { sel },
                }
            }
            Screen::Reset { sel } => {
                let mut sel = sel;
                let labels = [
                    "Reset Nintendo 3DS data",
                    "Reset Nintendo Wii data",
                    "Reset Nintendo Wii U data",
                    "Reset Sony PlayStation data",
                    "Reset all data",
                    "Back",
                ];
                match k {
                    Key::Up | Key::Left => {
                        sel = (sel + 5) % 6;
                        self.sfx(SfxKind::Move);
                        self.say(labels[sel]);
                        self.screen = Screen::Reset { sel };
                    }
                    Key::Down | Key::Right => {
                        sel = (sel + 1) % 6;
                        self.sfx(SfxKind::Move);
                        self.say(labels[sel]);
                        self.screen = Screen::Reset { sel };
                    }
                    Key::Enter => {
                        self.sfx(SfxKind::Select);
                        match sel {
                            0..=3 => {
                                let m = Mode::ALL[sel];
                                self.screen = Screen::Confirm {
                                    msg: format!("Reset all data for {}?", m.title()),
                                    action: ConfirmAct::ResetMode(m),
                                    yes: false,
                                };
                                self.say("Are you sure? Left or Right to choose, Enter to confirm.");
                            }
                            4 => {
                                self.screen = Screen::Confirm {
                                    msg: "Reset all cwinsole data?".into(),
                                    action: ConfirmAct::ResetAll,
                                    yes: false,
                                };
                                self.say("Are you sure? Left or Right to choose, Enter to confirm.");
                            }
                            _ => {
                                self.say("Nintendo 3DS mode");
                                self.screen = Screen::Reset { sel: 0 };
                                return;
                            }
                        }
                    }
                    Key::Backspace | Key::Escape => {
                        self.sfx(SfxKind::Back);
                        self.say("Nintendo 3DS mode");
                        self.screen = Screen::Choose { sel: 0 };
                    }
                    _ => self.screen = Screen::Reset { sel },
                }
                if let Screen::Reset { sel: s } = self.screen {
                    let _ = s;
                }
            }
            Screen::Home { sel } => {
                let items = self.home_items();
                let len = items.len();
                if len == 0 {
                    self.screen = Screen::Home { sel: 0 };
                    return;
                }
                let mut sel = sel.min(len - 1);
                let cols = ui::home_cols(self.mode.unwrap_or(Mode::ThreeDs));
                let mut moved = false;
                match k {
                    // Left and Right stay inside the current row: they never jump to another row.
                    Key::Left => {
                        if sel % cols != 0 {
                            sel -= 1;
                            moved = true;
                        }
                    }
                    Key::Right => {
                        if sel % cols != cols - 1 && sel + 1 < len {
                            sel += 1;
                            moved = true;
                        }
                    }
                    Key::Up => {
                        if sel >= cols {
                            sel -= cols;
                            moved = true;
                        }
                    }
                    Key::Down => {
                        if sel + cols < len {
                            sel += cols;
                            moved = true;
                        }
                    }
                    _ => {}
                }
                if moved {
                    self.sfx(SfxKind::Move);
                    let s = format!("{}. {}", items[sel].title, items[sel].desc);
                    self.say(&s);
                    self.screen = Screen::Home { sel };
                    return;
                }
                match k {
                    Key::Enter => {
                        let app = items[sel].app;
                        if self.mode == Some(Mode::Wii) && !self.skip_channel_launch {
                            self.sfx(SfxKind::Select);
                            let t = items[sel].title.clone();
                            let d = items[sel].desc.clone();
                            self.channel_track = self.banner_music_for(&t);
                            self.say(&format!("{} channel. {}. Press Enter to start, or Backspace to cancel.", t, d));
                            self.screen = Screen::ChannelLaunch { sel, button: 0 };
                            return;
                        }
                        self.skip_channel_launch = false;
                        self.sfx_home_open(app);
                        let title = items[sel].title.clone();
                        let desc = items[sel].desc.clone();
                        match app {
                            HomeApp::EShop => {
                                let done = self.data.as_ref().map(|d| d.settings.eshop_setup_done).unwrap_or(false);
                                if done {
                                    self.say(&format!("{}. {}", self.shop_word(), self.shop_summary()));
                                    self.screen = Screen::Shop { sel: 0 };
                                } else {
                                    self.open_wizard();
                                }
                            }
                            HomeApp::Weather => {
                                self.say("Weather. Loading forecast for your city.");
                                self.screen = Screen::Weather { info: None, error: String::new(), loading: true };
                                self.refresh_weather();
                            }
                            HomeApp::MiiMaker => {
                                let name = self
                                    .data
                                    .as_ref()
                                    .map(|d| d.settings.player_name.clone())
                                    .unwrap_or_else(|| "Player".into());
                                let mii_name = if self.mode == Some(Mode::Ps1) { "Character Maker" } else { "Mii Maker" };
                                self.say(&format!("{}. Up and Down choose an item. Left and Right change it. Type letters for the name. Enter saves or sends.", mii_name));
                                self.screen = Screen::Mii {
                                    name,
                                    field: 0,
                                    skin: 0,
                                    hair: 0,
                                    hair_color: 0,
                                    eye: 0,
                                    shirt: 2,
                                    msg: String::new(),
                                };
                            }
                            HomeApp::Profiles => {
                                let selp = self
                                    .data
                                    .as_ref()
                                    .map(|d| d.profiles.iter().position(|p| p.id == d.current_profile).unwrap_or(0))
                                    .unwrap_or(0);
                                self.screen = Screen::Profiles { sel: selp };
                                self.announce_profiles(selp);
                            }
                            HomeApp::ActivityLog => {
                                let n = self.data.as_ref().map(|d| d.stats.len()).unwrap_or(0);
                                self.say(&format!("Activity Log. {} games recorded. Up and Down to read. Enter on Clear, or Backspace to go back to home.", n));
                                self.screen = Screen::ActivityLog { sel: 0 };
                            }
                            HomeApp::Notifications => {
                                let n = self.data.as_ref().map(|d| d.notifications.len()).unwrap_or(0);
                                self.say(&format!("Notifications. {} messages. Up and Down to read. Enter on Clear messages, or Backspace to go back to home.", n));
                                self.screen = Screen::Notifications { sel: 0 };
                            }
                            HomeApp::Chat => {
                                let signed = self.cloud_signed_in().is_some();
                                let msg = if signed {
                                    "Everyone Chat. Type a message and press Enter to send. R refreshes. Escape goes home."
                                } else {
                                    "Everyone Chat. You can read messages. Sign in to cwinsole Network in Settings to send messages. R refreshes. Escape goes home."
                                };
                                self.say(msg);
                                self.cloud_busy = false;
                                self.screen = Screen::Chat { input: String::new(), loading: false, err: String::new() };
                                self.refresh_chat();
                            }
                            HomeApp::Friends => {
                                self.friends.clear();
                                let signed = self.cloud_signed_in().is_some();
                                self.say(if signed { "Friends. Loading your friends list." } else { "Friends. Sign in to cwinsole Network in Settings to use friends." });
                                self.screen = Screen::Friends { sel: 0, loading: signed, err: String::new() };
                                if signed {
                                    self.cloud_busy = false;
                                    self.refresh_friends();
                                }
                            }
                            HomeApp::Settings => {
                                let set_name = if self.mode == Some(Mode::Ps1) { "Console Settings" } else { "Settings" };
                                self.say(&format!("{}. Choose a category.", set_name));
                                self.screen = Screen::Settings { cat: 0, sel: 0 };
                            }
                            HomeApp::Downloads => {
                                self.say(&format!("Downloads. {} items.", self.downloads.len()));
                                self.screen = Screen::Downloads { sel: 0 };
                            }
                            HomeApp::YouTube => {
                                self.say("YouTube. Choose Search YouTube, Favorites, History or Back. Up and Down to choose, Enter to open.");
                                self.screen = Screen::YtHome { sel: 0 };
                            }
                            HomeApp::Game(i) => {
                                self.say(&format!("{}. {}", title, desc));
                                self.screen = Screen::Home { sel };
                                self.launch_game(i);
                            }
                        }
                    }
                    Key::Backspace | Key::Escape => {
                        self.sfx(SfxKind::Back);
                        self.stop_to_chooser(mode_pos(self.mode.unwrap_or(Mode::ThreeDs)));
                        self.say("Choose mode. Use Up and Down, then press Enter.");
                    }
                    _ => self.screen = Screen::Home { sel },
                }
            }
            Screen::Setup { mut step, mut lang, mut region, mut aspect, mut name, mut account_id, mut acct, mut email, mut pass, mut user, mut amode, mut afield, mut abusy, mut pin, mut pin2, mut net, mut err } => {
                let mode = self.mode.unwrap_or(Mode::ThreeDs);
                let steps = setup_steps(mode);
                let total = steps.len();
                step = step.min(total - 1);
                let cur = steps[step];
                let mut stay = false;
                match k {
                    Key::Up | Key::Down => {
                        if cur == SetupStep::AccountForm && acct == 1 && !abusy {
                            afield = if k == Key::Up {
                                (afield + AUTH_FOCUS_COUNT - 1) % AUTH_FOCUS_COUNT
                            } else {
                                (afield + 1) % AUTH_FOCUS_COUNT
                            };
                            self.sfx(SfxKind::Move);
                            self.say(auth_focus_label(afield));
                        }
                        stay = true;
                    }
                    Key::Left | Key::Right => {
                        let d: i32 = if k == Key::Left { -1 } else { 1 };
                        match cur {
                            SetupStep::Language => {
                                lang = (lang as i32 + d).rem_euclid(LANGS.len() as i32) as usize;
                                self.sfx(SfxKind::Move);
                                self.say(LANGS[lang]);
                            }
                            SetupStep::Region => {
                                region = (region as i32 + d).rem_euclid(REGIONS.len() as i32) as usize;
                                self.sfx(SfxKind::Move);
                                self.say(REGIONS[region]);
                            }
                            SetupStep::Aspect => {
                                aspect = (aspect as i32 + d).rem_euclid(ASPECTS.len() as i32) as usize;
                                self.sfx(SfxKind::Move);
                                self.say(ASPECTS[aspect]);
                            }
                            SetupStep::AccountType => {
                                acct = 1 - acct;
                                self.sfx(SfxKind::Move);
                                self.say(if acct == 0 { "Local profile only" } else { "Create or sign in to cwinsole Network" });
                            }
                            _ => {}
                        }
                        stay = true;
                    }
                    Key::Enter => {
                        self.sfx(SfxKind::Select);
                        match cur {
                            SetupStep::ProfileName => {
                                if name.trim().is_empty() {
                                    err = "Type a name first.".into();
                                    self.say(&err);
                                    stay = true;
                                }
                            }
                            SetupStep::AccountId => {
                                let clean: String = account_id.trim().chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-').collect();
                                if clean.is_empty() {
                                    err = "Type a cwinsole ID first.".into();
                                    self.say(&err);
                                    stay = true;
                                } else {
                                    account_id = clean;
                                }
                            }
                            SetupStep::AccountForm => {
                                if acct == 1 && !abusy {
                                    if afield < AUTH_FIELDS {
                                        // Enter on a field moves to the next field, then to the buttons.
                                        afield = if afield == 0 {
                                            1
                                        } else if afield == 1 {
                                            2
                                        } else if user.trim().is_empty() {
                                            AUTH_SIGN_IN
                                        } else {
                                            AUTH_CREATE
                                        };
                                        err.clear();
                                        self.say(auth_focus_label(afield));
                                        stay = true;
                                    } else {
                                        let create = afield == AUTH_CREATE;
                                        let e = email.trim().to_string();
                                        if e.is_empty() || !e.contains('@') || !e.contains('.') {
                                            err = "Type a valid email first.".into();
                                            self.say(&err);
                                            stay = true;
                                        } else if pass.len() < 6 {
                                            err = "The password needs at least 6 characters.".into();
                                            self.say(&err);
                                            stay = true;
                                        } else if create && user.trim().len() < 2 {
                                            err = "Type a user name of at least 2 letters.".into();
                                            self.say(&err);
                                            stay = true;
                                        } else {
                                            let base = self.cfg.cloud_url.clone();
                                            if base.trim().is_empty() {
                                                err = "No cloud server URL is set. Set Cloud server URL in Settings, Profile and Network ID.".into();
                                                self.say(&err);
                                                stay = true;
                                            } else {
                                                abusy = true;
                                                err.clear();
                                                let m_mode: u8 = if create { 1 } else { 0 };
                                                amode = m_mode;
                                                let tx = self.tx.clone();
                                                let pw = pass.clone();
                                                let un = user.trim().to_string();
                                                self.say(if create { "Creating your account." } else { "Signing in." });
                                                std::thread::spawn(move || {
                                                    let r = if m_mode == 0 {
                                                        cloud::login(&base, &e, &pw)
                                                    } else {
                                                        cloud::register(&base, &e, &pw, &un)
                                                    };
                                                    let _ = tx.send(BgMsg::Cloud(CloudEvent::Auth { mode: m_mode, result: r }));
                                                });
                                                stay = true;
                                            }
                                        }
                                    }
                                }
                            }
                            SetupStep::Pin => {
                                if !pin.is_empty() && pin.len() != 4 {
                                    err = "Type 4 digits for the PIN, or press Enter to skip.".into();
                                    self.say(&err);
                                    stay = true;
                                } else {
                                    pin2.clear();
                                    err.clear();
                                }
                            }
                            SetupStep::PinConfirm => {
                                if !pin.is_empty() && pin2 != pin {
                                    err = "The PINs do not match. Type the PIN again.".into();
                                    self.say(&err);
                                    pin2.clear();
                                    stay = true;
                                }
                            }
                            SetupStep::Internet => {
                                if net == 1 {
                                    stay = true;
                                } else if net == 0 {
                                    net = 1;
                                    self.say("Testing your Internet connection.");
                                    self.start_net_test();
                                    stay = true;
                                }
                            }
                            SetupStep::Complete => {
                                let pid = {
                                    let d = self.data.as_ref();
                                    let mut n = d.map(|x| x.profiles.len()).unwrap_or(0) + 1;
                                    while d.map(|x| x.profiles.iter().any(|p| p.id == format!("p{}", n))).unwrap_or(false) {
                                        n += 1;
                                    }
                                    format!("p{}", n)
                                };
                                let color = self.data.as_ref().map(|d| d.profiles.len() as u8 % ui::PROFILE_COLORS.len() as u8).unwrap_or(0);
                                let prof = Profile {
                                    id: pid.clone(),
                                    name: name.trim().to_string(),
                                    account_id: account_id.trim().to_string(),
                                    color,
                                    created: chrono::Local::now().format("%Y-%m-%d").to_string(),
                                    pin: pin.clone(),
                                    ..Default::default()
                                };
                                let pname = prof.name.clone();
                                let paid = prof.account_id.clone();
                                if let Some(d) = &mut self.data {
                                    d.profiles.push(prof);
                                    d.current_profile = pid;
                                    d.settings.setup_done = true;
                                    d.settings.language = LANGS[lang % LANGS.len()].to_string();
                                    d.settings.region = REGIONS[region % REGIONS.len()].to_string();
                                    d.settings.aspect = ASPECTS[aspect % ASPECTS.len()].to_string();
                                    d.settings.internet_ok = net == 2;
                                    d.settings.player_name = pname.clone();
                                    if acct == 1 && !email.trim().is_empty() {
                                        d.settings.cloud_email = email.trim().to_string();
                                    }
                                    d.notify(format!("Welcome, {}! Your cwinsole ID is {}.", pname, paid));
                                }
                                self.save_mode();
                                self.screen = Screen::Home { sel: 0 };
                                self.sfx(SfxKind::Notify);
                                self.unlock_achievement("setup", "Console ready");
                                let done = format!("Setup complete. Welcome, {}. You are now using your profile, cwinsole ID {}.", pname, paid);
                                self.say(&done);
                                self.announce_home(0);
                                return;
                            }
                            _ => {}
                        }
                    }
                    Key::R => {
                        if cur == SetupStep::Internet && net != 1 {
                            net = 1;
                            self.say("Testing your Internet connection.");
                            self.start_net_test();
                        }
                        // No other key advances a setup step: only Enter continues.
                        stay = true;
                    }
                    Key::Backspace => {
                        err.clear();
                        match cur {
                            SetupStep::ProfileName if !name.is_empty() => {
                                name.pop();
                                stay = true;
                            }
                            SetupStep::AccountId if !account_id.is_empty() => {
                                account_id.pop();
                                stay = true;
                            }
                            SetupStep::AccountForm if acct == 1 => {
                                if abusy {
                                    stay = true;
                                } else {
                                    if afield >= AUTH_FIELDS {
                                        afield = 2;
                                    } else {
                                        let target = match afield {
                                            0 => &mut email,
                                            1 => &mut pass,
                                            _ => &mut user,
                                        };
                                        if !target.is_empty() {
                                            target.pop();
                                        } else if afield > 0 {
                                            afield -= 1;
                                        }
                                    }
                                    stay = true;
                                }
                            }
                            SetupStep::Pin if !pin.is_empty() => {
                                pin.pop();
                                stay = true;
                            }
                            SetupStep::PinConfirm if !pin2.is_empty() => {
                                pin2.pop();
                                stay = true;
                            }
                            _ => {
                                if step > 0 {
                                    self.sfx(SfxKind::Back);
                                    step -= 1;
                                    if acct == 0 {
                                        while step > 0 && steps[step] == SetupStep::AccountForm {
                                            step -= 1;
                                        }
                                    }
                                    if steps[step] == SetupStep::Internet {
                                        net = 0;
                                    }
                                    if steps[step] == SetupStep::Pin {
                                        pin2.clear();
                                    }
                                    stay = true;
                                } else {
                                    self.sfx(SfxKind::Back);
                                    self.stop_to_chooser(mode_pos(mode));
                                    self.say("Choose mode. Use Up and Down, then press Enter.");
                                    return;
                                }
                            }
                        }
                    }
                    Key::Escape => {
                        self.sfx(SfxKind::Back);
                        self.stop_to_chooser(mode_pos(mode));
                        self.say("Choose mode. Use Up and Down, then press Enter.");
                        return;
                    }
                    _ => {
                        if let Some(ch) = key_char(k, shift) {
                            match cur {
                                SetupStep::ProfileName => {
                                    if name.len() < 16 {
                                        name.push(ch);
                                    }
                                    stay = true;
                                }
                                SetupStep::AccountId => {
                                    if (ch.is_ascii_alphanumeric() || ch == '_' || ch == '-') && account_id.len() < 16 {
                                        account_id.push(ch.to_ascii_lowercase());
                                    }
                                    stay = true;
                                }
                                SetupStep::AccountForm if acct == 1 => {
                                    if !abusy {
                                        match afield {
                                            0 if (ch.is_ascii_alphanumeric() || "@._+-".contains(ch)) && email.len() < 60 => email.push(ch),
                                            1 if pass.len() < 40 => pass.push(ch),
                                            2 if (ch.is_ascii_alphanumeric() || ch == '_') && user.len() < 16 => user.push(ch),
                                            _ => {}
                                        }
                                        stay = true;
                                    }
                                }
                                SetupStep::Pin => {
                                    if ch.is_ascii_digit() && pin.len() < 4 {
                                        pin.push(ch);
                                    }
                                    stay = true;
                                }
                                SetupStep::PinConfirm => {
                                    if ch.is_ascii_digit() && pin2.len() < 4 {
                                        pin2.push(ch);
                                    }
                                    stay = true;
                                }
                                _ => {}
                            }
                        }
                        // Unhandled keys do nothing. They must never skip a setup step.
                        stay = true;
                    }
                }
                if stay {
                    self.screen = Screen::Setup { step, lang, region, aspect, name, account_id, acct, email, pass, user, amode, afield, abusy, pin, pin2, net, err };
                    return;
                }
                step += 1;
                if acct == 0 {
                    while step < total - 1 && steps[step] == SetupStep::AccountForm {
                        step += 1;
                    }
                }
                err.clear();
                if steps[step.min(total - 1)] == SetupStep::AccountForm {
                    afield = 0;
                    abusy = false;
                }
                let msg = self.setup_say(mode, step, lang, region, aspect, &name, &account_id, acct, &email, &pass, &pin, &pin2, net);
                self.say(&msg);
                if steps[step.min(total - 1)] == SetupStep::Internet && net == 0 {
                    net = 1;
                    self.start_net_test();
                    self.screen = Screen::Setup { step, lang, region, aspect, name, account_id, acct, email, pass, user, amode, afield, abusy, pin, pin2, net, err };
                    return;
                }
                self.screen = Screen::Setup { step, lang, region, aspect, name, account_id, acct, email, pass, user, amode, afield, abusy, pin, pin2, net, err };
            }
            Screen::Profiles { sel } => {
                let profiles = match &self.data {
                    Some(d) => d.profiles.clone(),
                    None => {
                        self.screen = Screen::Home { sel: 0 };
                        return;
                    }
                };
                let len = profiles.len() + 5;
                let mut sel = sel.min(len - 1);
                match k {
                    Key::Up => {
                        sel = (sel + len - 1) % len;
                        self.sfx(SfxKind::Move);
                        self.announce_profiles(sel);
                        self.screen = Screen::Profiles { sel };
                    }
                    Key::Down => {
                        sel = (sel + 1) % len;
                        self.sfx(SfxKind::Move);
                        self.announce_profiles(sel);
                        self.screen = Screen::Profiles { sel };
                    }
                    Key::Enter => {
                        self.sfx(SfxKind::Select);
                        if sel < profiles.len() {
                            let p = &profiles[sel];
                            let (pid, pname) = (p.id.clone(), p.name.clone());
                            if let Some(d) = &mut self.data {
                                d.current_profile = pid.clone();
                                d.settings.player_name = pname.clone();
                            }
                            self.save_mode();
                            self.say(&format!("Now using {}. {} home menu.", pname, self.mode.map(|m| m.title()).unwrap_or_default()));
                            self.screen = Screen::Home { sel: 0 };
                            self.announce_home(0);
                        } else if sel == profiles.len() {
                            let curp = self.data.as_ref().and_then(|d| d.current()).cloned();
                            match curp {
                                Some(p) => {
                                    let edit = EditProfile::from_profile(&p);
                                    self.say("Edit profile. Up and Down choose a field. Left and Right change it. Type for name and ID. Enter on Save to keep it.");
                                    self.screen = Screen::ProfileEdit { edit, field: 0, is_new: false, err: String::new() };
                                }
                                None => {
                                    self.say("There is no profile to edit. Create a profile first.");
                                    self.screen = Screen::Profiles { sel };
                                }
                            }
                        } else if sel == profiles.len() + 1 {
                            let n = profiles.len();
                            let edit = EditProfile {
                                id: String::new(),
                                name: String::new(),
                                account_id: String::new(),
                                color: (n as u8) % (ui::PROFILE_COLORS.len() as u8),
                                skin: 0, hair: 0, hair_color: 0, eye: 0, shirt: 2,
                            };
                            self.say("Create a new profile. Type the name, press Down, type the cwinsole ID, then choose colors and Save.");
                            self.screen = Screen::ProfileEdit { edit, field: 0, is_new: true, err: String::new() };
                        } else if sel == profiles.len() + 2 {
                            if profiles.is_empty() {
                                self.say("There is no profile to delete.");
                                self.screen = Screen::Profiles { sel };
                            } else {
                                self.say("Delete a profile. Choose the profile to delete. This cannot be undone.");
                                self.screen = Screen::ProfileDelete { sel: 0 };
                            }
                        } else if sel == profiles.len() + 3 {
                            self.friends.clear();
                            let signed = self.cloud_signed_in().is_some();
                            self.say(if signed { "Friends. Loading your friends list." } else { "Friends. Sign in to cwinsole Network in Settings to use friends." });
                            self.screen = Screen::Friends { sel: 0, loading: signed, err: String::new() };
                            if signed {
                                self.cloud_busy = false;
                                self.refresh_friends();
                            }
                        } else {
                            self.sfx(SfxKind::Back);
                            self.screen = Screen::Home { sel: 0 };
                            self.announce_home(0);
                        }
                    }
                    Key::Backspace | Key::Escape => {
                        self.sfx(SfxKind::Back);
                        self.screen = Screen::Home { sel: 0 };
                        self.announce_home(0);
                    }
                    _ => self.screen = Screen::Profiles { sel },
                }
            }
            Screen::ProfileEdit { mut edit, mut field, is_new, mut err } => {
                let max_field = 9;
                let mut go_back = false;
                let mut saved = false;
                match k {
                    Key::Up => {
                        field = (field + max_field) % (max_field + 1);
                        self.sfx(SfxKind::Move);
                        self.say(&profile_field_say(&edit, field));
                    }
                    Key::Down => {
                        field = (field + 1) % (max_field + 1);
                        self.sfx(SfxKind::Move);
                        self.say(&profile_field_say(&edit, field));
                    }
                    Key::Left | Key::Right => {
                        let d: i32 = if k == Key::Left { -1 } else { 1 };
                        match field {
                            2 => edit.color = (edit.color as i32 + d).rem_euclid(ui::PROFILE_COLORS.len() as i32) as u8,
                            3 => edit.skin = (edit.skin as i32 + d).rem_euclid(6) as u8,
                            4 => edit.hair = (edit.hair as i32 + d).rem_euclid(5) as u8,
                            5 => edit.hair_color = (edit.hair_color as i32 + d).rem_euclid(8) as u8,
                            6 => edit.eye = (edit.eye as i32 + d).rem_euclid(6) as u8,
                            7 => edit.shirt = (edit.shirt as i32 + d).rem_euclid(10) as u8,
                            _ => {}
                        }
                        self.sfx(SfxKind::Move);
                        self.say(&profile_field_say(&edit, field));
                    }
                    Key::Enter => {
                        self.sfx(SfxKind::Select);
                        match field {
                            8 => {
                                let nm = edit.name.trim().to_string();
                                let aid: String = edit.account_id.trim().chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-').collect();
                                let dup = self.data.as_ref().map(|d| d.profiles.iter().any(|p| p.id != edit.id && p.account_id.eq_ignore_ascii_case(&aid))).unwrap_or(false);
                                if nm.is_empty() {
                                    err = "Type a profile name first.".into();
                                    self.say(&err);
                                } else if aid.is_empty() {
                                    err = "Type a cwinsole ID first.".into();
                                    self.say(&err);
                                } else if dup {
                                    err = "That cwinsole ID is already used. Choose another one.".into();
                                    self.say(&err);
                                } else {
                                    edit.name = nm.clone();
                                    edit.account_id = aid;
                                    if is_new {
                                        let pid = {
                                            let d = self.data.as_ref();
                                            let mut n = d.map(|x| x.profiles.len()).unwrap_or(0) + 1;
                                            while d.map(|x| x.profiles.iter().any(|p| p.id == format!("p{}", n))).unwrap_or(false) {
                                                n += 1;
                                            }
                                            format!("p{}", n)
                                        };
                                        edit.id = pid.clone();
                                        let prof = edit.to_profile(chrono::Local::now().format("%Y-%m-%d").to_string());
                                        if let Some(d) = &mut self.data {
                                            d.profiles.push(prof);
                                            d.current_profile = pid;
                                            d.settings.player_name = nm.clone();
                                            d.notify(format!("Profile {} created. cwinsole ID: {}.", nm, edit.account_id));
                                        }
                                        self.save_mode();
                                        self.sfx(SfxKind::Notify);
                                        self.say(&format!("Profile {} created and selected. cwinsole ID {}.", nm, edit.account_id));
                                    } else {
                                        let edit2 = edit.clone();
                                        if let Some(d) = &mut self.data {
                                            if let Some(p) = d.profile_mut(&edit2.id) {
                                                p.name = edit2.name.clone();
                                                p.account_id = edit2.account_id.clone();
                                                p.color = edit2.color;
                                                p.skin = edit2.skin;
                                                p.hair = edit2.hair;
                                                p.hair_color = edit2.hair_color;
                                                p.eye = edit2.eye;
                                                p.shirt = edit2.shirt;
                                            }
                                            if d.current_profile == edit2.id {
                                                d.settings.player_name = nm.clone();
                                            }
                                        }
                                        self.save_mode();
                                        self.sfx(SfxKind::Notify);
                                        self.say(&format!("Profile {} saved.", nm));
                                    }
                                    saved = true;
                                }
                            }
                            9 => go_back = true,
                            _ => {
                                field += 1;
                                self.say(&profile_field_say(&edit, field));
                            }
                        }
                    }
                    Key::Backspace => {
                        let target = match field {
                            0 => Some(&mut edit.name),
                            1 => Some(&mut edit.account_id),
                            _ => None,
                        };
                        if let Some(t) = target {
                            if !t.is_empty() {
                                t.pop();
                            } else if field == 1 {
                                field = 0;
                            } else {
                                go_back = true;
                            }
                        } else {
                            go_back = true;
                        }
                    }
                    Key::Escape => go_back = true,
                    _ => {
                        if let Some(ch) = key_char(k, shift) {
                            if field == 0 && edit.name.len() < 16 {
                                edit.name.push(ch);
                            } else if field == 1 && edit.account_id.len() < 16 && (ch.is_ascii_alphanumeric() || ch == '_' || ch == '-') {
                                edit.account_id.push(ch.to_ascii_lowercase());
                            }
                        }
                    }
                }
                if saved {
                    let selp = self.data.as_ref().map(|d| d.profiles.iter().position(|p| p.id == d.current_profile).unwrap_or(0)).unwrap_or(0);
                    self.screen = Screen::Profiles { sel: selp };
                } else if go_back {
                    self.sfx(SfxKind::Back);
                    let selp = self.data.as_ref().map(|d| d.profiles.iter().position(|p| p.id == d.current_profile).unwrap_or(0)).unwrap_or(0);
                    self.screen = Screen::Profiles { sel: selp };
                } else {
                    self.screen = Screen::ProfileEdit { edit, field, is_new, err };
                }
            }
            Screen::ProfileDelete { sel } => {
                let Some(d) = &self.data else { self.screen = Screen::Profiles { sel: 0 }; return };
                let profiles = d.profiles.clone();
                let len = profiles.len() + 1;
                let mut sel = sel.min(len - 1);
                match k {
                    Key::Up => {
                        sel = (sel + len - 1) % len;
                        self.sfx(SfxKind::Move);
                        self.say(if sel < profiles.len() { &profiles[sel].name } else { "Back" });
                        self.screen = Screen::ProfileDelete { sel };
                    }
                    Key::Down => {
                        sel = (sel + 1) % len;
                        self.sfx(SfxKind::Move);
                        self.say(if sel < profiles.len() { &profiles[sel].name } else { "Back" });
                        self.screen = Screen::ProfileDelete { sel };
                    }
                    Key::Enter => {
                        self.sfx(SfxKind::Select);
                        if sel < profiles.len() {
                            let p = &profiles[sel];
                            self.screen = Screen::Confirm {
                                msg: format!("Delete profile {} (cwinsole ID {})? This cannot be undone.", p.name, p.account_id),
                                action: ConfirmAct::DeleteProfile(p.id.clone()),
                                yes: false,
                            };
                            self.say("Are you sure? Left or Right to choose, Enter to confirm.");
                        } else {
                            self.sfx(SfxKind::Back);
                            self.screen = Screen::Profiles { sel: 0 };
                        }
                    }
                    Key::Backspace | Key::Escape => {
                        self.sfx(SfxKind::Back);
                        self.screen = Screen::Profiles { sel: 0 };
                    }
                    _ => self.screen = Screen::ProfileDelete { sel },
                }
            }
            Screen::ActivityLog { sel } => {
                let n = self.data.as_ref().map(|d| d.stats.len()).unwrap_or(0);
                let len = n + 2;
                let mut sel = sel.min(len - 1);
                match k {
                    Key::Up => {
                        sel = (sel + len - 1) % len;
                        self.sfx(SfxKind::Move);
                        self.say(&self.stat_say(sel));
                        self.screen = Screen::ActivityLog { sel };
                    }
                    Key::Down => {
                        sel = (sel + 1) % len;
                        self.sfx(SfxKind::Move);
                        self.say(&self.stat_say(sel));
                        self.screen = Screen::ActivityLog { sel };
                    }
                    Key::Enter => {
                        if sel == n && n > 0 {
                            self.screen = Screen::Confirm { msg: "Clear the Activity Log? All launch counts and last played times are deleted.".into(), action: ConfirmAct::ClearStats, yes: false };
                            self.say("Are you sure? Left or Right to choose, Enter to confirm.");
                        } else {
                            self.sfx(SfxKind::Back);
                            self.screen = Screen::Home { sel: 0 };
                            self.announce_home(0);
                        }
                    }
                    Key::Backspace | Key::Escape => {
                        self.sfx(SfxKind::Back);
                        self.screen = Screen::Home { sel: 0 };
                        self.announce_home(0);
                    }
                    _ => self.screen = Screen::ActivityLog { sel },
                }
            }
            Screen::Notifications { sel } => {
                let n = self.data.as_ref().map(|d| d.notifications.len()).unwrap_or(0);
                let len = n + 2;
                let mut sel = sel.min(len - 1);
                match k {
                    Key::Up => {
                        sel = (sel + len - 1) % len;
                        self.sfx(SfxKind::Move);
                        self.say(&self.notification_say(sel));
                        self.screen = Screen::Notifications { sel };
                    }
                    Key::Down => {
                        sel = (sel + 1) % len;
                        self.sfx(SfxKind::Move);
                        self.say(&self.notification_say(sel));
                        self.screen = Screen::Notifications { sel };
                    }
                    Key::Enter => {
                        if sel == n && n > 0 {
                            self.screen = Screen::Confirm { msg: "Clear all messages? This cannot be undone.".into(), action: ConfirmAct::ClearNotifications, yes: false };
                            self.say("Are you sure? Left or Right to choose, Enter to confirm.");
                        } else {
                            self.sfx(SfxKind::Back);
                            self.screen = Screen::Home { sel: 0 };
                            self.announce_home(0);
                        }
                    }
                    Key::Backspace | Key::Escape => {
                        self.sfx(SfxKind::Back);
                        self.screen = Screen::Home { sel: 0 };
                        self.announce_home(0);
                    }
                    _ => self.screen = Screen::Notifications { sel },
                }
            }
            Screen::ShopWizard { step, use_steam, use_epic, use_itch, use_manual } => {
                let mut step = step;
                let mut a = [use_steam, use_epic, use_itch, use_manual];
                match k {
                    Key::Left | Key::Right => {
                        if step < 4 {
                            a[step] = !a[step];
                            self.sfx(SfxKind::Move);
                            self.say(if a[step] { "Yes" } else { "No" });
                        }
                        self.screen = Screen::ShopWizard { step, use_steam: a[0], use_epic: a[1], use_itch: a[2], use_manual: a[3] };
                    }
                    Key::Enter => {
                        self.sfx(SfxKind::Select);
                        if step < 4 {
                            step += 1;
                            if step == 4 {
                                self.say("Setup complete. Press Enter to save.");
                            } else {
                                self.say(&wizard_question(step));
                            }
                            self.screen = Screen::ShopWizard { step, use_steam: a[0], use_epic: a[1], use_itch: a[2], use_manual: a[3] };
                        } else {
                            if let Some(d) = &mut self.data {
                                d.settings.use_steam = a[0];
                                d.settings.use_epic = a[1];
                                d.settings.use_itch = a[2];
                                d.settings.use_manual = a[3];
                                d.settings.eshop_setup_done = true;
                            }
                            self.save_mode();
                            self.say(&format!("{} setup saved. {} menu.", self.shop_word(), self.shop_word()));
                            self.screen = Screen::Shop { sel: 0 };
                        }
                    }
                    Key::Backspace | Key::Escape => {
                        self.sfx(SfxKind::Back);
                        if step == 0 {
                            self.say("Home menu.");
                            self.screen = Screen::Home { sel: 0 };
                        } else {
                            step -= 1;
                            self.say(&wizard_question(step));
                            self.screen = Screen::ShopWizard { step, use_steam: a[0], use_epic: a[1], use_itch: a[2], use_manual: a[3] };
                        }
                    }
                    _ => self.screen = Screen::ShopWizard { step, use_steam: a[0], use_epic: a[1], use_itch: a[2], use_manual: a[3] },
                }
            }
            Screen::Shop { sel } => {
                let items = self.shop_items();
                let mut sel = sel.min(items.len().saturating_sub(1));
                match k {
                    Key::Up => {
                        sel = (sel + items.len() - 1) % items.len();
                        self.sfx(SfxKind::Move);
                        self.say(&items[sel].0);
                        self.screen = Screen::Shop { sel };
                    }
                    Key::Down => {
                        sel = (sel + 1) % items.len();
                        self.sfx(SfxKind::Move);
                        self.say(&items[sel].0);
                        self.screen = Screen::Shop { sel };
                    }
                    Key::Enter => {
                        self.sfx(SfxKind::Select);
                        match items[sel].1 {
                            ShopAct::SearchSteam => {
                                self.say("Search Steam. Type a game name, then press Enter to search. Press Down to move to the results.");
                                self.screen = Screen::Search { source: "steam".into(), query: String::new(), items: Vec::new(), sel: 0, focus: 0, loading: false, error: String::new() };
                            }
                            ShopAct::SearchEpic => {
                                self.say("Search Epic Games. Type a game name, then press Enter to search. Press Down to move to the results.");
                                self.screen = Screen::Search { source: "epic".into(), query: String::new(), items: Vec::new(), sel: 0, focus: 0, loading: false, error: String::new() };
                            }
                            ShopAct::SearchItch => {
                                self.say("Search itch.io. Type a game name, then press Enter to search. Press Down to move to the results.");
                                self.screen = Screen::Search { source: "itch".into(), query: String::new(), items: Vec::new(), sel: 0, focus: 0, loading: false, error: String::new() };
                            }
                            ShopAct::Popular => {
                                self.say("Popular free games. Up and Down to choose, Enter to install with Steam.");
                                self.screen = Screen::Popular { sel: 0 };
                            }
                            ShopAct::Manual => {
                                self.say("Add a game manually. Type a title, press Down, type the program path, press Down, type a banner image path, then press Enter.");
                                self.screen = Screen::ManualForm { title: String::new(), path: String::new(), banner: String::new(), focus: 0, error: String::new() };
                            }
                            ShopAct::FreeGames => {
                                let list = self.free_games();
                                self.say(&format!(
                                    "cwinsole Games. {} free games. Up and Down to choose, Enter to download and add to the home menu.",
                                    list.len()
                                ));
                                self.screen = Screen::FreeShop { sel: 0 };
                            }
                            ShopAct::PluginStore => {
                                let base = self.cfg.cloud_url.clone();
                                if base.trim().is_empty() {
                                    self.toast_msg("No cloud server URL is set.");
                                    self.say("No cloud server URL is set.");
                                } else {
                                    self.say("Plugin Store. Loading plugins.");
                                    self.screen = Screen::PluginStore { sel: 0, loading: true, err: String::new() };
                                    let tx = self.tx.clone();
                                    std::thread::spawn(move || {
                                        let r = cloud::plugin_store(&base);
                                        let _ = tx.send(BgMsg::PluginStore(r));
                                    });
                                }
                            }
                            ShopAct::Wizard => {
                                self.open_wizard();
                            }
                            ShopAct::Downloads => {
                                self.say(&format!("Downloads. {} items.", self.downloads.len()));
                                self.screen = Screen::Downloads { sel: 0 };
                            }
                            ShopAct::Back => {
                                self.sfx(SfxKind::Back);
                                self.say("Home menu.");
                                self.screen = Screen::Home { sel: 0 };
                                self.announce_home(0);
                            }
                        }
                    }
                    Key::Backspace | Key::Escape => {
                        self.sfx(SfxKind::Back);
                        self.say("Home menu.");
                        self.screen = Screen::Home { sel: 0 };
                        self.announce_home(0);
                    }
                    _ => self.screen = Screen::Shop { sel },
                }
            }
            Screen::FreeShop { sel } => {
                let list = self.free_games();
                if list.is_empty() {
                    self.screen = Screen::Shop { sel: 0 };
                    return;
                }
                let mut sel = sel.min(list.len() - 1);
                let installed = |g: &FreeGame, app: &App| app.data.as_ref().map(|d| d.library.iter().any(|x| x.id == format!("free-{}", g.id) && x.installed)).unwrap_or(false);
                match k {
                    Key::Up => {
                        sel = (sel + list.len() - 1) % list.len();
                        self.sfx(SfxKind::Move);
                        let st = if installed(&list[sel], self) { "Installed." } else { "Free." };
                        self.say(&format!("{} of {}. {}. {} {}", sel + 1, list.len(), list[sel].title, list[sel].desc, st));
                        self.screen = Screen::FreeShop { sel };
                    }
                    Key::Down => {
                        sel = (sel + 1) % list.len();
                        self.sfx(SfxKind::Move);
                        let st = if installed(&list[sel], self) { "Installed." } else { "Free." };
                        self.say(&format!("{} of {}. {} {}. {} {}", sel + 1, list.len(), list[sel].title, list[sel].desc, st, if installed(&list[sel], self) { "Press Enter to play." } else { "Press Enter to download." }));
                        self.screen = Screen::FreeShop { sel };
                    }
                    Key::Enter => {
                        self.sfx(SfxKind::Select);
                        let g = list[sel].clone();
                        let idx = self.data.as_ref().and_then(|d| d.library.iter().position(|x| x.id == format!("free-{}", g.id)));
                        if let Some(i) = idx {
                            let ready = self.data.as_ref().map(|d| d.library.get(i).map(|x| x.installed).unwrap_or(false)).unwrap_or(false);
                            if ready {
                                self.launch_game(i);
                            } else {
                                self.say(&format!("{} is still downloading or not installed. Press Enter to download it again.", g.title));
                                self.start_free_install(&g);
                            }
                        } else {
                            self.start_free_install(&g);
                        }
                        self.screen = Screen::FreeShop { sel };
                    }
                    Key::Backspace | Key::Escape => {
                        self.sfx(SfxKind::Back);
                                                                self.say(&format!("{} menu.", self.shop_word()));
                        self.screen = Screen::Shop { sel: 0 };
                    }
                    _ => self.screen = Screen::FreeShop { sel },
                }
            }
            Screen::PluginStore { mut sel, loading, mut err } => {
                let list = self.plugin_store.clone();
                let len = list.len();
                let mut go_shop = false;
                let mut refresh = false;
                if len > 0 {
                    sel = sel.min(len - 1);
                } else {
                    sel = 0;
                }
                match k {
                    Key::Up if len > 0 => {
                        sel = (sel + len - 1) % len;
                        self.sfx(SfxKind::Move);
                        let p = &list[sel];
                        let st = if plugins::store_plugin_installed(&self.root, &p.id) { "Installed." } else { "Not installed." };
                        self.say(&format!("{} of {}. {} by {}. {} {}. {}", sel + 1, len, p.title, p.author, p.description, st, if plugins::store_plugin_installed(&self.root, &p.id) { "" } else { "Press Enter to install." }));
                    }
                    Key::Down if len > 0 => {
                        sel = (sel + 1) % len;
                        self.sfx(SfxKind::Move);
                        let p = &list[sel];
                        let st = if plugins::store_plugin_installed(&self.root, &p.id) { "Installed." } else { "Not installed." };
                        self.say(&format!("{} of {}. {} by {}. {} {}. {}", sel + 1, len, p.title, p.author, p.description, st, if plugins::store_plugin_installed(&self.root, &p.id) { "" } else { "Press Enter to install." }));
                    }
                    Key::Enter if len > 0 => {
                        self.sfx(SfxKind::Select);
                        let p = list[sel].clone();
                        if plugins::store_plugin_installed(&self.root, &p.id) {
                            let m = format!("{} is already installed. Find it in cwinsole Games.", p.title);
                            err.clear();
                            self.toast_msg(&m);
                            self.say(&m);
                        } else if !self.cfg.plugins_enabled {
                            err = "Plugins are off. Turn on Plugins in Settings, Advanced, Plugins first.".into();
                            self.sfx(SfxKind::Error);
                            self.say(&err);
                        } else {
                            match plugins::install_store_plugin(&self.root, &p) {
                                Ok(m) => {
                                    err.clear();
                                    self.sfx(SfxKind::Done);
                                    self.toast_msg(&m);
                                    self.say(&format!("{} Open {}, cwinsole Games to download and play it.", m, self.shop_word()));
                                }
                                Err(e) => {
                                    err = e.clone();
                                    self.sfx(SfxKind::Error);
                                    self.say(&e);
                                }
                            }
                        }
                    }
                    Key::R => {
                        if !loading {
                            refresh = true;
                        }
                    }
                    Key::Backspace | Key::Escape => {
                        self.sfx(SfxKind::Back);
                        go_shop = true;
                    }
                    _ => {}
                }
                if go_shop {
                                                            self.say(&format!("{} menu.", self.shop_word()));
                    self.screen = Screen::Shop { sel: 0 };
                } else if refresh {
                    let base = self.cfg.cloud_url.clone();
                    if !base.trim().is_empty() {
                        self.screen = Screen::PluginStore { sel, loading: true, err: String::new() };
                        let tx = self.tx.clone();
                        std::thread::spawn(move || {
                            let r = cloud::plugin_store(&base);
                            let _ = tx.send(BgMsg::PluginStore(r));
                        });
                    } else {
                        self.screen = Screen::PluginStore { sel, loading, err };
                    }
                } else {
                    self.screen = Screen::PluginStore { sel, loading, err };
                }
            }
            Screen::Popular { sel } => {
                let mut sel = sel.min(POPULAR.len() - 1);
                match k {
                    Key::Up => {
                        sel = (sel + POPULAR.len() - 1) % POPULAR.len();
                        self.sfx(SfxKind::Move);
                        self.say(POPULAR[sel].0);
                        self.screen = Screen::Popular { sel };
                    }
                    Key::Down => {
                        sel = (sel + 1) % POPULAR.len();
                        self.sfx(SfxKind::Move);
                        self.say(POPULAR[sel].0);
                        self.screen = Screen::Popular { sel };
                    }
                    Key::Enter => {
                        self.sfx(SfxKind::Select);
                        let (title, appid) = POPULAR[sel];
                        let entry = GameEntry {
                            id: format!("steam-{}", appid),
                            title: title.to_string(),
                            source: "steam".into(),
                            source_id: appid.to_string(),
                            launch: format!("steam://rungameid/{}", appid),
                            banner: String::new(),
                            installed: false,
                        };
                        let already = self.data.as_ref().map(|d| d.library.iter().any(|g| g.id == entry.id)).unwrap_or(false);
                        if !already {
                            self.add_game(entry, "");
                        }
                        self.say(&format!("Added {}.", title));
                        self.start_steam_install(appid, title);
                        self.screen = Screen::Popular { sel };
                    }
                    Key::Backspace | Key::Escape => {
                        self.sfx(SfxKind::Back);
                        self.say(&format!("{} menu. Search Steam", self.shop_word()));
                        self.screen = Screen::Shop { sel: 0 };
                    }
                    _ => self.screen = Screen::Popular { sel },
                }
            }
            Screen::Search { source, mut query, mut items, mut sel, mut focus, mut loading, mut error } => {
                let mut go_back = false;
                let mut installed = false;
                match k {
                    Key::Up => {
                        if focus == 1 {
                            if sel == 0 {
                                focus = 0;
                                self.say("Search box.");
                            } else {
                                sel -= 1;
                                self.sfx(SfxKind::Move);
                                self.say_search_item(&items, sel);
                            }
                        }
                    }
                    Key::Down => {
                        if focus == 0 && !items.is_empty() {
                            focus = 1;
                            sel = 0;
                            self.sfx(SfxKind::Move);
                            self.say_search_item(&items, sel);
                        } else if focus == 1 && sel + 1 < items.len() {
                            sel += 1;
                            self.sfx(SfxKind::Move);
                            self.say_search_item(&items, sel);
                        }
                    }
                    Key::Enter => {
                        self.sfx(SfxKind::Select);
                        if focus == 0 {
                            let q = query.trim().to_string();
                            if q.is_empty() {
                                self.say("Type a game name first.");
                            } else {
                                loading = true;
                                error.clear();
                                items.clear();
                                sel = 0;
                                self.say(&format!("Searching {} for {}.", source_label(&source), q));
                                let tx = self.tx.clone();
                                let src = source.clone();
                                let qq = q.clone();
                                std::thread::spawn(move || {
                                    let r = match src.as_str() {
                                        "steam" => net::steam_search(&qq),
                                        "epic" => net::epic_search(&qq),
                                        "itch" => net::itch_search(&qq),
                                        _ => Err("Unknown source".to_string()),
                                    };
                                    match r {
                                        Ok(list) => {
                                            let n = list.len();
                                            let _ = tx.send(BgMsg::Search { source: src, query: qq, items: list, error: String::new() });
                                            let _ = n;
                                        }
                                        Err(e) => {
                                            let _ = tx.send(BgMsg::Search { source: src, query: qq, items: Vec::new(), error: e });
                                        }
                                    }
                                });
                            }
                        } else if let Some(item) = items.get(sel) {
                            self.install_search_item(item.clone());
                            installed = true;
                        }
                    }
                    Key::Backspace => {
                        if focus == 0 {
                            if !query.is_empty() {
                                query.pop();
                            } else {
                                go_back = true;
                            }
                        }
                    }
                    Key::Escape => {
                        self.sfx(SfxKind::Back);
                        go_back = true;
                    }
                    _ => {
                        if focus == 0 {
                            if let Some(ch) = key_char(k, shift) {
                                if query.len() < 80 {
                                    query.push(ch);
                                }
                            }
                        }
                    }
                }
                if go_back {
                                                            self.say(&format!("{} menu.", self.shop_word()));
                    self.screen = Screen::Shop { sel: 0 };
                } else if !installed {
                    self.screen = Screen::Search { source, query, items, sel, focus, loading, error };
                }
            }
            Screen::YtHome { mut sel } => {
                let favs = self.yt_store.favorites.len();
                let hist = self.yt_store.history.len();
                match k {
                    Key::Up => {
                        if sel > 0 {
                            sel -= 1;
                            self.sfx(SfxKind::Move);
                            self.yt_home_say(sel, favs, hist);
                        }
                    }
                    Key::Down => {
                        if sel < 3 {
                            sel += 1;
                            self.sfx(SfxKind::Move);
                            self.yt_home_say(sel, favs, hist);
                        }
                    }
                    Key::Enter => {
                        self.sfx(SfxKind::Select);
                        match sel {
                            0 => {
                                self.say("YouTube search. Type what you want to watch, then press Enter to search.");
                                self.screen = Screen::YtSearch { query: String::new(), items: Vec::new(), sel: 0, focus: 0, loading: false, error: String::new() };
                                return;
                            }
                            1 => {
                                self.say(&format!("Favorites. {} videos.", favs));
                                if favs == 0 {
                                    self.toast_msg("No favorite videos yet. Press F on a video to add it.");
                                }
                                self.screen = Screen::YtList { kind: 0, sel: 0, msg: String::new() };
                                return;
                            }
                            2 => {
                                self.say(&format!("History. {} videos.", hist));
                                self.screen = Screen::YtList { kind: 1, sel: 0, msg: String::new() };
                                return;
                            }
                            _ => {
                                self.sfx(SfxKind::Back);
                                self.screen = Screen::Home { sel: 0 };
                                self.announce_home(0);
                                return;
                            }
                        }
                    }
                    Key::Backspace | Key::Escape => {
                        self.sfx(SfxKind::Back);
                        self.screen = Screen::Home { sel: 0 };
                        self.announce_home(0);
                        return;
                    }
                    _ => {}
                }
                self.screen = Screen::YtHome { sel };
            }
            Screen::YtSearch { mut query, mut items, mut sel, mut focus, mut loading, mut error } => {
                let mut go_home = false;
                let mut play: Option<YtVideo> = None;
                match k {
                    Key::Up => {
                        if focus == 1 {
                            if sel == 0 {
                                focus = 0;
                                self.say("Search box.");
                            } else {
                                sel -= 1;
                                self.sfx(SfxKind::Move);
                                self.yt_say_item(&items, sel);
                            }
                        }
                    }
                    Key::Down => {
                        if focus == 0 && !items.is_empty() {
                            focus = 1;
                            sel = 0;
                            self.sfx(SfxKind::Move);
                            self.yt_say_item(&items, sel);
                        } else if focus == 1 && sel + 1 < items.len() {
                            sel += 1;
                            self.sfx(SfxKind::Move);
                            self.yt_say_item(&items, sel);
                        }
                    }
                    Key::Enter => {
                        self.sfx(SfxKind::Select);
                        if focus == 0 {
                            let q = query.trim().to_string();
                            if q.is_empty() {
                                self.say("Type what you want to watch first.");
                            } else if let Some(ytdlp) = youtube::find_ytdlp(&self.cfg.ytdlp_path) {
                                loading = true;
                                error.clear();
                                items.clear();
                                sel = 0;
                                self.say(&format!("Searching YouTube for {}.", q));
                                self.toast_msg("Searching YouTube...");
                                let tx = self.tx.clone();
                                let qq = q.clone();
                                std::thread::spawn(move || {
                                    let r = youtube::search(&ytdlp, &qq, 20);
                                    match r {
                                        Ok(list) => {
                                            let _ = tx.send(BgMsg::YtSearch { query: qq, items: list, error: String::new() });
                                        }
                                        Err(e) => {
                                            let _ = tx.send(BgMsg::YtSearch { query: qq, items: Vec::new(), error: e });
                                        }
                                    }
                                });
                            } else {
                                error = "yt-dlp was not found. Install yt-dlp, or set its path in Settings, Advanced, yt-dlp path.".to_string();
                                self.say(&error);
                            }
                        } else if let Some(v) = items.get(sel) {
                            play = Some(v.clone());
                        }
                    }
                    Key::F => {
                        if focus == 1 {
                            if let Some(v) = items.get(sel).cloned() {
                                let on = self.yt_store.toggle_favorite(&v);
                                self.yt_store.save(&self.root);
                                let m = if on { format!("Added {} to favorites.", v.title) } else { format!("Removed {} from favorites.", v.title) };
                                self.toast_msg(&m);
                                self.say(&m);
                            }
                        }
                    }
                    Key::R => {
                        if loading {
                            self.say("Still searching. Please wait.");
                        } else if focus == 1 || !query.trim().is_empty() {
                            if let Some(ytdlp) = youtube::find_ytdlp(&self.cfg.ytdlp_path) {
                                let q = query.trim().to_string();
                                loading = true;
                                error.clear();
                                sel = 0;
                                self.say(&format!("Searching YouTube for {} again.", q));
                                self.toast_msg("Searching YouTube...");
                                let tx = self.tx.clone();
                                let qq = q.clone();
                                std::thread::spawn(move || {
                                    let r = youtube::search(&ytdlp, &qq, 20);
                                    match r {
                                        Ok(list) => {
                                            let _ = tx.send(BgMsg::YtSearch { query: qq, items: list, error: String::new() });
                                        }
                                        Err(e) => {
                                            let _ = tx.send(BgMsg::YtSearch { query: qq, items: Vec::new(), error: e });
                                        }
                                    }
                                });
                            }
                        }
                    }
                    Key::Backspace => {
                        if focus == 0 {
                            if !query.is_empty() {
                                query.pop();
                            } else {
                                go_home = true;
                            }
                        }
                    }
                    Key::Escape => {
                        self.sfx(SfxKind::Back);
                        go_home = true;
                    }
                    _ => {
                        if focus == 0 {
                            if let Some(ch) = key_char(k, shift) {
                                if query.len() < 80 {
                                    query.push(ch);
                                }
                            }
                        }
                    }
                }
                if let Some(v) = play {
                    self.yt_play(v);
                } else if go_home {
                    self.sfx(SfxKind::Back);
                    self.screen = Screen::YtHome { sel: 0 };
                    self.yt_home_say(0, self.yt_store.favorites.len(), self.yt_store.history.len());
                } else {
                    self.screen = Screen::YtSearch { query, items, sel, focus, loading, error };
                }
            }
            Screen::YtList { kind, mut sel, mut msg } => {
                let list: Vec<YtVideo> = if kind == 0 { self.yt_store.favorites.clone() } else { self.yt_store.history.clone() };
                let mut play: Option<YtVideo> = None;
                let mut go_home = false;
                let len = list.len();
                if sel >= len.max(1) {
                    sel = len.saturating_sub(1);
                }
                match k {
                    Key::Up => {
                        if sel > 0 {
                            sel -= 1;
                            self.sfx(SfxKind::Move);
                            self.yt_say_item(&list, sel);
                        }
                    }
                    Key::Down => {
                        if sel + 1 < len {
                            sel += 1;
                            self.sfx(SfxKind::Move);
                            self.yt_say_item(&list, sel);
                        }
                    }
                    Key::Enter => {
                        self.sfx(SfxKind::Select);
                        if let Some(v) = list.get(sel) {
                            play = Some(v.clone());
                        }
                    }
                    Key::F => {
                        if let Some(v) = list.get(sel).cloned() {
                            if kind == 0 {
                                self.yt_store.favorites.retain(|x| x.id != v.id);
                                let m = format!("Removed {} from favorites.", v.title);
                                msg = m.clone();
                                self.toast_msg(&m);
                                self.say(&m);
                            } else {
                                let on = self.yt_store.toggle_favorite(&v);
                                let m = if on { format!("Added {} to favorites.", v.title) } else { format!("Removed {} from favorites.", v.title) };
                                msg = m.clone();
                                self.toast_msg(&m);
                                self.say(&m);
                            }
                            self.yt_store.save(&self.root);
                            let new_len = if kind == 0 { self.yt_store.favorites.len() } else { self.yt_store.history.len() };
                            if sel >= new_len && new_len > 0 {
                                sel = new_len - 1;
                            }
                        }
                    }
                    Key::Delete => {
                        if let Some(v) = list.get(sel).cloned() {
                            if kind == 0 {
                                self.yt_store.favorites.retain(|x| x.id != v.id);
                                let m = format!("Removed {} from favorites.", v.title);
                                msg = m.clone();
                                self.toast_msg(&m);
                                self.say(&m);
                            } else {
                                self.yt_store.remove_history(&v.id);
                                let m = format!("Removed {} from history.", v.title);
                                msg = m.clone();
                                self.toast_msg(&m);
                                self.say(&m);
                            }
                            self.yt_store.save(&self.root);
                            let new_len = if kind == 0 { self.yt_store.favorites.len() } else { self.yt_store.history.len() };
                            if sel >= new_len && new_len > 0 {
                                sel = new_len - 1;
                            }
                        }
                    }
                    Key::Backspace | Key::Escape => {
                        self.sfx(SfxKind::Back);
                        go_home = true;
                    }
                    _ => {}
                }
                if let Some(v) = play {
                    self.yt_play(v);
                } else if go_home {
                    self.sfx(SfxKind::Back);
                    self.screen = Screen::YtHome { sel: 0 };
                    self.yt_home_say(0, self.yt_store.favorites.len(), self.yt_store.history.len());
                } else {
                    self.screen = Screen::YtList { kind, sel, msg };
                }
            }
            Screen::ManualForm { mut title, mut path, mut banner, mut focus, mut error } => {
                let mut go_back = false;
                match k {
                    Key::Up => {
                        focus = focus.saturating_sub(1);
                        self.say(["Title", "Program path", "Banner image path"][focus]);
                    }
                    Key::Down => {
                        focus = (focus + 1).min(2);
                        self.say(["Title", "Program path", "Banner image path"][focus]);
                    }
                    Key::Enter => {
                        self.sfx(SfxKind::Select);
                        if title.trim().is_empty() || path.trim().is_empty() {
                            error = "Title and program path are both needed.".to_string();
                            self.say(&error);
                        } else {
                            let idx = self.data.as_ref().map(|d| d.library.len()).unwrap_or(0);
                            let id = format!("manual-{}", idx + 1);
                            let banner_path = banner.trim().to_string();
                            let entry = GameEntry {
                                id,
                                title: title.trim().to_string(),
                                source: "manual".into(),
                                source_id: path.trim().to_string(),
                                launch: path.trim().to_string(),
                                banner: if Path::new(&banner_path).is_file() { banner_path.clone() } else { String::new() },
                                installed: true,
                            };
                            let t = entry.title.clone();
                            self.add_game(entry, "");
                            self.load_banners();
                            self.sfx(SfxKind::Notify);
                            self.say(&format!("Added {} to the library.", t));
                            self.screen = Screen::Shop { sel: 0 };
                        }
                    }
                    Key::Backspace => {
                        let target = match focus {
                            0 => &mut title,
                            1 => &mut path,
                            _ => &mut banner,
                        };
                        if !target.is_empty() {
                            target.pop();
                        } else if focus > 0 {
                            focus -= 1;
                        } else {
                            go_back = true;
                        }
                    }
                    Key::Escape => {
                        self.sfx(SfxKind::Back);
                        go_back = true;
                    }
                    _ => {
                        if let Some(ch) = key_char(k, shift) {
                            let target = match focus {
                                0 => &mut title,
                                1 => &mut path,
                                _ => &mut banner,
                            };
                            if target.len() < 260 {
                                target.push(ch);
                            }
                        }
                    }
                }
                if go_back {
                                                            self.say(&format!("{} menu.", self.shop_word()));
                    self.screen = Screen::Shop { sel: 0 };
                } else {
                    self.screen = Screen::ManualForm { title, path, banner, focus, error };
                }
            }
            Screen::Weather { info, error, loading } => {
                let mut state = (info, error, loading);
                match k {
                    Key::R => {
                        state.0 = None;
                        state.1 = String::new();
                        state.2 = true;
                        self.say("Refreshing weather.");
                        self.refresh_weather();
                    }
                    Key::Backspace | Key::Escape => {
                        self.sfx(SfxKind::Back);
                        self.say("Home menu.");
                        self.screen = Screen::Home { sel: 0 };
                        self.announce_home(0);
                        return;
                    }
                    _ => {}
                }
                self.screen = Screen::Weather { info: state.0, error: state.1, loading: state.2 };
            }
            Screen::Mii { mut name, mut field, mut skin, mut hair, mut hair_color, mut eye, mut shirt, mut msg } => {
                let mut go_home = false;
                match k {
                    Key::Up => {
                        field = (field + 8) % 9;
                        self.sfx(SfxKind::Move);
                        self.say(&mii_field_say(field, &name, skin, hair, hair_color, eye, shirt));
                    }
                    Key::Down => {
                        field = (field + 1) % 9;
                        self.sfx(SfxKind::Move);
                        self.say(&mii_field_say(field, &name, skin, hair, hair_color, eye, shirt));
                    }
                    Key::Left | Key::Right => {
                        let d: i32 = if k == Key::Left { -1 } else { 1 };
                        match field {
                            0 | 6 | 7 | 8 => {}
                            1 => skin = (skin as i32 + d).rem_euclid(6) as u8,
                            2 => hair = (hair as i32 + d).rem_euclid(5) as u8,
                            3 => hair_color = (hair_color as i32 + d).rem_euclid(8) as u8,
                            4 => eye = (eye as i32 + d).rem_euclid(6) as u8,
                            5 => shirt = (shirt as i32 + d).rem_euclid(10) as u8,
                            _ => {}
                        }
                        self.sfx(SfxKind::Move);
                        self.say(&mii_field_say(field, &name, skin, hair, hair_color, eye, shirt));
                    }
                    Key::Enter => {
                        self.sfx(SfxKind::Select);
                        match field {
                            6 => {
                                match self.save_mii_png(&name, skin, hair, hair_color, eye, shirt) {
                                    Ok(p) => {
                                        msg = format!("Saved: {}", p.display());
                                        if let Some(d) = &mut self.data {
                                            if !d.miis.contains(&name) {
                                                d.miis.push(name.clone());
                                            }
                                        }
                                        self.save_mode();
                                        self.sfx(SfxKind::Notify);
                                        self.say(&format!("Picture saved to {}.", p.display()));
                                    }
                                    Err(e) => {
                                        msg = e.clone();
                                        self.say(&e);
                                    }
                                }
                            }
                            7 => {
                                match self.save_mii_png(&name, skin, hair, hair_color, eye, shirt) {
                                    Ok(p) => {
                                        let dest = self
                                            .mode
                                            .map(|m| m.exports_dir(&self.root))
                                            .unwrap_or_else(|| self.root.join("data/exports"))
                                            .join(format!("Mii {}.png", sanitize(&name)));
                                        if let Some(par) = dest.parent() {
                                            let _ = fs::create_dir_all(par);
                                        }
                                        match fs::copy(&p, &dest) {
                                            Ok(_) => {
                                                let _ = open::that(dest.parent().unwrap_or(&dest));
                                                msg = format!("Exported: {}", dest.display());
                                                self.sfx(SfxKind::Notify);
                                                self.say(&format!("Exported picture to {}. Send this file to a friend.", dest.display()));
                                            }
                                            Err(e) => {
                                                msg = e.to_string();
                                                self.say(&msg);
                                            }
                                        }
                                    }
                                    Err(e) => {
                                        msg = e.clone();
                                        self.say(&e);
                                    }
                                }
                            }
                            8 => go_home = true,
                            _ => {
                                field = (field + 1) % 9;
                                self.say(&mii_field_say(field, &name, skin, hair, hair_color, eye, shirt));
                            }
                        }
                    }
                    Key::Backspace => {
                        if field == 0 {
                            if !name.is_empty() {
                                name.pop();
                            } else {
                                go_home = true;
                            }
                        } else {
                            go_home = true;
                        }
                    }
                    Key::Escape => go_home = true,
                    _ => {
                        if field == 0 {
                            if let Some(ch) = key_char(k, shift) {
                                if name.len() < 24 {
                                    name.push(ch);
                                }
                            }
                        }
                    }
                }
                if go_home {
                    self.sfx(SfxKind::Back);
                    self.say("Home menu.");
                    self.screen = Screen::Home { sel: 0 };
                    self.announce_home(0);
                } else {
                    self.screen = Screen::Mii { name, field, skin, hair, hair_color, eye, shirt, msg };
                }
            }
            Screen::ChannelLaunch { sel, button } => {
                let mut button = button.min(1);
                let cancel = |app: &mut App| {
                    app.sfx(SfxKind::Back);
                    app.channel_track.clear();
                    let t = app.home_items().get(sel).map(|x| x.title.clone()).unwrap_or_default();
                    app.say(&format!("{} cancelled. Press Enter to start, or choose another channel.", t));
                    app.screen = Screen::Home { sel };
                };
                match k {
                    Key::Left | Key::Right | Key::Up | Key::Down => {
                        button = 1 - button;
                        self.sfx(SfxKind::Move);
                        self.say(if button == 0 { "Start" } else { "Cancel" });
                        self.screen = Screen::ChannelLaunch { sel, button };
                    }
                    Key::Enter => {
                        if button == 0 {
                            self.sfx(SfxKind::Select);
                            self.skip_channel_launch = true;
                            self.screen = Screen::Home { sel };
                            self.handle_key(Key::Enter, false);
                        } else {
                            cancel(self);
                        }
                    }
                    Key::Backspace | Key::Escape => cancel(self),
                    _ => self.screen = Screen::ChannelLaunch { sel, button },
                }
            }
            Screen::Chat { mut input, loading, mut err } => {
                let signed = self.cloud_signed_in();
                match k {
                    Key::Enter => {
                        let text = input.trim().to_string();
                        if text.is_empty() {
                            if !loading {
                                self.refresh_chat();
                                self.say("Refreshing chat.");
                            }
                        } else if let Some((base, token)) = signed {
                            if self.cloud_busy {
                                self.say("Please wait.");
                            } else {
                                self.cloud_busy = true;
                                input.clear();
                                err.clear();
                                let tx = self.tx.clone();
                                std::thread::spawn(move || {
                                    let r = cloud::chat_send(&base, &token, &text);
                                    let _ = tx.send(BgMsg::Cloud(CloudEvent::ChatSent(r)));
                                });
                            }
                        } else {
                            err = "Sign in to cwinsole Network in Settings to send messages.".into();
                            self.say(&err);
                        }
                    }
                    Key::R => {
                        self.cloud_busy = false;
                        self.refresh_chat();
                        self.say("Refreshing chat.");
                    }
                    Key::Backspace => {
                        if !input.is_empty() {
                            input.pop();
                        } else {
                            self.sfx(SfxKind::Back);
                            self.say("Home menu.");
                            self.screen = Screen::Home { sel: 0 };
                            self.announce_home(0);
                            return;
                        }
                    }
                    Key::Escape => {
                        self.sfx(SfxKind::Back);
                        self.say("Home menu.");
                        self.screen = Screen::Home { sel: 0 };
                        self.announce_home(0);
                        return;
                    }
                    _ => {
                        if let Some(ch) = key_char(k, shift) {
                            if input.len() < 160 {
                                input.push(ch);
                            }
                        }
                    }
                }
                self.screen = Screen::Chat { input, loading, err };
            }
            Screen::Friends { mut sel, loading, err } => {
                let signed = self.cloud_signed_in();
                let len = self.friends.len();
                if len > 0 {
                    sel = sel.min(len - 1);
                } else {
                    sel = 0;
                }
                match k {
                    Key::Up => {
                        if len > 0 {
                            sel = (sel + len - 1) % len;
                            self.sfx(SfxKind::Move);
                            self.say_friend(sel);
                        }
                        self.screen = Screen::Friends { sel, loading, err };
                    }
                    Key::Down => {
                        if len > 0 {
                            sel = (sel + 1) % len;
                            self.sfx(SfxKind::Move);
                            self.say_friend(sel);
                        }
                        self.screen = Screen::Friends { sel, loading, err };
                    }
                    Key::A => {
                        if signed.is_some() {
                            self.say("Type your friend's friend code, like ABCD-EFGH, then press Enter.");
                            self.screen = Screen::Input { title: "Add friend by friend code".into(), value: String::new(), action: InputAct::FriendCode };
                        } else {
                            self.say("Sign in to cwinsole Network in Settings to add friends.");
                            self.screen = Screen::Friends { sel, loading, err };
                        }
                    }
                    Key::Enter => {
                        if let Some(f) = self.friends.get(sel).cloned() {
                            if let Some((base, token)) = signed {
                                if self.cloud_busy {
                                    self.say("Please wait.");
                                } else {
                                    self.cloud_busy = true;
                                    self.sfx(SfxKind::Select);
                                    self.say(&format!("Removing {}.", f.username));
                                    let tx = self.tx.clone();
                                    let code = f.code.clone();
                                    std::thread::spawn(move || {
                                        let r = cloud::friend_remove(&base, &token, &code);
                                        let _ = tx.send(BgMsg::Cloud(CloudEvent::Friends(r)));
                                    });
                                }
                            }
                        }
                        self.screen = Screen::Friends { sel, loading, err };
                    }
                    Key::O => {
                        if let Some((base, token)) = signed {
                            self.say("Online games. Up and Down to choose an invitation or a friend. Left and Right change the game. Enter to play.");
                            self.screen = Screen::Online { sel: 0, game: 0, room: None, invites: Vec::new(), msg: String::new(), busy: false };
                            let tx = self.tx.clone();
                            std::thread::spawn(move || {
                                let r = cloud::online_invites(&base, &token);
                                let _ = tx.send(BgMsg::OnlineInvites(r));
                            });
                        } else {
                            self.say("Sign in to cwinsole Network to play online games.");
                            self.screen = Screen::Friends { sel, loading, err };
                        }
                    }
                    Key::V => {
                        if let (Some(f), Some((base, token))) = (self.friends.get(sel).cloned(), signed) {
                            if self.voice_active.is_some() {
                                self.say("You are already in a call.");
                                self.screen = Screen::Friends { sel, loading, err };
                            } else {
                                self.sfx(SfxKind::Select);
                                self.say(&format!("Calling {}.", f.username));
                                self.toast_msg(&format!("Calling {}...", f.username));
                                let tx = self.tx.clone();
                                let code = f.code.clone();
                                std::thread::spawn(move || {
                                    let r = cloud::voice_call(&base, &token, &code);
                                    let _ = tx.send(BgMsg::VoiceStarted(r));
                                });
                                self.screen = Screen::Friends { sel, loading, err };
                            }
                        } else {
                            self.say("Sign in to cwinsole Network and choose a friend to call.");
                            self.screen = Screen::Friends { sel, loading, err };
                        }
                    }
                    Key::R => {
                        self.cloud_busy = false;
                        self.refresh_friends();
                        self.say("Refreshing friends.");
                        self.screen = Screen::Friends { sel, loading: true, err };
                    }
                    Key::Backspace | Key::Escape => {
                        self.sfx(SfxKind::Back);
                        self.say("Home menu.");
                        self.screen = Screen::Home { sel: 0 };
                        self.announce_home(0);
                    }
                    _ => self.screen = Screen::Friends { sel, loading, err },
                }
            }
            Screen::Online { mut sel, mut game, mut room, mut invites, mut msg, mut busy } => {
                let friends = self.friends.clone();
                let signed = self.cloud_signed_in();
                let mut go_friends = false;
                let mut fetch_inv = false;
                let mut leave = false;
                let mut join_code: Option<String> = None;
                let mut make_invite: Option<String> = None;
                let mut move_to: Option<u32> = None;
                let mut new_sel = sel;
                if let Some(r) = &room {
                    match k {
                        Key::Left => {
                            if r.game == "c4" && r.status == "playing" && new_sel > 0 {
                                new_sel -= 1;
                                self.sfx(SfxKind::Move);
                            } else if r.game == "ttt" && r.status == "playing" && new_sel % 3 > 0 {
                                new_sel -= 1;
                                self.sfx(SfxKind::Move);
                            }
                        }
                        Key::Right => {
                            if r.game == "c4" && r.status == "playing" && new_sel < 6 {
                                new_sel += 1;
                                self.sfx(SfxKind::Move);
                            } else if r.game == "ttt" && r.status == "playing" && new_sel % 3 < 2 && new_sel + 1 < 9 {
                                new_sel += 1;
                                self.sfx(SfxKind::Move);
                            }
                        }
                        Key::Up => {
                            if r.game == "ttt" && r.status == "playing" && new_sel >= 3 {
                                new_sel -= 3;
                                self.sfx(SfxKind::Move);
                            }
                        }
                        Key::Down => {
                            if r.game == "ttt" && r.status == "playing" && new_sel + 3 < 9 {
                                new_sel += 3;
                                self.sfx(SfxKind::Move);
                            }
                        }
                        Key::Enter => {
                            if r.status == "playing" && r.turn == r.you {
                                if busy {
                                    self.say("Please wait.");
                                } else {
                                    move_to = Some(new_sel as u32);
                                    busy = true;
                                }
                            } else if r.status == "waiting" {
                                self.say(&format!("Waiting for the other player. Room code {}.", r.code));
                            } else {
                                leave = true;
                            }
                        }
                        Key::Backspace | Key::Escape => leave = true,
                        _ => {}
                    }
                } else {
                    let ins = invites.len();
                    let total = ins + friends.len() + 1;
                    if total > 0 {
                        sel = sel.min(total - 1);
                    }
                    match k {
                        Key::Up => {
                            if total > 0 {
                                sel = (sel + total - 1) % total;
                                self.sfx(SfxKind::Move);
                            }
                        }
                        Key::Down => {
                            if total > 0 {
                                sel = (sel + 1) % total;
                                self.sfx(SfxKind::Move);
                            }
                        }
                        Key::Left | Key::Right => {
                            game = 1 - game;
                            self.sfx(SfxKind::Move);
                            self.say(if game == 0 { "Tic Tac Toe" } else { "Connect Four" });
                        }
                        Key::Enter => {
                            if sel < ins {
                                join_code = Some(invites[sel].code.clone());
                            } else if sel < ins + friends.len() {
                                make_invite = Some(friends[sel - ins].code.clone());
                            } else {
                                go_friends = true;
                            }
                        }
                        Key::R => fetch_inv = true,
                        Key::Backspace | Key::Escape => go_friends = true,
                        _ => {}
                    }
                    if !go_friends && k != Key::Enter {
                        let s = if sel < ins {
                            let iv = &invites[sel];
                            format!("{} of {}. {} invites you to {}. Press Enter to join.", sel + 1, total, iv.host, if iv.game == "c4" { "Connect Four" } else { "Tic Tac Toe" })
                        } else if sel < ins + friends.len() {
                            let f = &friends[sel - ins];
                            format!("{} of {}. Invite {} to {}. Left and Right change the game. Press Enter to make a room.", sel + 1, total, f.username, if game == 0 { "Tic Tac Toe" } else { "Connect Four" })
                        } else {
                            "Back to Friends.".to_string()
                        };
                        self.say(&s);
                    }
                    new_sel = sel;
                }
                if let (Some(mv), Some(r), Some((base, token))) = (move_to, room.as_ref(), signed.clone()) {
                    let (code, tx) = (r.code.clone(), self.tx.clone());
                    std::thread::spawn(move || {
                        let res = cloud::room_move(&base, &token, &code, mv);
                        let _ = tx.send(BgMsg::OnlineRoom(res));
                    });
                }
                if let Some(code) = join_code {
                    if let Some((base, token)) = signed.clone() {
                        busy = true;
                        msg.clear();
                        let tx = self.tx.clone();
                        std::thread::spawn(move || {
                            let res = cloud::room_join(&base, &token, &code);
                            let _ = tx.send(BgMsg::OnlineRoom(res));
                        });
                    }
                }
                if let Some(fcode) = make_invite {
                    if let Some((base, token)) = signed.clone() {
                        busy = true;
                        msg.clear();
                        self.sfx(SfxKind::Select);
                        self.say("Making a room.");
                        let g = if game == 0 { "ttt" } else { "c4" }.to_string();
                        let tx = self.tx.clone();
                        std::thread::spawn(move || {
                            let res = cloud::room_create(&base, &token, &g, &fcode);
                            let _ = tx.send(BgMsg::OnlineCreated(res));
                        });
                    }
                }
                if leave {
                    if let (Some(r), Some((base, token))) = (room.as_ref(), signed) {
                        let (code, tx) = (r.code.clone(), self.tx.clone());
                        std::thread::spawn(move || {
                            let _ = cloud::room_leave(&base, &token, &code);
                        });
                    }
                    self.say("Room closed. Choose a friend or an invitation.");
                    self.screen = Screen::Online { sel: 0, game, room: None, invites, msg: String::new(), busy: false };
                    return;
                }
                if go_friends {
                    self.sfx(SfxKind::Back);
                    self.say("Friends.");
                    self.screen = Screen::Friends { sel: 0, loading: false, err: String::new() };
                    return;
                }
                if fetch_inv {
                    if let Some((base, token)) = signed.clone() {
                        let tx = self.tx.clone();
                        std::thread::spawn(move || {
                            let r = cloud::online_invites(&base, &token);
                            let _ = tx.send(BgMsg::OnlineInvites(r));
                        });
                    }
                }
                sel = new_sel;
                self.screen = Screen::Online { sel, game, room, invites, msg, busy };
            }
            Screen::VoiceCall { friend, status } => {
                match k {
                    Key::Escape | Key::Backspace => {
                        self.stop_voice();
                        self.sfx(SfxKind::Back);
                        self.say("Call ended.");
                        self.screen = Screen::Friends { sel: 0, loading: false, err: String::new() };
                    }
                    _ => {}
                }
                if let Screen::VoiceCall { .. } = &self.screen {
                    self.screen = Screen::VoiceCall { friend, status };
                }
            }
            Screen::CloudAuth { mut mode, mut email, mut password, mut username, mut field, busy, mut err } => {
                match k {
                    Key::Up => {
                        field = (field + AUTH_FOCUS_COUNT - 1) % AUTH_FOCUS_COUNT;
                        self.sfx(SfxKind::Move);
                        self.say(auth_focus_label(field));
                    }
                    Key::Down => {
                        field = (field + 1) % AUTH_FOCUS_COUNT;
                        self.sfx(SfxKind::Move);
                        self.say(auth_focus_label(field));
                    }
                    Key::Enter => {
                        if !busy {
                            if field < AUTH_FIELDS {
                                // Enter on a field moves to the next field, then to the buttons.
                                field = if field == 0 {
                                    1
                                } else if field == 1 {
                                    2
                                } else if username.trim().is_empty() {
                                    AUTH_SIGN_IN
                                } else {
                                    AUTH_CREATE
                                };
                                err.clear();
                                self.sfx(SfxKind::Move);
                                self.say(auth_focus_label(field));
                            } else {
                                let create = field == AUTH_CREATE;
                                let e = email.trim().to_string();
                                if e.is_empty() || !e.contains('@') || !e.contains('.') {
                                    err = "Type a valid email first.".into();
                                    self.say(&err);
                                } else if password.len() < 6 {
                                    err = "The password needs at least 6 characters.".into();
                                    self.say(&err);
                                } else if create && username.trim().len() < 2 {
                                    err = "Type a user name of at least 2 letters.".into();
                                    self.say(&err);
                                } else {
                                    let base = self.cfg.cloud_url.clone();
                                    if base.trim().is_empty() {
                                        err = "No cloud server URL is set. Close this and set Cloud server URL in Settings.".into();
                                        self.say(&err);
                                    } else {
                                        self.sfx(SfxKind::Select);
                                        mode = if create { 1 } else { 0 };
                                        let tx = self.tx.clone();
                                        let pw = password.clone();
                                        let un = username.trim().to_string();
                                        let m = mode;
                                        self.say(if m == 0 { "Signing in." } else { "Creating your account." });
                                        std::thread::spawn(move || {
                                            let r = if m == 0 {
                                                cloud::login(&base, &e, &pw)
                                            } else {
                                                cloud::register(&base, &e, &pw, &un)
                                            };
                                            let _ = tx.send(BgMsg::Cloud(CloudEvent::Auth { mode: m, result: r }));
                                        });
                                        self.screen = Screen::CloudAuth { mode, email, password, username, field, busy: true, err: String::new() };
                                        return;
                                    }
                                }
                            }
                        }
                    }
                    Key::Backspace => {
                        if field >= AUTH_FIELDS {
                            field = 2;
                            self.sfx(SfxKind::Move);
                            self.say(auth_focus_label(field));
                        } else {
                            let target = match field {
                                0 => &mut email,
                                1 => &mut password,
                                _ => &mut username,
                            };
                            if !target.is_empty() {
                                target.pop();
                            } else if field > 0 {
                                field -= 1;
                                self.say(auth_focus_label(field));
                            } else {
                                self.say("cwinsole Network ID settings.");
                                self.screen = Screen::AccountSettings { sel: 0 };
                                return;
                            }
                        }
                    }
                    Key::Escape => {
                        self.sfx(SfxKind::Back);
                        self.say("cwinsole Network ID settings.");
                        self.screen = Screen::AccountSettings { sel: 0 };
                        return;
                    }
                    _ => {
                        if let Some(ch) = key_char(k, shift) {
                            match field {
                                0 if (ch.is_ascii_alphanumeric() || "@._+-".contains(ch)) && email.len() < 60 => email.push(ch),
                                1 if password.len() < 40 => password.push(ch),
                                2 if (ch.is_ascii_alphanumeric() || ch == '_') && username.len() < 16 => username.push(ch),
                                _ => {}
                            }
                        }
                    }
                }
                self.screen = Screen::CloudAuth { mode, email, password, username, field, busy, err };
            }
            Screen::AccountSettings { sel } => {
                let items = self.account_items();
                let len = items.len().max(1);
                let mut sel = sel.min(len - 1);
                match k {
                    Key::Up => {
                        sel = (sel + len - 1) % len;
                        self.sfx(SfxKind::Move);
                        let it = &items[sel];
                        self.say(&format!("{}: {}", it.0, it.1));
                        self.screen = Screen::AccountSettings { sel };
                    }
                    Key::Down => {
                        sel = (sel + 1) % len;
                        self.sfx(SfxKind::Move);
                        let it = &items[sel];
                        self.say(&format!("{}: {}", it.0, it.1));
                        self.screen = Screen::AccountSettings { sel };
                    }
                    Key::Enter => {
                        self.sfx(SfxKind::Select);
                        let act = items[sel].2;
                        match act {
                            AccountAct::Details => {
                                let s = self.data.as_ref().map(|d| d.settings.clone()).unwrap_or_default();
                                let achs = self.data.as_ref().and_then(|d| d.current().map(|p| p.achievements.len())).unwrap_or(0);
                                let body = format!(
                                    "Email: {}\nFriend code: {}\nAchievements on this profile: {}",
                                    s.cloud_email,
                                    if s.cloud_friend_code.is_empty() { "none" } else { &s.cloud_friend_code },
                                    achs
                                );
                                self.say(&format!("Account email {}. Friend code {}. {} achievements on this profile.", s.cloud_email, if s.cloud_friend_code.is_empty() { "none" } else { &s.cloud_friend_code }, achs));
                                self.screen = Screen::Message { title: "Account details".into(), body };
                            }
                            AccountAct::SignIn => self.cloud_auth_open(),
                            AccountAct::Username => {
                                self.say("New user name. 2 to 16 letters, digits or _. Type it, then press Enter.");
                                self.screen = Screen::Input { title: "New user name".into(), value: String::new(), action: InputAct::AccountUsername };
                            }
                            AccountAct::Password => {
                                self.say("Type the current password, a comma, then the new password of 6 or more characters. Then press Enter.");
                                self.screen = Screen::Input { title: "Password: current,new".into(), value: String::new(), action: InputAct::AccountPassword };
                            }
                            AccountAct::SignOut => {
                                let email = self.data.as_ref().map(|d| d.settings.cloud_email.clone()).unwrap_or_default();
                                self.say(&format!("Sign out of cwinsole Network account {}?", email));
                                self.screen = Screen::Confirm { msg: format!("Sign out of cwinsole Network account {}?", email), action: ConfirmAct::CloudSignOut, yes: false };
                            }
                            AccountAct::Delete => {
                                let email = self.data.as_ref().map(|d| d.settings.cloud_email.clone()).unwrap_or_default();
                                let msg = format!("Delete your cwinsole Network account {}? This removes your cloud profile, achievements and friends. This cannot be undone.", email);
                                self.say(&msg);
                                self.screen = Screen::Confirm { msg, action: ConfirmAct::CloudDeleteAccount, yes: false };
                            }
                            AccountAct::Back => {
                                self.sfx(SfxKind::Back);
                                self.say("Settings.");
                                self.screen = Screen::Settings { cat: 2, sel: 2 };
                            }
                        }
                    }
                    Key::Backspace | Key::Escape => {
                        self.sfx(SfxKind::Back);
                        self.say("Settings.");
                        self.screen = Screen::Settings { cat: 2, sel: 2 };
                    }
                    _ => self.screen = Screen::AccountSettings { sel },
                }
            }
            Screen::InternetSettings { mut sel, mut adapters, mut msg } => {
                let actions = ["Test Internet connection", "Open Windows network settings", "Back"];
                let total = adapters.len() + actions.len();
                sel = sel.min(total - 1);
                match k {
                    Key::Up => {
                        sel = (sel + total - 1) % total;
                        self.sfx(SfxKind::Move);
                        if sel < adapters.len() {
                            let a = &adapters[sel];
                            self.say(&format!("{}: {}. {}.", a.name, if a.enabled { "On" } else { "Off" }, if a.connected { "Connected" } else { "Not connected" }));
                        } else {
                            self.say(actions[sel - adapters.len()]);
                        }
                        self.screen = Screen::InternetSettings { sel, adapters, msg };
                    }
                    Key::Down => {
                        sel = (sel + 1) % total;
                        self.sfx(SfxKind::Move);
                        if sel < adapters.len() {
                            let a = &adapters[sel];
                            self.say(&format!("{}: {}. {}.", a.name, if a.enabled { "On" } else { "Off" }, if a.connected { "Connected" } else { "Not connected" }));
                        } else {
                            self.say(actions[sel - adapters.len()]);
                        }
                        self.screen = Screen::InternetSettings { sel, adapters, msg };
                    }
                    Key::R => {
                        adapters = net::list_adapters();
                        let n = adapters.len();
                        self.say(&format!("Internet Settings refreshed. {} adapters.", n));
                        self.screen = Screen::InternetSettings { sel: sel.min(n), adapters, msg };
                    }
                    Key::Enter => {
                        self.sfx(SfxKind::Select);
                        if sel < adapters.len() {
                            let a = adapters[sel].clone();
                            let want = !a.enabled;
                            match net::set_adapter(&a.name, want) {
                                Ok(m) => {
                                    msg = m.clone();
                                    self.sfx(SfxKind::Notify);
                                    self.say(&m);
                                    self.toast_msg(&m);
                                }
                                Err(e) => {
                                    msg = e.clone();
                                    self.sfx(SfxKind::Error);
                                    self.say(&e);
                                    self.toast_msg(&e);
                                }
                            }
                            adapters = net::list_adapters();
                        } else {
                            match sel - adapters.len() {
                                0 => {
                                    self.say("Testing your Internet connection.");
                                    self.toast_msg("Testing Internet connection...");
                                    let tx = self.tx.clone();
                                    std::thread::spawn(move || {
                                        let ok = net::test_connection();
                                        let _ = tx.send(BgMsg::NetCheck(ok));
                                    });
                                }
                                1 => {
                                    let _ = open::that("ms-settings:network");
                                    self.say("Opening Windows network settings.");
                                }
                                _ => {
                                    self.sfx(SfxKind::Back);
                                    self.say("Settings.");
                                    self.screen = Screen::Settings { cat: 3, sel: 0 };
                                    return;
                                }
                            }
                        }
                        self.screen = Screen::InternetSettings { sel, adapters, msg };
                    }
                    Key::Backspace | Key::Escape => {
                        self.sfx(SfxKind::Back);
                        self.say("Settings.");
                        self.screen = Screen::Settings { cat: 3, sel: 0 };
                    }
                    _ => self.screen = Screen::InternetSettings { sel, adapters, msg },
                }
            }
            Screen::Settings { cat, sel } => {
                if cat == 0 {
                    let cats = self.settings_cats();
                    let len = cats.len() + 1;
                    let mut sel = sel.min(len - 1);
                    match k {
                        Key::Up => {
                            sel = (sel + len - 1) % len;
                            self.sfx(SfxKind::Move);
                            if sel < cats.len() {
                                self.say(&format!("{}: {}", cats[sel].0, cats[sel].1));
                            } else {
                                self.say("Back to home");
                            }
                            self.screen = Screen::Settings { cat: 0, sel };
                        }
                        Key::Down => {
                            sel = (sel + 1) % len;
                            self.sfx(SfxKind::Move);
                            if sel < cats.len() {
                                self.say(&format!("{}: {}", cats[sel].0, cats[sel].1));
                            } else {
                                self.say("Back to home");
                            }
                            self.screen = Screen::Settings { cat: 0, sel };
                        }
                        Key::Enter => {
                            self.sfx(SfxKind::Select);
                            if sel < cats.len() {
                                let c = sel + 1;
                                let items = self.settings_items(c);
                                let first = items.first().map(|it| format!("{}: {}", it.0, it.1)).unwrap_or_default();
                                self.say(&format!("{}. {}", cats[sel].0, first));
                                self.screen = Screen::Settings { cat: c, sel: 0 };
                            } else {
                                self.say("Home menu.");
                                self.screen = Screen::Home { sel: 0 };
                                self.announce_home(0);
                            }
                        }
                        Key::Backspace | Key::Escape => {
                            self.sfx(SfxKind::Back);
                            self.say("Home menu.");
                            self.screen = Screen::Home { sel: 0 };
                            self.announce_home(0);
                        }
                        _ => self.screen = Screen::Settings { cat: 0, sel },
                    }
                } else {
                    let items = self.settings_items(cat);
                    let len = items.len().max(1);
                    let mut sel = sel.min(len - 1);
                    match k {
                        Key::Up => {
                            sel = (sel + len - 1) % len;
                            self.sfx(SfxKind::Move);
                            let it = &items[sel];
                            self.say(&format!("{}: {}", it.0, it.1));
                            self.screen = Screen::Settings { cat, sel };
                        }
                        Key::Down => {
                            sel = (sel + 1) % len;
                            self.sfx(SfxKind::Move);
                            let it = &items[sel];
                            self.say(&format!("{}: {}", it.0, it.1));
                            self.screen = Screen::Settings { cat, sel };
                        }
                        Key::Left => {
                            let act = items[sel].2;
                            self.setting_adjust(act, -1);
                            if self.screen_is_placeholder() {
                                self.screen = Screen::Settings { cat, sel };
                            }
                        }
                        Key::Right => {
                            let act = items[sel].2;
                            self.setting_adjust(act, 1);
                            if self.screen_is_placeholder() {
                                self.screen = Screen::Settings { cat, sel };
                            }
                        }
                        Key::Enter => {
                            let act = items[sel].2;
                            self.sfx(SfxKind::Select);
                            self.setting_activate(act);
                            if self.screen_is_placeholder() {
                                let its = self.settings_items(cat);
                                if !its.is_empty() {
                                    let it = &its[sel.min(its.len() - 1)];
                                    self.say(&format!("{}: {}", it.0, it.1));
                                }
                                self.screen = Screen::Settings { cat, sel };
                            }
                        }
                        Key::Backspace | Key::Escape => {
                            self.sfx(SfxKind::Back);
                            let c = cat.saturating_sub(1).min(5);
                            self.say("Settings.");
                            self.screen = Screen::Settings { cat: 0, sel: c };
                        }
                        _ => self.screen = Screen::Settings { cat, sel },
                    }
                }
            }
            Screen::BannerPick { sel } => {
                let Some(d) = &self.data else {
                    self.screen = Screen::Home { sel: 0 };
                    return;
                };
                let games = d.library.clone();
                let len = games.len() + 1;
                let mut sel = sel.min(len - 1);
                match k {
                    Key::Up => {
                        sel = (sel + len - 1) % len;
                        self.sfx(SfxKind::Move);
                        let label = if sel == games.len() { "Back".to_string() } else { games[sel].title.clone() };
                        self.say(&label);
                        self.screen = Screen::BannerPick { sel };
                    }
                    Key::Down => {
                        sel = (sel + 1) % len;
                        self.sfx(SfxKind::Move);
                        let label = if sel == games.len() { "Back".to_string() } else { games[sel].title.clone() };
                        self.say(&label);
                        self.screen = Screen::BannerPick { sel };
                    }
                    Key::Enter => {
                        self.sfx(SfxKind::Select);
                        if sel == games.len() {
                            self.say("Settings.");
                            self.screen = Screen::Settings { cat: 4, sel: 5 };
                        } else {
                            let g = &games[sel];
                            self.say("Type the full path of a banner image, then press Enter. Leave it empty to remove the banner.");
                            self.screen = Screen::Input {
                                title: format!("Banner image path for {}", g.title),
                                value: g.banner.clone(),
                                action: InputAct::BannerFor(sel),
                            };
                        }
                    }
                    Key::Backspace | Key::Escape => {
                        self.sfx(SfxKind::Back);
                        self.say("Settings.");
                        self.screen = Screen::Settings { cat: 4, sel: 5 };
                    }
                    _ => self.screen = Screen::BannerPick { sel },
                }
            }
            Screen::Downloads { sel } => {
                let len = self.downloads.len();
                let mut sel = if len == 0 { 0 } else { sel.min(len - 1) };
                match k {
                    Key::Up => {
                        if len > 0 {
                            sel = (sel + len - 1) % len;
                            self.sfx(SfxKind::Move);
                            self.say_download(sel);
                        }
                        self.screen = Screen::Downloads { sel };
                    }
                    Key::Down => {
                        if len > 0 {
                            sel = (sel + 1) % len;
                            self.sfx(SfxKind::Move);
                            self.say_download(sel);
                        }
                        self.screen = Screen::Downloads { sel };
                    }
                    Key::R => {
                        self.poll_steam_downloads();
                        self.say("Downloads refreshed.");
                        self.screen = Screen::Downloads { sel };
                    }
                    Key::Backspace | Key::Escape => {
                        self.sfx(SfxKind::Back);
                        self.say("Home menu.");
                        self.screen = Screen::Home { sel: 0 };
                        self.announce_home(0);
                    }
                    _ => self.screen = Screen::Downloads { sel },
                }
            }
            Screen::Input { title, mut value, action } => {
                let mut done = None;
                match k {
                    Key::Enter => {
                        self.sfx(SfxKind::Select);
                        let v = value.clone();
                        self.apply_input(action.clone(), v);
                        done = Some(action.clone());
                    }
                    Key::Backspace => {
                        if !value.is_empty() {
                            value.pop();
                        } else {
                            done = Some(action.clone());
                        }
                    }
                    Key::Escape => {
                        self.sfx(SfxKind::Back);
                        done = Some(action.clone());
                    }
                    _ => {
                        if let Some(ch) = key_char(k, shift) {
                            if value.len() < 300 {
                                value.push(ch);
                            }
                        }
                    }
                }
                match done {
                    None => self.screen = Screen::Input { title, value, action },
                    Some(act) => match act {
                        InputAct::BannerFor(_) => {
                            self.say("Settings.");
                            self.screen = Screen::Settings { cat: 4, sel: 5 };
                        }
                        InputAct::CloudUrl => {
                            self.say("Settings.");
                            self.screen = Screen::Settings { cat: 2, sel: 3 };
                        }
                        InputAct::YtdlpPath => {
                            self.say("Settings.");
                            self.screen = Screen::Settings { cat: 6, sel: 4 };
                        }
                        InputAct::AccountUsername | InputAct::AccountPassword => {
                            self.screen = Screen::AccountSettings { sel: 0 };
                        }
                        InputAct::FriendCode => {}
                        _ => {
                            self.say("Settings.");
                            self.screen = Screen::Settings { cat: 0, sel: 0 };
                        }
                    },
                }
            }
            Screen::Confirm { msg, action, yes } => {
                let mut yes = yes;
                match k {
                    Key::Left | Key::Right => {
                        yes = !yes;
                        self.sfx(SfxKind::Move);
                        self.say(if yes { "Yes" } else { "No" });
                        self.screen = Screen::Confirm { msg, action, yes };
                    }
                    Key::Enter => {
                        self.sfx(SfxKind::Select);
                        self.do_confirm(action, yes);
                    }
                    Key::Backspace | Key::Escape => {
                        self.do_confirm(action, false);
                    }
                    _ => self.screen = Screen::Confirm { msg, action, yes },
                }
            }
            Screen::Message { title, body } => match k {
                Key::Enter | Key::Backspace | Key::Escape => {
                    self.sfx(SfxKind::Back);
                    self.screen = Screen::Home { sel: 0 };
                    self.announce_home(0);
                }
                _ => self.screen = Screen::Message { title, body },
            },
        }
    }

    fn screen_is_placeholder(&self) -> bool {
        matches!(&self.screen, Screen::Choose { sel: 0 }) && self.mode.is_some()
    }

    fn say_search_item(&self, items: &[SearchItem], sel: usize) {
        if let Some(it) = items.get(sel) {
            self.say(&format!("{} of {}. {}. {}", sel + 1, items.len(), it.title, it.detail));
        }
    }

    fn say_download(&self, sel: usize) {
        if let Some(d) = self.downloads.get(sel) {
            self.say(&format!(
                "{}. {} from {}. {} percent. {}",
                sel + 1,
                d.title,
                d.source,
                d.percent as i32,
                d.status
            ));
        }
    }

    fn install_search_item(&mut self, item: SearchItem) {
        match item.source.as_str() {
            "steam" => {
                let entry = GameEntry {
                    id: format!("steam-{}", item.id),
                    title: item.title.clone(),
                    source: "steam".into(),
                    source_id: item.id.clone(),
                    launch: format!("steam://rungameid/{}", item.id),
                    banner: String::new(),
                    installed: false,
                };
                self.add_game(entry, &item.banner);
                self.say(&format!("Added {}.", item.title));
                self.start_steam_install(&item.id, &item.title);
                self.screen = Screen::Shop { sel: 0 };
                let _ = &item;
                // return to shop but keep selection on the search source
                if let Screen::Shop { .. } = self.screen {
                    let n = self.shop_items().len();
                    let sel = match item.source.as_str() {
                        "steam" => 0.min(n - 1),
                        "epic" => 1.min(n - 1),
                        _ => 2.min(n - 1),
                    };
                    self.screen = Screen::Shop { sel };
                }
            }
            "epic" => {
                let slug = item.id.clone();
                let entry = GameEntry {
                    id: format!("epic-{}", slug),
                    title: item.title.clone(),
                    source: "epic".into(),
                    source_id: slug.clone(),
                    launch: String::new(),
                    banner: String::new(),
                    installed: false,
                };
                self.add_game(entry, &item.banner);
                self.say(&format!("Added {}.", item.title));
                self.start_epic_install(&slug, &item.title);
                self.screen = Screen::Shop { sel: 1 };
            }
            "itch" => {
                let entry = GameEntry {
                    id: format!("itch-{}", item.id),
                    title: item.title.clone(),
                    source: "itch".into(),
                    source_id: item.url.clone(),
                    launch: String::new(),
                    banner: String::new(),
                    installed: false,
                };
                self.add_game(entry, &item.banner);
                self.say(&format!("Added {}.", item.title));
                self.start_itch_install(&item.id, &item.title, &item.url);
                self.screen = Screen::Shop { sel: 2 };
            }
            _ => {}
        }
    }

    /// All games in the cwinsole Games list: the two built-in games, plus plugin games when plugins are on.
    fn free_games(&self) -> Vec<FreeGame> {
        free_games_list(&self.root, self.cfg.plugins_enabled)
    }

    fn start_free_install(&mut self, g: &FreeGame) {
        let Some(m) = self.mode else { return };
        let dir = m.downloads_dir(&self.root);
        let _ = fs::create_dir_all(&dir);
        let dest = dir.join(&g.file);
        let id = format!("free-{}", g.id);
        if let Some(d) = self.downloads.iter_mut().find(|d| d.id == id) {
            d.percent = 0.0;
            d.done = false;
            d.ok = false;
            d.status = "Starting download...".into();
        } else {
            self.downloads.push(DownloadItem {
                id: id.clone(),
                title: g.title.clone(),
                source: g.source.clone(),
                appid: g.id.clone(),
                percent: 0.0,
                status: "Starting download...".into(),
                done: false,
                ok: false,
            });
        }
        let entry = GameEntry {
            id: id.clone(),
            title: g.title.clone(),
            source: g.source.clone(),
            source_id: g.id.clone(),
            launch: dest.to_string_lossy().to_string(),
            banner: g.banner.clone(),
            installed: false,
        };
        self.add_game(entry, "");
        self.toast_msg(&format!("Downloading {}...", g.title));
        self.say(&format!("Downloading {}. It will show on the home menu when it is ready.", g.title));
        net::spawn_file_install(
            g.url.clone(),
            g.local.clone(),
            dest,
            self.tx.clone(),
            id,
            g.title.clone(),
        );
    }

    fn shop_summary(&self) -> String {
        let s = self.data.as_ref().map(|d| d.settings.clone()).unwrap_or_default();
        let mut parts = Vec::new();
        if s.use_steam {
            parts.push("Steam");
        }
        if s.use_epic {
            parts.push("Epic Games");
        }
        if s.use_itch {
            parts.push("itch.io");
        }
        if s.use_manual {
            parts.push("manual add");
        }
        if parts.is_empty() {
            format!("No sources are on. Run {} setup.", self.shop_word())
        } else {
            format!("Sources: {}.", parts.join(", "))
        }
    }

    fn mii_png_path(&self, name: &str) -> PathBuf {
        let dir = self
            .mode
            .map(|m| m.miis_dir(&self.root))
            .unwrap_or_else(|| self.root.join("data/miis"));
        dir.join(format!("{}.png", sanitize(name)))
    }

    fn save_mii_png(&self, name: &str, skin: u8, hair: u8, hair_color: u8, eye: u8, shirt: u8) -> Result<PathBuf, String> {
        let mut c = Canvas::new(512, 512);
        c.gradient_v(rgb(230, 240, 250), rgb(170, 200, 230));
        draw_mii_art(
            &mut c,
            0,
            0,
            512,
            MII_SKIN[skin as usize % MII_SKIN.len()],
            hair,
            MII_HAIR[hair_color as usize % MII_HAIR.len()],
            MII_EYE[eye as usize % MII_EYE.len()],
            MII_SHIRT[shirt as usize % MII_SHIRT.len()],
        );
        let path = self.mii_png_path(if name.trim().is_empty() { "Mii" } else { name });
        if let Some(d) = path.parent() {
            let _ = fs::create_dir_all(d);
        }
        let mut rgba = Vec::with_capacity(c.w * c.h * 4);
        for p in &c.buf {
            rgba.push(((p >> 16) & 255) as u8);
            rgba.push(((p >> 8) & 255) as u8);
            rgba.push((p & 255) as u8);
            rgba.push(255);
        }
        image::save_buffer_with_format(
            &path,
            &rgba,
            c.w as u32,
            c.h as u32,
            image::ColorType::Rgba8,
            image::ImageFormat::Png,
        )
        .map_err(|e| format!("Could not save picture: {}", e))?;
        Ok(path)
    }

    // ---------------- update loop ----------------

    fn update(&mut self) {
        self.tick += 1;
        self.sfx_ctx = sfx_ctx_for(&self.screen);
        // Music context: 0 mode chooser, 1 home menu playlist, 2 eShop soundtrack,
        // 3 first-time setup playlist (the console's setup or boot music).
        let desired_ctx: u8 = if self.mode.is_none() {
            0
        } else if matches!(self.screen, Screen::Setup { .. }) {
            3
        } else if matches!(self.screen, Screen::ChannelLaunch { .. }) {
            4
        } else if matches!(
            self.screen,
            Screen::Settings { .. } | Screen::BannerPick { .. } | Screen::Input { .. } | Screen::InternetSettings { .. }
        ) {
            5
        } else if matches!(self.screen, Screen::AccountSettings { .. }) {
            6
        } else if matches!(
            self.screen,
            Screen::ShopWizard { .. }
                | Screen::Shop { .. }
                | Screen::FreeShop { .. }
                | Screen::PluginStore { .. }
                | Screen::Popular { .. }
                | Screen::Search { .. }
                | Screen::ManualForm { .. }
        ) {
            2
        } else {
            1
        };
        // Setup music phase: on the 3DS the music changes as you go through the steps.
        // Steps before the account use "System - Initial Setup"; the account steps use the
        // Nintendo Network ID Settings Setup Phase tracks; the last step plays the account jingle.
        let mut phase: u8 = 0;
        if let (Screen::Setup { step, acct, .. }, Some(m)) = (&self.screen, self.mode) {
            if m == Mode::ThreeDs {
                let steps = setup_steps(m);
                if let Some(st) = steps.get(*step) {
                    phase = match st {
                        SetupStep::AccountId | SetupStep::AccountType => 1,
                        SetupStep::AccountForm => 2,
                        SetupStep::Pin => 3,
                        SetupStep::Complete if *acct == 1 => 4,
                        _ => 0,
                    };
                }
            }
        }
        if desired_ctx != self.music_ctx || phase != self.music_phase {
            self.music_ctx = desired_ctx;
            self.music_phase = phase;
            let mode = self.mode;
            let list = match desired_ctx {
                4 => if self.channel_track.is_empty() { self.setup_tracks.clone() } else { self.channel_track.clone() },
                6 => if self.account_tracks.is_empty() { self.settings_tracks.clone() } else { self.account_tracks.clone() },
                5 => self.settings_tracks.clone(),
                3 => {
                    let mut l: Vec<PathBuf> = Vec::new();
                    if let Some(m) = mode {
                        if m == Mode::ThreeDs {
                            if phase > 0 {
                                if let Some(p) = sfx::setup_phase_track(&self.home_tracks, m, phase) {
                                    l.push(p);
                                }
                            } else if let Some(p) = sfx::initial_setup_track(&self.home_tracks) {
                                l.push(p);
                            }
                            if l.is_empty() {
                                l = self.setup_tracks.clone();
                            }
                        } else {
                            l = self.setup_tracks.clone();
                        }
                    }
                    if l.is_empty() {
                        l = self.setup_tracks.clone();
                    }
                    l
                }
                2 => self.eshop_tracks.clone(),
                1 => self.home_tracks.clone(),
                _ => Vec::new(),
            };
            self.audio.set_playlist(list, 0);
        }
        self.audio.tick();
        let msgs: Vec<BgMsg> = self.rx.try_iter().collect();
        for m in msgs {
            match m {
                BgMsg::Search { source, query, items, error } => {
                    let matches = match &mut self.screen {
                        Screen::Search { source: s, query: q, .. } => *s == source && *q == query,
                        _ => false,
                    };
                    if matches {
                        if let Screen::Search { items: cur, loading, error: e, sel, focus, .. } = &mut self.screen {
                            *cur = items;
                            *loading = false;
                            *e = error.clone();
                            *sel = 0;
                            *focus = 0;
                            if !error.is_empty() {
                                self.nvda.speak(&format!("Search error. {}", error));
                            } else {
                                let n = cur.len();
                                if n == 0 {
                                    self.nvda.speak("No games found. Try another name.");
                                } else {
                                    self.nvda.speak(&format!(
                                        "{} results for {}. Press Down to see them, then Enter to add the selected game.",
                                        n, query
                                    ));
                                }
                            }
                        }
                    }
                }
                BgMsg::Weather(r) => {
                    if let Screen::Weather { info, error, loading } = &mut self.screen {
                        *loading = false;
                        match r {
                            Ok(w) => {
                                let s = Self::weather_summary(&w);
                                *info = Some(w);
                                error.clear();
                                self.nvda.speak(&format!("Weather loaded. {}", s));
                            }
                            Err(e) => {
                                *error = e.clone();
                                self.nvda.speak(&format!("Weather failed. {}", e));
                            }
                        }
                    }
                }
                BgMsg::Progress { id, percent, status } => {
                    if let Some(d) = self.downloads.iter_mut().find(|d| d.id == id) {
                        d.percent = percent;
                        d.status = status;
                    }
                }
                BgMsg::Banner { game_id, path } => {
                    if let Some(m) = self.mode {
                        if let Some(d) = &mut self.data {
                            if let Some(g) = d.library.iter_mut().find(|g| g.id == game_id) {
                                if !g.banner.is_empty() {
                                    d.save(m, &self.root);
                                }
                            }
                        }
                    }
                    let p = PathBuf::from(&path);
                    if p.is_file() {
                        if let Some(img) = draw::load_image(&p, 520, 300) {
                            self.banners.insert(game_id.clone(), img);
                        }
                    }
                    let _ = path;
                }
                BgMsg::Done { id, ok, msg } => {
                    let mut title = String::new();
                    if let Some(d) = self.downloads.iter_mut().find(|d| d.id == id) {
                        d.done = true;
                        d.ok = ok;
                        d.status = msg.clone();
                        if ok {
                            d.percent = 100.0;
                        }
                        title = d.title.clone();
                    }
                    let mut lib_title = String::new();
                    if ok {
                        if let Some(d) = &mut self.data {
                            if let Some(g) = d.library.iter_mut().find(|g| g.id == id) {
                                g.installed = true;
                                lib_title = g.title.clone();
                            }
                        }
                    }
                    if ok && !title.is_empty() {
                        if let Some(d) = &mut self.data {
                            d.notify(format!("{} finished installing.", title));
                        }
                        self.save_mode();
                    }
                    if ok && !lib_title.is_empty() {
                        self.unlock_achievement("first-download", "First download");
                        self.load_banners();
                        let m = format!("{} is ready. Find it on the home menu and press Enter to play.", lib_title);
                        self.toast_msg(&m);
                        self.nvda.speak(&m);
                    } else {
                        self.toast_msg(&msg);
                        self.nvda.speak(&msg);
                    }
                    if ok {
                        self.sfx(SfxKind::Done);
                    } else {
                        self.sfx(SfxKind::Back);
                    }
                }
                BgMsg::NetTest(ok) => {
                    if let Screen::Setup { net, .. } = &mut self.screen {
                        if *net == 1 {
                            *net = if ok { 2 } else { 3 };
                            self.nvda.speak(if ok {
                                "Connection test successful. Press Enter to continue."
                            } else {
                                "Connection test failed. Press Enter to continue without Internet, or press R to try again."
                            });
                        }
                    }
                }
                BgMsg::NetCheck(ok) => {
                    let m = if ok { "Internet connection test successful." } else { "Internet connection test failed. Check your Wi-Fi or Ethernet." };
                    self.sfx(if ok { SfxKind::Done } else { SfxKind::Error });
                    self.toast_msg(m);
                    self.say(m);
                }
                BgMsg::Log(s) => {
                    self.toast_msg(&s);
                }
                BgMsg::Cloud(ev) => match ev {
                    CloudEvent::Auth { mode, result } => {
                        self.cloud_busy = false;
                        match result {
                            Ok(a) => {
                                if let Some(d) = &mut self.data {
                                    d.settings.cloud_email = a.email.clone();
                                    d.settings.cloud_token = a.token.clone();
                                    d.settings.cloud_friend_code = a.friend_code.clone();
                                }
                                self.save_mode();
                                let msg = format!("Signed in as {}. Friend code {}.", a.username, a.friend_code);
                                self.toast_msg(&msg);
                                self.say(&msg);
                                let base = self.cfg.cloud_url.clone();
                                let token = a.token.clone();
                                let ids: Vec<String> = self.data.as_ref().and_then(|d| d.current().map(|p| p.achievements.clone())).unwrap_or_default();
                                std::thread::spawn(move || {
                                    for id in ids {
                                        let title = id.replace('-', " ");
                                        let _ = cloud::push_achievement(&base, &token, &id, &title);
                                    }
                                });
                                if matches!(self.screen, Screen::CloudAuth { .. }) {
                                    let _ = mode;
                                    self.screen = Screen::AccountSettings { sel: 0 };
                                } else if let Screen::Setup { step, acct, abusy, afield, err: serr, .. } = &mut self.screen {
                                    *abusy = false;
                                    *afield = 0;
                                    serr.clear();
                                    if *acct == 1 {
                                        let total = self.mode.map(|mm| setup_steps(mm).len()).unwrap_or(1);
                                        if *step + 1 < total {
                                            *step += 1;
                                        }
                                    }
                                    let copy = match &self.screen {
                                        Screen::Setup { step, lang, region, aspect, name, account_id, acct, email, pass, pin, pin2, net, .. } => {
                                            Some((*step, *lang, *region, *aspect, name.clone(), account_id.clone(), *acct, email.clone(), pass.clone(), pin.clone(), pin2.clone(), *net))
                                        }
                                        _ => None,
                                    };
                                    if let (Some((step, lang, region, aspect, name, account_id, acct, email, pass, pin, pin2, net)), Some(mm)) = (copy, self.mode) {
                                        let msg = self.setup_say(mm, step, lang, region, aspect, &name, &account_id, acct, &email, &pass, &pin, &pin2, net);
                                        self.say(&msg);
                                    }
                                }
                            }
                            Err(e) => {
                                self.sfx(SfxKind::Error);
                                if let Screen::CloudAuth { busy, err, .. } = &mut self.screen {
                                    *busy = false;
                                    *err = e.clone();
                                } else if let Screen::Setup { abusy, err, .. } = &mut self.screen {
                                    *abusy = false;
                                    *err = e.clone();
                                }
                                self.say(&e);
                            }
                        }
                    }
                    CloudEvent::Chat(list) => {
                        self.cloud_busy = false;
                        if let Screen::Chat { loading, err, .. } = &mut self.screen {
                            *loading = false;
                            *err = String::new();
                        }
                        for m in list {
                            self.chat_since = self.chat_since.max(m.at);
                            if !self.chat_msgs.iter().any(|x| x.id == m.id && x.at == m.at) {
                                self.chat_msgs.push(m);
                            }
                        }
                        if self.chat_msgs.len() > 200 {
                            let cut = self.chat_msgs.len() - 200;
                            self.chat_msgs.drain(0..cut);
                        }
                    }
                    CloudEvent::ChatErr(e) => {
                        self.cloud_busy = false;
                        if let Screen::Chat { loading, err, .. } = &mut self.screen {
                            *loading = false;
                            *err = e;
                        }
                    }
                    CloudEvent::ChatSent(Ok(m)) => {
                        self.cloud_busy = false;
                        if m.at > 0 {
                            self.chat_since = self.chat_since.max(m.at);
                        }
                        if !self.chat_msgs.iter().any(|x| x.id == m.id && x.at == m.at) {
                            self.chat_msgs.push(m);
                        }
                        self.sfx(SfxKind::Notify);
                        self.say("Message sent.");
                    }
                    CloudEvent::ChatSent(Err(e)) => {
                        self.cloud_busy = false;
                        self.sfx(SfxKind::Error);
                        if let Screen::Chat { err, .. } = &mut self.screen {
                            *err = e.clone();
                        }
                        self.say(&e);
                    }
                    CloudEvent::Friends(res) => {
                        self.cloud_busy = false;
                        match res {
                            Ok(list) => {
                                self.friends = list;
                                if let Screen::Friends { loading, err, .. } = &mut self.screen {
                                    *loading = false;
                                    *err = String::new();
                                }
                                if let Screen::Friends { sel, .. } = &self.screen {
                                    let sel = *sel;
                                    if !self.friends.is_empty() {
                                        self.say_friend(sel);
                                    }
                                }
                            }
                            Err(e) => {
                                self.sfx(SfxKind::Error);
                                if let Screen::Friends { loading, err, .. } = &mut self.screen {
                                    *loading = false;
                                    *err = e.clone();
                                }
                                self.say(&e);
                            }
                        }
                    }
                    CloudEvent::Deleted(res) => {
                        self.cloud_busy = false;
                        match res {
                            Ok(()) => {
                                if let Some(d) = &mut self.data {
                                    d.settings.cloud_email.clear();
                                    d.settings.cloud_token.clear();
                                    d.settings.cloud_friend_code.clear();
                                }
                                self.friends.clear();
                                self.save_mode();
                                self.sfx(SfxKind::Notify);
                                let m = "Your cwinsole Network account was deleted.";
                                self.toast_msg(m);
                                self.say(m);
                                if matches!(self.screen, Screen::AccountSettings { .. }) {
                                    self.screen = Screen::AccountSettings { sel: 0 };
                                }
                            }
                            Err(e) => {
                                self.cloud_busy = false;
                                self.sfx(SfxKind::Error);
                                self.toast_msg(&e);
                                self.say(&e);
                            }
                        }
                    }
                    CloudEvent::Msg(s) => {
                        self.toast_msg(&s);
                        self.say(&s);
                    }
                },
                BgMsg::PluginStore(res) => match res {
                    Ok(list) => {
                        let n = list.len();
                        self.plugin_store = list;
                        if let Screen::PluginStore { loading, err, sel, .. } = &mut self.screen {
                            *loading = false;
                            err.clear();
                            if *sel >= n && n > 0 {
                                *sel = n - 1;
                            }
                        }
                        self.say(&format!("Plugin Store. {} plugins. Up and Down to choose, Enter to install.", n));
                    }
                    Err(e) => {
                        self.sfx(SfxKind::Error);
                        if let Screen::PluginStore { loading, err, .. } = &mut self.screen {
                            *loading = false;
                            *err = e.clone();
                        }
                        self.say(&format!("Plugin Store failed. {}", e));
                    }
                },
                BgMsg::VoiceIncoming(res) => match res {
                    Ok(Some((id, from))) => {
                        self.incoming_call = Some((id, from.clone()));
                        self.sfx(SfxKind::Notify);
                        self.say(&format!("Incoming voice call from {}. Press Y to answer or N to decline.", from));
                        self.toast_msg(&format!("Incoming call from {}. Y: answer   N: decline", from));
                    }
                    _ => {}
                },
                BgMsg::VoiceEvent(msg) => {
                    if let Some(reason) = msg.strip_prefix("CALL_ENDED:") {
                        let speak = reason.to_string();
                        self.voice_active = None;
                        if matches!(self.screen, Screen::VoiceCall { .. }) {
                            self.screen = Screen::Friends { sel: 0, loading: false, err: String::new() };
                        }
                        if !speak.is_empty() {
                            self.toast_msg(&speak);
                            self.say(&speak);
                        }
                    } else if !msg.is_empty() {
                        self.toast_msg(&msg);
                        self.say(&msg);
                    }
                }
                BgMsg::VoiceStarted(res) => match res {
                    Ok((id, to)) => {
                        self.say(&format!("Calling {}. Press Escape to hang up.", to));
                        self.screen = Screen::VoiceCall { friend: to.clone(), status: "Ringing...".into() };
                        self.start_voice(id, to, true);
                    }
                    Err(e) => {
                        self.sfx(SfxKind::Error);
                        let m = format!("Call failed. {}", e);
                        self.toast_msg(&m);
                        self.say(&m);
                    }
                },
                BgMsg::VoiceAccepted(id, from) => {
                    self.start_voice(id, from, false);
                }
                BgMsg::OnlineInvites(res) => match res {
                    Ok(list) => {
                        let n = list.len();
                        if let Screen::Online { invites, .. } = &mut self.screen {
                            *invites = list;
                        }
                        if n > 0 {
                            self.say(&format!("Online games. {} invitations. Up and Down to choose.", n));
                        }
                    }
                    Err(e) => {
                        if let Screen::Online { msg, .. } = &mut self.screen {
                            *msg = e.clone();
                        }
                        self.say(&format!("Could not get invitations. {}", e));
                    }
                },
                BgMsg::OnlineCreated(res) => match res {
                    Ok(r) => {
                        let code = r.code.clone();
                        let game = r.game.clone();
                        if let Screen::Online { room, sel, busy, msg, .. } = &mut self.screen {
                            *room = Some(r);
                            *sel = 0;
                            *busy = false;
                            msg.clear();
                        }
                        self.sfx(SfxKind::Notify);
                        self.say(&format!("Room made. {} Share room code {}. Waiting for your friend to join. Press Escape to leave the room.", if game == "c4" { "Connect Four." } else { "Tic Tac Toe." }, code));
                    }
                    Err(e) => {
                        self.sfx(SfxKind::Error);
                        if let Screen::Online { busy, msg, .. } = &mut self.screen {
                            *busy = false;
                            *msg = e.clone();
                        }
                        self.say(&e);
                    }
                },
                BgMsg::OnlineRoom(res) => match res {
                    Ok(r) => {
                        let old = if let Screen::Online { room, busy, msg, sel, .. } = &mut self.screen {
                            let old = room.clone();
                            let changed_room = old.as_ref().map(|o| o.code != r.code).unwrap_or(true);
                            *room = Some(r.clone());
                            *busy = false;
                            msg.clear();
                            if changed_room {
                                *sel = 0;
                            }
                            old
                        } else {
                            None
                        };
                        let old_status = old.as_ref().map(|o| o.status.clone()).unwrap_or_default();
                        let old_turn = old.as_ref().map(|o| o.turn.clone()).unwrap_or_default();
                        let gname = if r.game == "c4" { "Connect Four" } else { "Tic Tac Toe" };
                        if r.status == "playing" && old_status == "waiting" && r.turn != r.you {
                            self.sfx(SfxKind::Notify);
                            self.say(&format!("{} started. You are {}. It is your turn. Arrows move, Enter places your mark.", gname, if r.you == "host" { "X" } else { "O" }));
                        } else if r.status == "host_won" || r.status == "guest_won" || r.status == "draw" {
                            if r.status != old_status {
                                let won = (r.status == "host_won" && r.you == "host") || (r.status == "guest_won" && r.you == "guest");
                                self.sfx(if won { SfxKind::Done } else { SfxKind::Error });
                                self.say(if r.status == "draw" { "The game is a draw. Press Enter to leave the room." } else if won { "You win! Press Enter to leave the room." } else { "You lose. Press Enter to leave the room." });
                            }
                        } else if r.status == "playing" && r.turn == r.you && (old_turn != r.turn || old_status != r.status) {
                            self.sfx(SfxKind::Notify);
                            self.say("Your turn.");
                        }
                    }
                    Err(e) => {
                        self.sfx(SfxKind::Error);
                        if let Screen::Online { busy, msg, room, .. } = &mut self.screen {
                            *busy = false;
                            *msg = e.clone();
                            if e.contains("not found") || e.contains("closed") {
                                *room = None;
                            }
                        }
                        self.say(&e);
                    }
                },
                BgMsg::Update(res) => match res {
                    Ok(Some(rel)) => {
                        self.sfx(SfxKind::Notify);
                        let msg = format!(
                            "cwinsole {} is available. Do you want to download and install it now? cwinsole closes and starts again after the update.",
                            rel.version
                        );
                        self.say(&msg);
                        self.screen = Screen::Confirm { msg, action: ConfirmAct::InstallUpdate(rel), yes: true };
                    }
                    Ok(None) => {
                        let msg = format!("cwinsole is up to date. Version {}.", update::CURRENT);
                        self.toast_msg(&msg);
                        self.say(&msg);
                    }
                    Err(e) => {
                        self.sfx(SfxKind::Error);
                        let msg = format!("Update check failed. {}", e);
                        self.toast_msg(&msg);
                        self.say(&msg);
                    }
                },
                BgMsg::UpdateInstalling(res) => match res {
                    Ok(()) => {
                        self.say("Update installed. cwinsole starts again now.");
                        self.quit = true;
                    }
                    Err(e) => {
                        self.sfx(SfxKind::Error);
                        let msg = format!("Update failed. {}", e);
                        self.toast_msg(&msg);
                        self.say(&msg);
                    }
                },
                BgMsg::YtSearch { query, items, error } => {
                    let mut speak = String::new();
                    let mut failed = false;
                    if let Screen::YtSearch { query: q, items: cur, sel, loading, error: e, .. } = &mut self.screen {
                        if *q == query {
                            *cur = items;
                            *loading = false;
                            *e = error.clone();
                            *sel = 0;
                            if error.is_empty() {
                                if let Some(v) = cur.first() {
                                    speak = format!("{} videos found for {}. First: {}. Press Down to see the results, Enter to play, F to add to favorites, R to search again.", cur.len(), query, v.title);
                                }
                            } else {
                                speak = format!("YouTube search failed. {}", error);
                                failed = true;
                            }
                        }
                    }
                    if failed {
                        self.sfx(SfxKind::Error);
                        self.toast_msg(&speak);
                    }
                    if !speak.is_empty() {
                        self.say(&speak);
                    }
                }
                BgMsg::YtProgress { id: _, percent } => {
                    let title = if self.yt_title.is_empty() { "video".to_string() } else { self.yt_title.clone() };
                    self.toast_msg(&format!("Getting {}: {:.0}%", title, percent));
                }
                BgMsg::YtDone { id: _, title, result } => match result {
                    Ok(path) => {
                        self.yt_title = title;
                        self.sfx(SfxKind::Notify);
                        self.yt_start_player(&path);
                    }
                    Err(e) => {
                        self.sfx(SfxKind::Error);
                        self.toast_msg(&e);
                        self.say(&e);
                    }
                },
            }
        }
        if self.tick % 15 == 0 {
            self.poll_steam_downloads();
        }
        if self.tick % 60 == 0 && matches!(self.screen, Screen::Chat { loading: false, .. }) {
            self.refresh_chat();
        }
        if self.tick % 60 == 0 && self.incoming_call.is_none() && self.voice_active.is_none() {
            self.poll_incoming_call();
        }
        if self.tick % 30 == 0 {
            if let Screen::Online { room: Some(r), busy: false, .. } = &self.screen {
                if r.status == "waiting" || r.status == "playing" {
                    if let Some((base, token)) = self.cloud_signed_in() {
                        let (code, tx) = (r.code.clone(), self.tx.clone());
                        std::thread::spawn(move || {
                            let res = cloud::room_get(&base, &token, &code);
                            let _ = tx.send(BgMsg::OnlineRoom(res));
                        });
                    }
                }
            }
        }
        // The video window was closed: turn the console music back on.
        if let Some(child) = &mut self.yt_child {
            if let Ok(Some(_)) = child.try_wait() {
                self.yt_child = None;
                self.apply_audio_settings();
                self.say("Video finished.");
                self.toast_msg("Video finished.");
            }
        }
        if self.tick > self.toast_until {
            self.toast.clear();
        }
    }

    fn poll_incoming_call(&mut self) {
        if self.cloud_busy {
            return;
        }
        let Some((base, token)) = self.cloud_signed_in() else { return };
        self.cloud_busy = true;
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let r = cloud::voice_incoming(&base, &token);
            let _ = tx.send(BgMsg::VoiceIncoming(r));
        });
    }

    fn start_voice(&mut self, id: String, friend: String, is_caller: bool) {
        self.stop_voice();
        let Some((base, token)) = self.cloud_signed_in() else {
            self.say("Sign in to cwinsole Network to use voice calls.");
            return;
        };
        if is_caller {
            self.screen = Screen::VoiceCall { friend, status: "Ringing...".into() };
        } else {
            self.screen = Screen::VoiceCall { friend, status: "Connected".into() };
        }
        self.voice_active = Some(voice::start(base, token, id, is_caller, self.tx.clone()));
    }

    fn stop_voice(&mut self) {
        if let Some(h) = self.voice_active.take() {
            h.stop.store(true, std::sync::atomic::Ordering::Relaxed);
        }
    }

    fn yt_say_item(&self, items: &[YtVideo], sel: usize) {
        if let Some(v) = items.get(sel) {
            let mut s = format!("{} of {}. {}", sel + 1, items.len(), v.title);
            if !v.channel.is_empty() {
                s.push_str(&format!(" By {}.", v.channel));
            }
            let dur = youtube::format_duration(v.duration);
            if !dur.is_empty() {
                s.push_str(&format!(" Length {}.", dur));
            }
            let views = youtube::format_views(v.views);
            if !views.is_empty() {
                s.push_str(&format!(" {}.", views));
            }
            self.say(&s);
        }
    }

    fn yt_home_say(&self, sel: usize, favs: usize, hist: usize) {
        let s = match sel {
            0 => "Search YouTube. Find videos to watch.".to_string(),
            1 => format!("Favorites. {} videos.", favs),
            2 => format!("History. {} videos.", hist),
            _ => "Back to home.".to_string(),
        };
        self.say(&s);
    }

    /// Play a YouTube video: use the saved copy when there is one, else download it with yt-dlp.
    fn yt_play(&mut self, v: YtVideo) {
        self.yt_store.add_history(&v);
        self.yt_store.save(&self.root);
        let cache = youtube::video_path(&self.root, &v.id);
        if cache.is_file() && fs::metadata(&cache).map(|m| m.len() > 10_000).unwrap_or(false) {
            self.yt_title = v.title.clone();
            self.toast_msg(&format!("Playing {}.", v.title));
            self.yt_start_player(&cache);
            return;
        }
        let Some(ytdlp) = youtube::find_ytdlp(&self.cfg.ytdlp_path) else {
            let m = "yt-dlp was not found. Install yt-dlp (for example: scoop install yt-dlp), or set its path in Settings, Advanced, yt-dlp path.";
            self.sfx(SfxKind::Error);
            self.toast_msg(m);
            self.say(m);
            return;
        };
        self.yt_title = v.title.clone();
        let m = format!("Getting video: {}. Please wait.", v.title);
        self.sfx(SfxKind::Notify);
        self.toast_msg(&m);
        self.say(&m);
        let tx = self.tx.clone();
        let root = self.root.clone();
        let (id, title, url) = (v.id.clone(), v.title.clone(), v.url.clone());
        std::thread::spawn(move || {
            let dest = youtube::video_path(&root, &id);
            let r = youtube::download(&ytdlp, &url, &dest, &id, &title, &tx);
            let _ = tx.send(BgMsg::YtDone { id, title, result: r });
        });
    }

    fn yt_start_player(&mut self, path: &Path) {
        let ffplay = youtube::find_ffplay();
        match youtube::play(path, ffplay.as_deref()) {
            Ok(Some(child)) => {
                // Pause the console music while the video plays.
                self.audio.music = false;
                self.yt_child = Some(child);
                self.say(&format!("Playing {}. Close the video window when you are done.", self.yt_title));
                self.toast_msg(&format!("Playing {}", self.yt_title));
            }
            Ok(None) => {
                self.say(&format!("Opened {} in your video player.", self.yt_title));
                self.toast_msg(&format!("Opened {}", self.yt_title));
            }
            Err(e) => {
                self.sfx(SfxKind::Error);
                self.toast_msg(&e);
                self.say(&e);
            }
        }
    }

    // ---------------- render ----------------

    fn render(&mut self) {
        let ctx = ui::DrawCtx {
            mode: self.mode,
            data: self.data.as_ref(),
            cfg: &self.cfg,
            banners: &self.banners,
            downloads: &self.downloads,
            toast: &self.toast,
            tick: self.tick,
            music: &self.audio.now_playing,
            root: &self.root,
            chat: &self.chat_msgs,
            friends: &self.friends,
            yt_favorites: self.yt_store.favorites.len(),
            yt_history: self.yt_store.history.len(),
            yt_favorites_list: &self.yt_store.favorites,
            yt_history_list: &self.yt_store.history,
            plugin_store: &self.plugin_store,
        };
        ui::draw_screen(&mut self.canvas, &mut self.text, &ctx, &self.screen);
    }
}

fn wizard_question(step: usize) -> String {
    match step {
        0 => "Question 1 of 4. Do you have Steam installed? Use Left or Right to choose, then Enter.".to_string(),
        1 => "Question 2 of 4. Do you want to use Epic Games through Legendary? Use Left or Right, then Enter.".to_string(),
        2 => "Question 3 of 4. Do you want to search itch.io games? Use Left or Right, then Enter.".to_string(),
        _ => "Question 4 of 4. Do you want to add games manually? Use Left or Right, then Enter.".to_string(),
    }
}

fn source_label(s: &str) -> &'static str {
    match s {
        "steam" => "Steam",
        "epic" => "Epic Games",
        "itch" => "itch.io",
        _ => "the store",
    }
}

// ---------------- Mii drawing ----------------

pub(crate) const MII_SKIN: [u32; 6] = [0xFFE0BD, 0xF1C27D, 0xE0AC69, 0xC68642, 0x8D5524, 0x5C3A21];
pub(crate) const MII_HAIR: [u32; 8] = [0x2C1B10, 0x4A2E1B, 0x7A4A22, 0xB5651D, 0xD9A441, 0xE8D8A0, 0x9A9A9A, 0x3B3B3B];
pub(crate) const MII_EYE: [u32; 6] = [0x2C1B10, 0x3B6E8F, 0x2F7350, 0x4A3A8C, 0x8C3A3A, 0x111111];
pub(crate) const MII_SHIRT: [u32; 10] = [
    0xE60012, 0x0091D2, 0x00A651, 0xF5A623, 0x8E44AD, 0xFFFFFF, 0x333333, 0xFF6FA5, 0x00B8A9, 0xFDCB6E,
];

fn mii_field_say(field: usize, name: &str, skin: u8, hair: u8, hair_color: u8, eye: u8, shirt: u8) -> String {
    match field {
        0 => format!("Name: {}. Type letters to change it.", if name.is_empty() { "empty" } else { name }),
        1 => format!("Skin tone: {} of 6.", skin + 1),
        2 => format!("Hair style: {} of 5.", hair + 1),
        3 => format!("Hair color: {} of 8.", hair_color + 1),
        4 => format!("Eye color: {} of 6.", eye + 1),
        5 => format!("Shirt color: {} of 10.", shirt + 1),
        6 => "Save picture. Press Enter to save the picture.".to_string(),
        7 => "Send picture to a friend. Press Enter to export the picture.".to_string(),
        _ => "Back to home menu.".to_string(),
    }
}

pub(crate) fn draw_mii_art(c: &mut Canvas, ox: i32, oy: i32, s: i32, skin: u32, hair: u8, hair_color: u32, eye: u32, shirt: u32) {
    let f = |v: f32| -> i32 { (v * s as f32) as i32 };
    let cx = ox + s / 2;
    // body
    c.round_rect(cx - f(0.27), oy + f(0.66), f(0.54), f(0.40), f(0.12), shirt);
    // collar
    c.round_rect(cx - f(0.09), oy + f(0.64), f(0.18), f(0.10), f(0.04), 0xFFFFFF);
    // neck
    c.rect(cx - f(0.07), oy + f(0.56), f(0.14), f(0.10), lerp_shade(skin, 0.85));
    // ears
    c.round_rect(cx - f(0.28), oy + f(0.33), f(0.08), f(0.11), f(0.04), skin);
    c.round_rect(cx + f(0.20), oy + f(0.33), f(0.08), f(0.11), f(0.04), skin);
    // head
    c.round_rect(cx - f(0.24), oy + f(0.14), f(0.48), f(0.46), f(0.21), skin);
    // hair
    match hair % 5 {
        0 => {
            c.round_rect(cx - f(0.25), oy + f(0.09), f(0.50), f(0.19), f(0.11), hair_color);
            c.rect(cx - f(0.25), oy + f(0.18), f(0.05), f(0.12), hair_color);
            c.rect(cx + f(0.20), oy + f(0.18), f(0.05), f(0.12), hair_color);
        }
        1 => {
            c.round_rect(cx - f(0.25), oy + f(0.08), f(0.50), f(0.16), f(0.10), hair_color);
            c.round_rect(cx - f(0.25), oy + f(0.16), f(0.30), f(0.13), f(0.06), hair_color);
        }
        2 => {
            c.round_rect(cx - f(0.25), oy + f(0.09), f(0.50), f(0.17), f(0.10), hair_color);
            c.round_rect(cx - f(0.29), oy + f(0.18), f(0.11), f(0.34), f(0.05), hair_color);
            c.round_rect(cx + f(0.18), oy + f(0.18), f(0.11), f(0.34), f(0.05), hair_color);
        }
        3 => {
            c.round_rect(cx - f(0.25), oy + f(0.09), f(0.50), f(0.17), f(0.10), hair_color);
            for i in 0..4 {
                let sx = cx - f(0.20) + i * f(0.11);
                c.rect(sx, oy + f(0.02), f(0.05), f(0.10), hair_color);
            }
        }
        _ => {}
    }
    // eyes
    c.round_rect(cx - f(0.14), oy + f(0.31), f(0.07), f(0.09), f(0.03), 0xFFFFFF);
    c.round_rect(cx + f(0.07), oy + f(0.31), f(0.07), f(0.09), f(0.03), 0xFFFFFF);
    c.round_rect(cx - f(0.11), oy + f(0.33), f(0.04), f(0.06), f(0.02), eye);
    c.round_rect(cx + f(0.07), oy + f(0.33), f(0.04), f(0.06), f(0.02), eye);
    // cheeks
    c.round_rect(cx - f(0.20), oy + f(0.42), f(0.07), f(0.04), f(0.02), lerp_shade(skin, 0.9));
    c.round_rect(cx + f(0.13), oy + f(0.42), f(0.07), f(0.04), f(0.02), lerp_shade(skin, 0.9));
    // mouth
    c.round_rect(cx - f(0.08), oy + f(0.47), f(0.16), f(0.04), f(0.02), 0x8A3B3B);
}

pub(crate) fn lerp_shade(color: u32, t: f32) -> u32 {
    draw::lerp_color(color, 0x000000, 1.0 - t)
}

pub(crate) fn home_cols_for_test(m: Mode) -> usize {
    ui::home_cols(m)
}

pub(crate) fn home_items_for_draw(ctx: &ui::DrawCtx) -> Vec<HomeItem> {
    let mode = ctx.mode.unwrap_or(Mode::ThreeDs);
    let apps = [HomeApp::EShop, HomeApp::Weather, HomeApp::MiiMaker, HomeApp::Profiles, HomeApp::ActivityLog, HomeApp::Notifications, HomeApp::Downloads, HomeApp::Settings, HomeApp::YouTube];
    let info: [(&str, &str, u32); 9] = match mode {
        Mode::ThreeDs => [
            ("eShop", "Search Steam, Epic Games and itch.io. Add games and watch downloads.", rgb(240, 145, 0)),
            ("Weather", "Show the weather for your city.", rgb(0, 145, 210)),
            ("Mii Maker", "Make a Mii and save it as a picture.", rgb(0, 166, 81)),
            ("User Profiles", "Switch, create, edit or delete local profiles.", rgb(225, 130, 50)),
            ("Activity Log", "See launch counts and last played times.", rgb(95, 140, 220)),
            ("Notifications", "Read your messages and alerts.", rgb(90, 170, 90)),
            ("Downloads", "See download progress for Steam, Epic and itch.io games.", rgb(70, 120, 220)),
            ("System Settings", "Change sound, theme, banners, API keys, setup, and reset data.", rgb(130, 130, 145)),
            ("YouTube", "Search YouTube and watch videos. Keep favorites and history.", rgb(255, 0, 0)),
        ],
        Mode::Wii => [
            ("Wii Shop Channel", "Search Steam, Epic Games and itch.io. Add games and watch downloads.", rgb(240, 145, 0)),
            ("Forecast Channel", "Show the weather for your city.", rgb(0, 145, 210)),
            ("Mii Channel", "Make a Mii and save it as a picture.", rgb(0, 166, 100)),
            ("Users", "Switch, create, edit or delete local users.", rgb(230, 140, 60)),
            ("Today", "Activity Log. See launch counts and last played times.", rgb(110, 150, 220)),
            ("Messages", "Message Board. Read your messages and alerts.", rgb(80, 170, 160)),
            ("Downloads", "See download progress for Steam, Epic and itch.io games.", rgb(70, 120, 220)),
            ("Wii Options", "Change sound, theme, banners, API keys, setup, and reset data.", rgb(115, 130, 150)),
            ("YouTube", "Search YouTube and watch videos. Keep favorites and history.", rgb(255, 0, 0)),
        ],
        Mode::WiiU => [
            ("eShop", "Search Steam, Epic Games and itch.io. Add games and watch downloads.", rgb(240, 145, 0)),
            ("Weather", "Show the weather for your city.", rgb(0, 145, 210)),
            ("Mii Maker", "Make a Mii and save it as a picture.", rgb(0, 166, 81)),
            ("User Profiles", "Switch, create, edit or delete local profiles.", rgb(225, 130, 50)),
            ("Activity Log", "See launch counts and last played times.", rgb(95, 140, 220)),
            ("Notifications", "Read your messages and alerts.", rgb(90, 170, 90)),
            ("Downloads", "See download progress for Steam, Epic and itch.io games.", rgb(70, 120, 220)),
            ("System Settings", "Change sound, theme, banners, API keys, setup, and reset data.", rgb(130, 130, 145)),
            ("YouTube", "Search YouTube and watch videos. Keep favorites and history.", rgb(255, 0, 0)),
        ],
        Mode::Ps1 => [
            ("PlayStation Store", "Search Steam, Epic Games and itch.io. Add games and watch downloads.", rgb(240, 145, 0)),
            ("Weather", "Show the weather for your city.", rgb(0, 145, 210)),
            ("Character Maker", "Make a character and save it as a picture.", rgb(0, 166, 81)),
            ("Profiles", "Switch, create, edit or delete local profiles.", rgb(225, 130, 50)),
            ("Activity Log", "See launch counts and last played times.", rgb(95, 140, 220)),
            ("Notifications", "Read your messages and alerts.", rgb(90, 170, 90)),
            ("Downloads", "See download progress for Steam, Epic and itch.io games.", rgb(70, 120, 220)),
            ("Console Settings", "Change sound, theme, banners, API keys, setup, and reset data.", rgb(130, 130, 145)),
            ("YouTube", "Search YouTube and watch videos. Keep favorites and history.", rgb(255, 0, 0)),
        ],
    };
    let mut items: Vec<HomeItem> = Vec::new();
    for (i, (title, desc, color)) in info.iter().enumerate() {
        items.push(HomeItem { title: title.to_string(), desc: desc.to_string(), app: apps[i], color: *color });
    }
    if let Some(d) = ctx.data {
        for (i, g) in d.library.iter().enumerate() {
            let color = match g.source.as_str() {
                "steam" => rgb(27, 40, 56),
                "epic" => rgb(45, 45, 50),
                "itch" => rgb(250, 92, 92),
                _ => rgb(60, 110, 90),
            };
            items.push(HomeItem {
                title: g.title.clone(),
                desc: format!("{} game. Press Enter to launch.", g.source),
                app: HomeApp::Game(i),
                color,
            });
        }
    }
    items
}

fn mode_pos(mode: Mode) -> usize {
    Mode::ALL.iter().position(|x| *x == mode).unwrap_or(0)
}

fn profile_field_say(e: &EditProfile, field: usize) -> String {
    match field {
        0 => format!("Name: {}. Type to edit.", if e.name.is_empty() { "empty".to_string() } else { e.name.clone() }),
        1 => format!("cwinsole ID: {}. Type letters and numbers.", if e.account_id.is_empty() { "empty".to_string() } else { e.account_id.clone() }),
        2 => format!("Avatar color: {} of {}", e.color + 1, ui::PROFILE_COLORS.len()),
        3 => format!("Skin tone: {} of 6", e.skin + 1),
        4 => format!("Hair style: {} of 5", e.hair + 1),
        5 => format!("Hair color: {} of 8", e.hair_color + 1),
        6 => format!("Eye color: {} of 6", e.eye + 1),
        7 => format!("Shirt color: {} of 10", e.shirt + 1),
        8 => "Save profile".to_string(),
        _ => "Cancel".to_string(),
    }
}

// ---------------- gamepad (XInput) ----------------

// Controllers on Windows are read with XInput, the same API that Xbox controllers use.
// A controller press is sent to the app as a key press, so it works on every screen.
#[repr(C)]
struct XInputGamepad {
    buttons: u16,
    left_trigger: u8,
    right_trigger: u8,
    thumb_lx: i16,
    thumb_ly: i16,
    thumb_rx: i16,
    thumb_ry: i16,
}

#[repr(C)]
struct XInputState {
    packet_number: u32,
    gamepad: XInputGamepad,
}

type XInputGetStateFn = unsafe extern "system" fn(u32, *mut XInputState) -> u32;

struct Gamepad {
    get_state: XInputGetStateFn,
    _lib: libloading::Library,
    prev_buttons: [u16; 4],
    prev_dir: [u8; 4],
    repeat_at: Instant,
}

fn axis_key(dir: u8) -> Option<Key> {
    match dir {
        1 => Some(Key::Up),
        2 => Some(Key::Down),
        3 => Some(Key::Left),
        4 => Some(Key::Right),
        _ => None,
    }
}

impl Gamepad {
    fn new() -> Option<Gamepad> {
        let lib = unsafe {
            libloading::Library::new("xinput1_4.dll")
                .or_else(|_| libloading::Library::new("xinput9_1_0.dll"))
                .ok()?
        };
        let get_state = unsafe {
            let sym = lib.get::<XInputGetStateFn>(b"XInputGetState\0").ok()?;
            *sym
        };
        Some(Gamepad {
            get_state,
            _lib: lib,
            prev_buttons: [0; 4],
            prev_dir: [0; 4],
            repeat_at: Instant::now(),
        })
    }

    fn poll(&mut self, app: &mut App) {
        let now = Instant::now();
        for i in 0..4u32 {
            let mut st = XInputState {
                packet_number: 0,
                gamepad: XInputGamepad {
                    buttons: 0,
                    left_trigger: 0,
                    right_trigger: 0,
                    thumb_lx: 0,
                    thumb_ly: 0,
                    thumb_rx: 0,
                    thumb_ry: 0,
                },
            };
            let ok = unsafe { (self.get_state)(i, &mut st) } == 0;
            let idx = i as usize;
            if !ok {
                self.prev_buttons[idx] = 0;
                self.prev_dir[idx] = 0;
                continue;
            }
            let b = st.gamepad.buttons;
            let pressed = b & !self.prev_buttons[idx];
            self.prev_buttons[idx] = b;
            // A = Enter, B = Back, X = R, Y = Escape, Start = Enter,
            // D-pad = arrows, left stick = arrows, LB/RB = previous/next music track.
            let map: [(u16, Key); 12] = [
                (0x1000, Key::Enter),
                (0x0010, Key::Enter),
                (0x2000, Key::Backspace),
                (0x4000, Key::R),
                (0x8000, Key::Escape),
                (0x0001, Key::Up),
                (0x0002, Key::Down),
                (0x0004, Key::Left),
                (0x0008, Key::Right),
                (0x0100, Key::PageUp),
                (0x0200, Key::PageDown),
                (0x0040, Key::Enter),
            ];
            for (mask, k) in map {
                if pressed & mask != 0 {
                    app.handle_key(k, false);
                }
            }
            // Left stick moves through menus. It starts at once, then repeats while held.
            let lx = st.gamepad.thumb_lx as i32;
            let ly = st.gamepad.thumb_ly as i32;
            let dead = 12000;
            let dir = if lx > dead && lx.abs() >= ly.abs() {
                4
            } else if lx < -dead && lx.abs() >= ly.abs() {
                3
            } else if ly > dead {
                1
            } else if ly < -dead {
                2
            } else {
                0
            };
            if dir != self.prev_dir[idx] {
                self.prev_dir[idx] = dir;
                if let Some(k) = axis_key(dir) {
                    app.handle_key(k, false);
                }
                if dir != 0 {
                    self.repeat_at = now + Duration::from_millis(350);
                }
            } else if dir != 0 && now >= self.repeat_at {
                if let Some(k) = axis_key(dir) {
                    app.handle_key(k, false);
                }
                self.repeat_at = now + Duration::from_millis(160);
            }
        }
    }
}

// ---------------- gamepad (Windows joystick API, non-XInput pads) ----------------

// XInput only sees Xbox-style controllers. Other pads (for example the Logitech
// Dual Action) use DirectInput. Windows reads them with the joystick API in winmm.dll,
// which gives the same data without extra dependencies.
#[repr(C)]
struct JoyCaps {
    mid: u16,
    pid: u16,
    pname: [u16; 32],
    xmin: u32,
    xmax: u32,
    ymin: u32,
    ymax: u32,
    zmin: u32,
    zmax: u32,
    num_buttons: u32,
    period_min: u32,
    period_max: u32,
    rmin: u32,
    rmax: u32,
    umin: u32,
    umax: u32,
    vmin: u32,
    vmax: u32,
    caps: u32,
    max_axes: u32,
    num_axes: u32,
    max_buttons: u32,
    reg_key: [u16; 32],
    oem_vxd: [u16; 260],
}

#[repr(C)]
#[derive(Clone, Copy)]
struct JoyInfoEx {
    size: u32,
    flags: u32,
    xpos: u32,
    ypos: u32,
    zpos: u32,
    rpos: u32,
    upos: u32,
    vpos: u32,
    buttons: u32,
    button_number: u32,
    pov: u32,
    reserved1: u32,
    reserved2: u32,
}

impl JoyInfoEx {
    fn empty() -> JoyInfoEx {
        JoyInfoEx {
            size: std::mem::size_of::<JoyInfoEx>() as u32,
            flags: 0xFF,
            xpos: 0,
            ypos: 0,
            zpos: 0,
            rpos: 0,
            upos: 0,
            vpos: 0,
            buttons: 0,
            button_number: 0,
            pov: 65535,
            reserved1: 0,
            reserved2: 0,
        }
    }
}

type JoyGetDevCapsWFn = unsafe extern "system" fn(usize, *mut JoyCaps, u32) -> u32;
type JoyGetPosExFn = unsafe extern "system" fn(u32, *mut JoyInfoEx) -> u32;

struct Joypad {
    get_caps: JoyGetDevCapsWFn,
    get_pos: JoyGetPosExFn,
    _lib: libloading::Library,
    id: Option<u32>,
    caps: JoyCaps,
    prev_buttons: u32,
    prev_dir: u8,
    repeat_at: Instant,
    next_scan: Instant,
}

fn norm_axis(value: u32, min: u32, max: u32) -> f32 {
    if max <= min {
        return 0.0;
    }
    let center = (min as f32 + max as f32) / 2.0;
    let half = (max as f32 - min as f32) / 2.0;
    ((value as f32 - center) / half).clamp(-1.0, 1.0)
}

fn pov_dir(pov: u32) -> u8 {
    // JOY_RETURNPOV: 0 = up, 9000 = right, 18000 = down, 27000 = left (degrees * 100).
    if pov > 36000 {
        return 0;
    }
    match pov {
        0..=4500 | 31501..=36000 => 1,
        4501..=13500 => 4,
        13501..=22500 => 2,
        _ => 3,
    }
}

impl Joypad {
    fn new() -> Option<Joypad> {
        let lib = unsafe { libloading::Library::new("winmm.dll").ok()? };
        let get_caps = unsafe {
            let sym = lib.get::<JoyGetDevCapsWFn>(b"joyGetDevCapsW\0").ok()?;
            *sym
        };
        let get_pos = unsafe {
            let sym = lib.get::<JoyGetPosExFn>(b"joyGetPosEx\0").ok()?;
            *sym
        };
        let mut joy = Joypad {
            get_caps,
            get_pos,
            _lib: lib,
            id: None,
            caps: unsafe { std::mem::zeroed() },
            prev_buttons: 0,
            prev_dir: 0,
            repeat_at: Instant::now(),
            next_scan: Instant::now(),
        };
        joy.find();
        Some(joy)
    }

    fn find(&mut self) {
        self.id = None;
        for i in 0..16u32 {
            let mut caps: JoyCaps = unsafe { std::mem::zeroed() };
            let ok = unsafe { (self.get_caps)(i as usize, &mut caps, std::mem::size_of::<JoyCaps>() as u32) } == 0;
            if !ok {
                continue;
            }
            let mut st = JoyInfoEx::empty();
            if unsafe { (self.get_pos)(i, &mut st) } == 0 {
                self.id = Some(i);
                self.caps = caps;
                return;
            }
        }
    }

    fn poll(&mut self, app: &mut App, now: Instant) {
        let Some(id) = self.id else {
            if now >= self.next_scan {
                self.find();
                self.next_scan = now + Duration::from_secs(2);
            }
            return;
        };
        let mut st = JoyInfoEx::empty();
        if unsafe { (self.get_pos)(id, &mut st) } != 0 {
            // The pad was unplugged. Look for it again later.
            self.id = None;
            self.next_scan = now + Duration::from_secs(2);
            return;
        }
        let buttons = st.buttons;
        let pressed = buttons & !self.prev_buttons;
        self.prev_buttons = buttons;
        // Button 1 = X (R), 2 = A (Enter), 3 = B (Backspace), 4 = Y (Escape),
        // 5/7 = LB/LT (PageUp), 6/8 = RB/RT (PageDown),
        // 9 = Select/Back (Backspace), 10 = Start (Enter).
        let map: [(u32, Key); 10] = [
            (0x0002, Key::Enter),
            (0x0004, Key::Backspace),
            (0x0001, Key::R),
            (0x0008, Key::Escape),
            (0x0010, Key::PageUp),
            (0x0020, Key::PageDown),
            (0x0040, Key::PageUp),
            (0x0080, Key::PageDown),
            (0x0100, Key::Backspace),
            (0x0200, Key::Enter),
        ];
        for (mask, k) in map {
            if pressed & mask != 0 {
                app.handle_key(k, false);
            }
        }
        // D-pad (POV hat) first, then the left stick.
        let mut dir = pov_dir(st.pov);
        if dir == 0 {
            let lx = norm_axis(st.xpos, self.caps.xmin, self.caps.xmax);
            let ly = norm_axis(st.ypos, self.caps.ymin, self.caps.ymax);
            let dead = 0.45;
            dir = if lx > dead && lx.abs() >= ly.abs() {
                4
            } else if lx < -dead && lx.abs() >= ly.abs() {
                3
            } else if ly < -dead {
                1
            } else if ly > dead {
                2
            } else {
                0
            };
        }
        if dir != self.prev_dir {
            self.prev_dir = dir;
            if let Some(k) = axis_key(dir) {
                app.handle_key(k, false);
            }
            if dir != 0 {
                self.repeat_at = now + Duration::from_millis(350);
            }
        } else if dir != 0 && now >= self.repeat_at {
            if let Some(k) = axis_key(dir) {
                app.handle_key(k, false);
            }
            self.repeat_at = now + Duration::from_millis(160);
        }
    }
}

// --padtest [seconds]: prints what the Windows joystick API sees, to check button numbers.
fn padtest(seconds: u64) {
    let Some(pad) = Joypad::new() else {
        println!("winmm joystick API not available");
        return;
    };
    let Some(id) = pad.id else {
        println!("no joystick found by the Windows joystick API");
        return;
    };
    let end = pad.caps.pname.iter().position(|&c| c == 0).unwrap_or(pad.caps.pname.len());
    let name = String::from_utf16_lossy(&pad.caps.pname[..end]);
    println!("joystick id {}: {} ({} buttons)", id, name, pad.caps.num_buttons);
    println!("Press buttons and move the sticks and D-pad for {} seconds.", seconds);
    let nvda = Nvda::load("");
    nvda.speak(&format!("Joystick test. {} has {} buttons. Press the buttons now.", name, pad.caps.num_buttons));
    let start = Instant::now();
    let mut prev_buttons = 0u32;
    let mut prev_pov = 65535u32;
    let mut prev_axes = (0u32, 0u32);
    while start.elapsed() < Duration::from_secs(seconds) {
        let mut st = JoyInfoEx::empty();
        if unsafe { (pad.get_pos)(id, &mut st) } == 0 {
            if st.buttons != prev_buttons {
                for b in 0..32u32 {
                    let bit = 1u32 << b;
                    if (st.buttons & bit) != 0 && (prev_buttons & bit) == 0 {
                        println!("button {} pressed", b + 1);
                        nvda.speak(&format!("button {}", b + 1));
                    }
                    if (st.buttons & bit) == 0 && (prev_buttons & bit) != 0 {
                        println!("button {} released", b + 1);
                    }
                }
                prev_buttons = st.buttons;
            }
            if st.pov != prev_pov {
                if st.pov > 36000 {
                    println!("d-pad center");
                    nvda.speak("d-pad center");
                } else {
                    println!("d-pad {} degrees", st.pov / 100);
                    let d = match pov_dir(st.pov) {
                        1 => "up",
                        2 => "down",
                        3 => "left",
                        4 => "right",
                        _ => "center",
                    };
                    nvda.speak(&format!("d-pad {}", d));
                }
                prev_pov = st.pov;
            }
            let axes = (st.xpos, st.ypos);
            if (axes.0 as i64 - prev_axes.0 as i64).abs() > 6000 || (axes.1 as i64 - prev_axes.1 as i64).abs() > 6000 {
                println!("stick X={} Y={} (Z={} R={})", st.xpos, st.ypos, st.zpos, st.rpos);
                prev_axes = axes;
            }
        }
        std::thread::sleep(Duration::from_millis(15));
    }
    println!("padtest done");
    nvda.speak("Button test finished.");
}

// ---------------- main ----------------

fn selftest() -> i32 {
    let mut fails = 0;
    let mut check = |name: &str, good: bool, info: &str| {
        println!("{} {} {}", if good { "PASS" } else { "FAIL" }, name, info);
        if !good {
            fails += 1;
        }
    };
    let tmp = std::env::temp_dir().join("cwinsole_selftest");
    let _ = fs::remove_dir_all(&tmp);
    let mut cfg = GlobalConfig::default();
    cfg.volume = 4;
    cfg.save(&tmp);
    let cfg2 = GlobalConfig::load(&tmp);
    check("config round trip", cfg2.volume == 4, "");
    let mut md = ModeData::default();
    md.settings.city = "Paris".into();
    md.library.push(GameEntry {
        id: "steam-620".into(),
        title: "Portal 2".into(),
        source: "steam".into(),
        source_id: "620".into(),
        launch: "steam://rungameid/620".into(),
        banner: String::new(),
        installed: false,
    });
    md.save(Mode::WiiU, &tmp);
    let md2 = ModeData::load(Mode::WiiU, &tmp);
    check("mode data round trip", md2.settings.city == "Paris" && md2.library.len() == 1, "");
    let acf = "\"AppState\"\n{\n\t\"StateFlags\"\t\t\"6\"\n\t\"BytesToDownload\"\t\t\"20504144\"\n\t\"BytesDownloaded\"\t\t\"10252072\"\n}";
    check(
        "steam acf parse",
        net::acf_field(acf, "StateFlags").as_deref() == Some("6")
            && net::acf_field(acf, "BytesToDownload").as_deref() == Some("20504144"),
        "",
    );
    match net::steam_search("portal") {
        Ok(v) => check("steam search", !v.is_empty(), &format!("{} items, first: {}", v.len(), v.first().map(|x| x.title.clone()).unwrap_or_default())),
        Err(e) => check("steam search", false, &e),
    }
    match net::epic_search("fortnite") {
        Ok(v) => check("epic search", !v.is_empty(), &format!("{} items, first: {}", v.len(), v.first().map(|x| x.title.clone()).unwrap_or_default())),
        Err(e) => check("epic search", false, &e),
    }
    match net::itch_search("platformer") {
        Ok(v) => check("itch search", !v.is_empty(), &format!("{} items, first: {} | {}", v.len(), v.first().map(|x| x.title.clone()).unwrap_or_default(), v.first().map(|x| x.url.clone()).unwrap_or_default())),
        Err(e) => check("itch search", false, &e),
    }
    match net::fetch_weather("New York", "open-meteo", "") {
        Ok(w) => check("weather open-meteo", !w.desc.is_empty(), &format!("{} {:.1} C, {}", w.place, w.temp, w.desc)),
        Err(e) => check("weather open-meteo", false, &e),
    }
    for m in Mode::ALL {
        let sb = load_sounds(Path::new("."), m);
        let sfx_ok = sb.start.is_some()
            && sb.mov.is_some()
            && sb.sel.is_some()
            && sb.back.is_some()
            && sb.notify.is_some()
            && sb.error.is_some()
            && sb.open.is_some()
            && sb.page.is_some()
            && sb.done.is_some()
            && sb.mii_adjust.is_some()
            && sb.mii_select.is_some()
            && sb.mii_back.is_some()
            && sb.shop_move.is_some()
            && sb.shop_select.is_some()
            && sb.shop_back.is_some()
            && sb.log_move.is_some()
            && sb.log_select.is_some()
            && sb.log_back.is_some()
            && sb.set_move.is_some()
            && sb.set_select.is_some()
            && sb.set_back.is_some();
        check(&format!("sounds {}", m.short()), sfx_ok, &format!("{} 3DS app banner sounds", sb.app_banners.len()));
        // Every music file in the mode folders must be in a playlist.
        let root = Path::new(".");
        let a = root.join("assets");
        let mut expected_home = Vec::new();
        match m {
            Mode::ThreeDs => sfx::collect_tracks(&a.join("3ds/soundtrack-v6"), &mut expected_home),
            Mode::Wii => {
                sfx::collect_tracks(&a.join("wii/soundtrack"), &mut expected_home);
                sfx::collect_tracks(&a.join("wii/software-music"), &mut expected_home);
            }
            Mode::WiiU => sfx::collect_tracks(&a.join("wiiu/soundtrack"), &mut expected_home),
            Mode::Ps1 => sfx::collect_tracks(&a.join("ps1/soundtrack"), &mut expected_home),
        }
        let ename = |p: &PathBuf| p.file_name().map(|f| f.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
        let expected_eshop: Vec<PathBuf> = match m {
            Mode::ThreeDs => {
                let mut v = Vec::new();
                sfx::collect_tracks(&a.join("eshop/soundtrack"), &mut v);
                v
            }
            Mode::Wii => {
                let mut v: Vec<PathBuf> = expected_home.iter().filter(|p| ename(p).contains("shop channel")).cloned().collect();
                if let Some(i) = v.iter().position(|p| ename(p).contains("main theme")) {
                    let p = v.remove(i);
                    v.insert(0, p);
                }
                v
            }
            Mode::WiiU => expected_home.iter().filter(|p| ename(p).contains("wagonu")).cloned().collect(),
            Mode::Ps1 => expected_home.iter().filter(|p| ename(p).contains("store") || ename(p).contains("shop")).cloned().collect(),
        };
        let (home_tracks, eshop_tracks, setup_tracks, settings_tracks) = build_playlists(root, m);
        // PS1 has no music files yet (the BIOS has no menu music), so its playlists are empty.
        let pl_empty = m == Mode::Ps1 && home_tracks.is_empty() && eshop_tracks.is_empty() && setup_tracks.is_empty() && settings_tracks.is_empty();
        let pl_ok = pl_empty
            || (!home_tracks.is_empty()
                && !eshop_tracks.is_empty()
                && !setup_tracks.is_empty()
                && !settings_tracks.is_empty()
                && home_tracks.len() == expected_home.len()
                && home_tracks.iter().all(|p| expected_home.contains(p))
                && eshop_tracks == expected_eshop
                && home_tracks.iter().chain(eshop_tracks.iter()).chain(setup_tracks.iter()).chain(settings_tracks.iter()).all(|p| p.is_file()));
        check(
            &format!("music playlist {}", m.short()),
            pl_ok,
            &format!("{} home + {} eShop + {} setup + {} settings tracks", home_tracks.len(), eshop_tracks.len(), setup_tracks.len(), settings_tracks.len()),
        );
        let lname = |p: &PathBuf| p.file_name().map(|f| f.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
        let hfirst = home_tracks.first().map(&lname).unwrap_or_default();
        let sfirst = settings_tracks.first().map(&lname).unwrap_or_default();
        let efirst = eshop_tracks.first().map(&lname).unwrap_or_default();
        match m {
            Mode::ThreeDs => {
                check("3DS home starts with Home Menu - Main Theme", hfirst == "home menu - main theme.mp3", &hfirst);
                check("3DS settings start with System Settings - Main Theme", sfirst == "system settings - main theme.mp3", &sfirst);
                check("3DS eShop uses 3DS eShop music", efirst.contains("eshop - menu"), &efirst);
            }
            Mode::Wii => {
                check("Wii home starts with Wii Menu", hfirst.contains("wii menu"), &hfirst);
                check("Wii Shop uses Wii Shop Channel music", efirst.contains("shop channel"), &efirst);
            }
            Mode::WiiU => {
                check("Wii U home starts with the Wii U Menu music", hfirst.contains("bgm_wood_main") || hfirst.contains("top_menu"), &hfirst);
                check("Wii U eShop uses Wii U eShop music", efirst.contains("wagonu"), &efirst);
            }
            Mode::Ps1 => {}
        }
        if m == Mode::ThreeDs {
            let first = setup_tracks.first().and_then(|p| p.file_name()).map(|f| f.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
            check("3DS setup uses System - Initial Setup music", first == "system - initial setup.mp3", &first);
            let init = crate::sfx::initial_setup_track(&home_tracks).map(|p| lname(&p)).unwrap_or_default();
            check("3DS initial setup track found in the 3DS folder", init == "system - initial setup.mp3", &init);
            let p1 = crate::sfx::setup_phase_track(&home_tracks, m, 1).map(|p| lname(&p)).unwrap_or_default();
            let p2 = crate::sfx::setup_phase_track(&home_tracks, m, 2).map(|p| lname(&p)).unwrap_or_default();
            let p3 = crate::sfx::setup_phase_track(&home_tracks, m, 3).map(|p| lname(&p)).unwrap_or_default();
            let p4 = crate::sfx::setup_phase_track(&home_tracks, m, 4).map(|p| lname(&p)).unwrap_or_default();
            check(
                "3DS setup changes to Nintendo Network ID Settings music per step",
                p1.contains("setup phase 1") && p2.contains("setup phase 2") && p3.contains("setup phase 3") && p4.contains("jingle account created"),
                &format!("{}, {}, {}, {}", p1, p2, p3, p4),
            );
            let acc = crate::sfx::account_tracks(&home_tracks, m);
            let afirst = acc.first().map(&lname).unwrap_or_default();
            check("3DS account settings uses Nintendo Network ID Settings music", acc.len() >= 2 && afirst.contains("account settings"), &afirst);
        }
        let pin_steps = setup_steps(m).contains(&SetupStep::Pin) && setup_steps(m).contains(&SetupStep::PinConfirm);
        check(&format!("setup has PIN steps {}", m.short()), pin_steps, "");
    }
    let mut c = Canvas::new(64, 64);
    c.gradient_v(rgb(230, 240, 250), rgb(170, 200, 230));
    draw_mii_art(&mut c, 0, 0, 64, MII_SKIN[0], 0, MII_HAIR[0], MII_EYE[0], MII_SHIRT[2]);
    let p = tmp.join("mii.png");
    let mut rgba: Vec<u8> = Vec::new();
    for px in &c.buf {
        rgba.push(((px >> 16) & 255) as u8);
        rgba.push(((px >> 8) & 255) as u8);
        rgba.push((px & 255) as u8);
        rgba.push(255);
    }
    let saved = image::save_buffer_with_format(&p, &rgba, 64, 64, image::ColorType::Rgba8, image::ImageFormat::Png).is_ok();
    check("mii png", saved && p.is_file(), "");
    check("nvda dll present", Path::new("lib/nvdaControllerClient64.dll").is_file(), "");
    // Plugin loader: reads plugins/*.json and resolves the exe path.
    let pt = std::env::temp_dir().join("cwinsole_plugin_test");
    let _ = std::fs::remove_dir_all(&pt);
    let _ = std::fs::create_dir_all(pt.join("plugins"));
    let _ = std::fs::write(pt.join("plugins").join("pack.exe"), b"MZ");
    let manifest = r#"{"name":"Test Pack","games":[{"id":"demo","title":"Test Game","description":"Demo game","exe":"pack.exe","url":"","banner":"pack.png"}]}"#;
    let _ = std::fs::write(pt.join("plugins").join("pack.json"), manifest);
    let plist = load_plugins(&pt);
    let plug_ok = plist.len() == 1
        && plist[0].plugin == "Test Pack"
        && plist[0].title == "Test Game"
        && plist[0].exe.as_ref().map(|p| p.is_file()).unwrap_or(false);
    check("plugin loader", plug_ok, &format!("{} plugin games", plist.len()));
    let _ = std::fs::remove_dir_all(&pt);
    // The two cwinsole games and their banners must be present for the eShop download.
    let games_ok = Path::new("games/cwinsole-kart.exe").is_file()
        && Path::new("games/cwinsole-mushroom.exe").is_file()
        && Path::new("assets/games/banners/kart.png").is_file()
        && Path::new("assets/games/banners/quest.png").is_file();
    check("cwinsole games and banners", games_ok, "");
    let rt = std::env::temp_dir().join("cwinsole_root_test");
    let _ = std::fs::remove_dir_all(&rt);
    let _ = std::fs::create_dir_all(rt.join("assets"));
    let rel = rt.join("target").join("release");
    let _ = std::fs::create_dir_all(&rel);
    let found = find_root_from(&rel, &rel.join("cwinsole.exe"));
    let cwd_kept = find_root_from(Path::new("."), &rel.join("cwinsole.exe")) == Path::new(".");
    check("find project folder from exe", found == rt && cwd_kept, "");
    let sample = "\nAdmin State    State          Type             Interface Name\n-------------------------------------------------------------------------\nEnabled        Connected      Dedicated        Wi-Fi\nDisabled       Disconnected   Dedicated        Ethernet 2\nEnabled        Connected      Loopback         Loopback Pseudo-Interface 1\n";
    let parsed = net::parse_adapters(sample);
    check("parse Windows network adapters", parsed.len() == 2 && parsed[0].name == "Wi-Fi" && parsed[0].enabled && parsed[0].connected && parsed[1].name == "Ethernet 2" && !parsed[1].enabled, &format!("{} adapters parsed", parsed.len()));
    check(
        "update version compare",
        update::is_newer("0.2.0", "0.1.0") && update::is_newer("v1.0.0", "0.9.9") && !update::is_newer("0.1.0", "0.1.0") && !update::is_newer("0.1.0", "0.2.0") && update::is_newer("1.0.1", "1.0.0-beta"),
        &format!("current {}", update::CURRENT),
    );
    let yt_json = r#"{"entries":[{"id":"abc","title":"Test Video","channel":"Chan","duration":125,"view_count":15200,"url":"https://www.youtube.com/watch?v=abc"},{"id":"def","title":"Live","uploader":"U","duration":null,"view_count":null,"webpage_url":"https://www.youtube.com/watch?v=def"}]}"#;
    let ytv = youtube::parse_search_json(yt_json);
    check(
        "youtube search json",
        ytv.len() == 2 && ytv[0].title == "Test Video" && ytv[0].channel == "Chan" && ytv[0].duration == 125 && ytv[1].url.contains("v=def") && ytv[1].channel == "U",
        &format!("{} videos", ytv.len()),
    );
    check(
        "youtube text format",
        youtube::format_duration(125) == "2:05" && youtube::format_duration(3725) == "1:02:05" && youtube::format_views(15200) == "15.2K views" && youtube::format_views(2500000) == "2.5M views",
        "",
    );
    let mut ys = youtube::YtStore::default();
    if ytv.len() == 2 {
        ys.add_history(&ytv[0]);
        ys.add_history(&ytv[1]);
        ys.add_history(&ytv[0]);
    }
    let fav_on = ys.toggle_favorite(&ytv[0]);
    let fav_off = ys.toggle_favorite(&ytv[0]);
    check(
        "youtube history and favorites",
        ys.history.len() == 2 && ys.history[0].id == "abc" && fav_on && !fav_off && ys.favorites.is_empty(),
        "",
    );
    let ytdlp_ok = youtube::find_ytdlp("").is_some();
    let ffplay_ok = youtube::find_ffplay().is_some();
    check("youtube tools", ytdlp_ok && ffplay_ok, &format!("yt-dlp: {}, ffplay: {}", ytdlp_ok, ffplay_ok));
    let iscr = update::install_script(Path::new("C:/Temp/new.exe"), Path::new("C:/Apps/cwinsole.exe"));
    let iscr_ok = iscr.as_ref().map(|p| fs::read_to_string(p).map(|t| t.contains("copy /Y") && t.contains("new.exe") && t.contains("cwinsole.exe") && t.contains("start")).unwrap_or(false)).unwrap_or(false);
    if let Ok(p) = iscr {
        let _ = fs::remove_file(p);
    }
    check("update install script", iscr_ok, "");
    let _ = std::fs::remove_dir_all(&rt);
    let _ = fs::remove_dir_all(&tmp);
    if fails == 0 {
        println!("ALL SELFTESTS PASSED");
        0
    } else {
        println!("SELFTEST FAILURES: {}", fails);
        1
    }
}


fn save_canvas_png(c: &Canvas, path: &Path) {
    let mut rgba: Vec<u8> = Vec::with_capacity(c.buf.len() * 4);
    for px in &c.buf {
        rgba.push(((px >> 16) & 255) as u8);
        rgba.push(((px >> 8) & 255) as u8);
        rgba.push((px & 255) as u8);
        rgba.push(255);
    }
    let _ = image::save_buffer_with_format(path, &rgba, c.w as u32, c.h as u32, image::ColorType::Rgba8, image::ImageFormat::Png);
}

fn preview() -> i32 {
    let root = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let mut app = App::new(root);
    app.muted = true;
    app.nvda = Nvda::silent();
    let out = std::env::temp_dir().join("cwinsole_preview");
    let _ = fs::create_dir_all(&out);
    let game = GameEntry {
        id: "steam-620".into(),
        title: "Portal 2".into(),
        source: "steam".into(),
        source_id: "620".into(),
        launch: "steam://rungameid/620".into(),
        banner: String::new(),
        installed: true,
    };
    for m in Mode::ALL {
        app.mode = Some(m);
        let mut md = ModeData::default();
        md.settings.setup_done = true;
        md.settings.eshop_setup_done = true;
        md.settings.language = "English".into();
        md.settings.region = "United States".into();
        md.settings.aspect = "16:9 (widescreen)".into();
        md.profiles.push(Profile { id: "p1".into(), name: "Alex".into(), account_id: "alex".into(), color: 1, skin: 1, hair: 1, hair_color: 2, eye: 0, shirt: 3, ..Default::default() });
        md.current_profile = "p1".into();
        md.library.push(game.clone());
        md.stats.push(PlayStat { title: "Portal 2".into(), launches: 3, last_played: "2026-12-30 18:20".into(), profile: "Alex".into() });
        md.notify("Portal 2 was added to your library.".into());
        md.notify("Welcome, Alex! Your cwinsole ID is alex.".into());
        app.data = Some(md);
        app.banners.clear();
        let shots: Vec<(&str, Screen)> = vec![
            ("home", Screen::Home { sel: 0 }),
            ("home_sel3", Screen::Home { sel: 3 }),
            ("setup_welcome", Screen::Setup { step: 0, lang: 0, region: 0, aspect: 0, name: String::new(), account_id: String::new(), acct: 0, email: String::new(), pass: String::new(), user: String::new(), amode: 1, afield: 0, abusy: false, pin: String::new(), pin2: String::new(), net: 0, err: String::new() }),
            ("setup_lang", Screen::Setup { step: 2, lang: 0, region: 0, aspect: 0, name: String::new(), account_id: String::new(), acct: 0, email: String::new(), pass: String::new(), user: String::new(), amode: 1, afield: 0, abusy: false, pin: String::new(), pin2: String::new(), net: 0, err: String::new() }),
            ("setup_name", Screen::Setup { step: 6, lang: 0, region: 0, aspect: 0, name: "Alex".into(), account_id: "alex".into(), acct: 0, email: String::new(), pass: String::new(), user: String::new(), amode: 1, afield: 0, abusy: false, pin: String::new(), pin2: String::new(), net: 2, err: String::new() }),
            ("setup_account", Screen::Setup { step: 8, lang: 0, region: 0, aspect: 0, name: "Alex".into(), account_id: "alex".into(), acct: 1, email: "alex@example.com".into(), pass: "secret12".into(), user: "alex".into(), amode: 1, afield: 1, abusy: false, pin: String::new(), pin2: String::new(), net: 2, err: String::new() }),
            ("setup_account_b", Screen::Setup { step: 10, lang: 0, region: 0, aspect: 0, name: "Alex".into(), account_id: "alex".into(), acct: 1, email: "alex@example.com".into(), pass: "secret12".into(), user: "alex".into(), amode: 1, afield: 2, abusy: false, pin: String::new(), pin2: String::new(), net: 2, err: String::new() }),
            ("setup_account_c", Screen::Setup { step: 9, lang: 0, region: 0, aspect: 0, name: "Alex".into(), account_id: "alex".into(), acct: 1, email: "alex@example.com".into(), pass: "secret12".into(), user: "alex".into(), amode: 1, afield: 3, abusy: false, pin: String::new(), pin2: String::new(), net: 2, err: String::new() }),
            ("setup_complete", Screen::Setup { step: 99, lang: 0, region: 0, aspect: 0, name: "Alex".into(), account_id: "alex".into(), acct: 0, email: String::new(), pass: String::new(), user: String::new(), amode: 1, afield: 0, abusy: false, pin: String::new(), pin2: String::new(), net: 2, err: String::new() }),
            ("profiles", Screen::Profiles { sel: 0 }),
            ("profileedit", Screen::ProfileEdit { edit: EditProfile { id: "p1".into(), name: "Alex".into(), account_id: "alex".into(), color: 1, skin: 1, hair: 1, hair_color: 2, eye: 0, shirt: 3 }, field: 0, is_new: false, err: String::new() }),
            ("settings", Screen::Settings { cat: 0, sel: 0 }),
            ("activity", Screen::ActivityLog { sel: 0 }),
            ("notify", Screen::Notifications { sel: 0 }),
            ("shop", Screen::Shop { sel: 0 }),
            ("freeshop", Screen::FreeShop { sel: 0 }),
            ("chat", Screen::Chat { input: String::new(), loading: false, err: String::new() }),
            ("friends", Screen::Friends { sel: 0, loading: false, err: String::new() }),
            ("cloudauth", Screen::CloudAuth { mode: 0, email: String::new(), password: String::new(), username: String::new(), field: 0, busy: false, err: String::new() }),
            ("channellaunch", Screen::ChannelLaunch { sel: 0, button: 0 }),
            ("internet", Screen::InternetSettings { sel: 0, adapters: Vec::new(), msg: "Up and Down choose an adapter. Enter turns it on or off.".into() }),
            ("account", Screen::AccountSettings { sel: 0 }),
            ("youtube", Screen::YtHome { sel: 0 }),
            ("ytsearch", Screen::YtSearch { query: "lofi beats".into(), items: vec![YtVideo { id: "inmtIsvuLQ0".into(), title: "cozy winter music - lofi beats to study".into(), channel: "Lofi Girl".into(), duration: 3948, views: 949846, url: "https://www.youtube.com/watch?v=inmtIsvuLQ0".into(), description: String::new() }, YtVideo { id: "abc".into(), title: "Second video".into(), channel: "Some Channel".into(), duration: 185, views: 15200, url: "https://www.youtube.com/watch?v=abc".into(), description: String::new() }], sel: 0, focus: 1, loading: false, error: String::new() }),
            ("ytlist", Screen::YtList { kind: 0, sel: 0, msg: String::new() }),
        ];
        for (name, sc) in shots {
            app.screen = sc;
            app.render();
            save_canvas_png(&app.canvas, &out.join(format!("{}_{}.png", m.id(), name)));
        }
    }
    println!("{}", out.display());
    0
}

/// Score a folder as the cwinsole project folder: it needs `assets` and the NVDA DLL in `lib`.
fn root_score(dir: &Path) -> u8 {
    let mut score = 0;
    if dir.join("assets").is_dir() {
        score += 2;
    }
    if dir.join("lib").join("nvdaControllerClient64.dll").is_file() {
        score += 1;
    }
    score
}

/// Find the project folder that holds `assets` and `lib`.
/// It starts with the current folder, then checks the folder of the exe and its parent folders.
/// This makes the app work when you start the exe directly from `target\\release`.
fn find_root_from(cwd: &Path, exe: &Path) -> PathBuf {
    let exe_dir = exe.parent().unwrap_or(cwd);
    // Start with the folder of the exe (not the start folder), so a copied exe keeps its
    // data next to itself. A shortcut with another start folder still finds the exe folder.
    let mut best = exe_dir.to_path_buf();
    let mut best_score = root_score(&best);
    if root_score(cwd) > best_score {
        best = cwd.to_path_buf();
        best_score = root_score(cwd);
    }
    if best_score >= 3 {
        return best;
    }
    let mut cands: Vec<PathBuf> = Vec::new();
    for anc in exe_dir.ancestors().take(7) {
        cands.push(anc.to_path_buf());
    }
    for anc in cwd.ancestors().take(4) {
        cands.push(anc.to_path_buf());
    }
    for c in cands {
        let sc = root_score(&c);
        if sc > best_score {
            best = c;
            best_score = sc;
        }
    }
    best
}

fn main() {
    // Find the project folder even when the exe is started from target\release or from a shortcut.
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let exe = std::env::current_exe().unwrap_or_else(|_| cwd.join("cwinsole.exe"));
    let root = find_root_from(&cwd, &exe);
    if root != cwd {
        let _ = std::env::set_current_dir(&root);
    }

    // Print where the app found its files and why sound or speech may not work.
    if std::env::args().any(|a| a == "--checkenv") {
        let app = App::new(root.clone());
        println!("start folder: {}", cwd.display());
        println!("exe: {}", exe.display());
        println!("project folder: {}", root.display());
        println!("audio: {}", if app.audio.available() { "available".to_string() } else { format!("not available ({})", app.audio.err) });
        println!("nvda dll: {}", if app.nvda.dll.is_empty() { "not found".to_string() } else { app.nvda.dll.clone() });
        println!("nvda running: {}", app.nvda.is_running());
        println!("3DS music tracks: {}", crate::sfx::build_playlists(&root, Mode::ThreeDs).0.len());
        println!("assets folder: {}", if root.join("assets").is_dir() { "found" } else { "not found (no music; sound effects use built-in sounds)" });
        return;
    }
    if let Some(i) = std::env::args().position(|a| a == "--padtest") {
        let secs: u64 = std::env::args().nth(i + 1).and_then(|s| s.parse().ok()).unwrap_or(20);
        padtest(secs);
        return;
    }
    if std::env::args().any(|a| a == "--flowtest") {
        std::process::exit(flowtest::run());
    }
    if std::env::args().any(|a| a == "--preview") {
        std::process::exit(preview());
    }
    if std::env::args().any(|a| a == "--selftest") {
        std::process::exit(selftest());
    }
    let mut app = App::new(root);
    // Show a warning on screen when speech or audio cannot start.
    let mut warn: Vec<&str> = Vec::new();
    if !app.nvda.available() {
        warn.push("No speech: NVDA controller not found. Set the DLL path in Settings.");
    } else if !app.nvda.is_running() {
        warn.push("No speech: NVDA is not running. Start NVDA, then restart cwinsole.");
    }
    if !app.audio.available() {
        warn.push("No sound: no audio output device found.");
    }
    if !app.root.join("assets").is_dir() {
        warn.push("No music: the assets folder is not next to cwinsole.exe. Speech and sound effects still work.");
    }
    if !warn.is_empty() {
        let m = warn.join(" ");
        eprintln!("cwinsole: {} (folder: {})", m, app.root.display());
        app.toast_msg(&m);
    }
    let mut window = Window::new(
        "cwinsole",
        W,
        H,
        WindowOptions {
            resize: false,
            ..WindowOptions::default()
        },
    )
    .expect("Could not open the cwinsole window");
    window.set_target_fps(30);
    let _ = window.set_cursor_visibility(true);

    app.say("cwinsole. Choose mode. Up and Down to choose, Enter to start. Nintendo 3DS mode is first.");

    // Check for a new version in the background. Stay quiet when offline.
    {
        let tx = app.tx.clone();
        std::thread::spawn(move || {
            if let Ok(r @ Some(_)) = update::check() {
                let _ = tx.send(BgMsg::Update(Ok(r)));
            }
        });
    }

    let mut gamepad = Gamepad::new();
    let mut joypad = Joypad::new();

    while window.is_open() && !app.quit {
        if window.is_key_down(Key::LeftCtrl) && window.is_key_down(Key::Q) {
            break;
        }
        let shift = window.is_key_down(Key::LeftShift) || window.is_key_down(Key::RightShift);
        let keys = window.get_keys_pressed(KeyRepeat::Yes);
        for k in keys {
            app.handle_key(k, shift);
        }
        if let Some(g) = gamepad.as_mut() {
            g.poll(&mut app);
        }
        if let Some(j) = joypad.as_mut() {
            j.poll(&mut app, Instant::now());
        }
        app.update();
        app.render();
        if window.update_with_buffer(&app.canvas.buf, W, H).is_err() {
            break;
        }
        std::thread::sleep(Duration::from_millis(4));
    }
}
