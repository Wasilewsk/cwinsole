//! Console sound effects and music playlists.
//!
//! - Nintendo 3DS: HOME Menu system sounds (SE_CTR_HOME_*, SE_CTR_COMMON_*), app launch
//!   banners, Mii Maker, eShop, Activity Log and System Settings sound sets.
//! - Nintendo Wii: Wii Menu sounds: hover tick, button select, cancel, channel open,
//!   page next/prev, alert and warning. Not the Message Board or Shop sounds.
//! - Wii U: Wii U system UI sounds from the console sound bank (BANK_COMMON):
//!   cursor, select, back, notification, error.
//! - Sony PlayStation: the full PlayStation 1 boot recording (Sony Computer Entertainment
//!   sound, PlayStation whoosh and chime tune), plus chimes, whoosh and low BIOS rumble
//!   from the SCPH-1001 BIOS.
//!
//! Every music track in the mode folders is placed in a playlist (see `build_playlists`).

use crate::config::Mode;
use crate::{find_file, fs, Screen};
use std::path::{Path, PathBuf};

pub struct SoundBank {
    pub start: Option<PathBuf>,
    pub mov: Option<PathBuf>,
    pub sel: Option<PathBuf>,
    pub back: Option<PathBuf>,
    pub notify: Option<PathBuf>,
    pub error: Option<PathBuf>,
    pub open: Option<PathBuf>,
    pub page: Option<PathBuf>,
    pub done: Option<PathBuf>,
    pub adjust: Option<PathBuf>,
    pub mii_adjust: Option<PathBuf>,
    pub mii_select: Option<PathBuf>,
    pub mii_back: Option<PathBuf>,
    pub mii_color: Option<PathBuf>,
    pub shop_move: Option<PathBuf>,
    pub shop_select: Option<PathBuf>,
    pub shop_back: Option<PathBuf>,
    pub log_move: Option<PathBuf>,
    pub log_select: Option<PathBuf>,
    pub log_back: Option<PathBuf>,
    pub set_move: Option<PathBuf>,
    pub set_select: Option<PathBuf>,
    pub set_back: Option<PathBuf>,
    /// Nintendo 3DS app launch banner sounds (e.g. "Mii Maker" -> Banners/Mii Maker.wav)
    pub app_banners: Vec<(String, PathBuf)>,
}

#[derive(Clone, Copy)]
pub enum SfxKind {
    Move,
    Select,
    Back,
    Notify,
    Error,
    Open,
    OpenApp(&'static str),
    Page,
    Done,
    Adjust,
}

fn sfx_file(dir: &Path, name: &str) -> Option<PathBuf> {
    let p = dir.join(name);
    if p.is_file() {
        Some(p)
    } else {
        None
    }
}

/// Real console sound effects built into the exe, per mode. They are used when the exe runs
/// without the `assets` folder, so the 3DS, Wii and Wii U menus keep their own sounds.
/// (Never another game's sounds.)
const EMBED_3DS: [(&str, &[u8]); 14] = [
    ("start.ogg", include_bytes!("../assets/fallback/3ds/start.ogg")),
    ("mov.wav", include_bytes!("../assets/fallback/3ds/mov.wav")),
    ("sel.wav", include_bytes!("../assets/fallback/3ds/sel.wav")),
    ("back.wav", include_bytes!("../assets/fallback/3ds/back.wav")),
    ("notify.wav", include_bytes!("../assets/fallback/3ds/notify.wav")),
    ("error.wav", include_bytes!("../assets/fallback/3ds/error.wav")),
    ("open.wav", include_bytes!("../assets/fallback/3ds/open.wav")),
    ("page.wav", include_bytes!("../assets/fallback/3ds/page.wav")),
    ("done.wav", include_bytes!("../assets/fallback/3ds/done.wav")),
    ("adjust.wav", include_bytes!("../assets/fallback/3ds/adjust.wav")),
    ("mii_adjust.wav", include_bytes!("../assets/fallback/3ds/mii_adjust.wav")),
    ("mii_select.wav", include_bytes!("../assets/fallback/3ds/mii_select.wav")),
    ("mii_back.wav", include_bytes!("../assets/fallback/3ds/mii_back.wav")),
    ("mii_color.wav", include_bytes!("../assets/fallback/3ds/mii_color.wav")),
];

const EMBED_WII: [(&str, &[u8]); 9] = [
    ("start.mp3", include_bytes!("../assets/fallback/wii/start.mp3")),
    ("mov.mp3", include_bytes!("../assets/fallback/wii/mov.mp3")),
    ("sel.mp3", include_bytes!("../assets/fallback/wii/sel.mp3")),
    ("back.mp3", include_bytes!("../assets/fallback/wii/back.mp3")),
    ("notify.mp3", include_bytes!("../assets/fallback/wii/notify.mp3")),
    ("error.mp3", include_bytes!("../assets/fallback/wii/error.mp3")),
    ("open.mp3", include_bytes!("../assets/fallback/wii/open.mp3")),
    ("page.mp3", include_bytes!("../assets/fallback/wii/page.mp3")),
    ("label.mp3", include_bytes!("../assets/fallback/wii/label.mp3")),
];

const EMBED_WIIU: [(&str, &[u8]); 7] = [
    ("start.wav", include_bytes!("../assets/fallback/wiiu/start.wav")),
    ("cursor.wav", include_bytes!("../assets/fallback/wiiu/cursor.wav")),
    ("select.wav", include_bytes!("../assets/fallback/wiiu/select.wav")),
    ("back.wav", include_bytes!("../assets/fallback/wiiu/back.wav")),
    ("notify.wav", include_bytes!("../assets/fallback/wiiu/notify.wav")),
    ("error.wav", include_bytes!("../assets/fallback/wiiu/error.wav")),
    ("extra.wav", include_bytes!("../assets/fallback/wiiu/extra.wav")),
];

const EMBED_PS1: [(&str, &[u8]); 10] = [
    ("start.wav", include_bytes!("../assets/fallback/ps1/start.wav")),
    ("mov.wav", include_bytes!("../assets/fallback/ps1/mov.wav")),
    ("sel.wav", include_bytes!("../assets/fallback/ps1/sel.wav")),
    ("back.wav", include_bytes!("../assets/fallback/ps1/back.wav")),
    ("notify.wav", include_bytes!("../assets/fallback/ps1/notify.wav")),
    ("error.wav", include_bytes!("../assets/fallback/ps1/error.wav")),
    ("open.wav", include_bytes!("../assets/fallback/ps1/open.wav")),
    ("page.wav", include_bytes!("../assets/fallback/ps1/page.wav")),
    ("done.wav", include_bytes!("../assets/fallback/ps1/done.wav")),
    ("adjust.wav", include_bytes!("../assets/fallback/ps1/adjust.wav")),
];

fn write_embed(mode_id: &str, files: &[(&str, &[u8])]) -> Vec<PathBuf> {
    let dir = std::env::temp_dir().join("cwinsole").join("sfx").join(mode_id);
    let _ = std::fs::create_dir_all(&dir);
    let mut paths = Vec::new();
    for (name, data) in files.iter() {
        let p = dir.join(name);
        if !p.is_file() || std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0) != data.len() as u64 {
            let _ = std::fs::write(&p, data);
        }
        paths.push(p);
    }
    paths
}

/// The console's own sounds from the exe for a mode (no assets folder needed).
fn embedded_sounds(mode: Mode) -> SoundBank {
    match mode {
        Mode::ThreeDs => {
            let p = write_embed("3ds", &EMBED_3DS);
            let g = |i: usize| p.get(i).cloned();
            SoundBank {
                start: g(0),
                mov: g(1),
                sel: g(2),
                back: g(3),
                notify: g(4),
                error: g(5),
                open: g(6),
                page: g(7),
                done: g(8),
                adjust: g(9),
                mii_adjust: g(10),
                mii_select: g(11),
                mii_back: g(12),
                mii_color: g(13),
                shop_move: g(1),
                shop_select: g(2),
                shop_back: g(3),
                log_move: g(1),
                log_select: g(2),
                log_back: g(3),
                set_move: g(9),
                set_select: g(9),
                set_back: g(3),
                app_banners: Vec::new(),
            }
        }
        Mode::Wii => {
            let p = write_embed("wii", &EMBED_WII);
            let g = |i: usize| p.get(i).cloned();
            SoundBank {
                start: g(0),
                mov: g(1),
                sel: g(2),
                back: g(3),
                notify: g(4),
                error: g(5),
                open: g(6),
                page: g(7),
                done: g(2),
                adjust: g(7),
                mii_adjust: g(1),
                mii_select: g(2),
                mii_back: g(3),
                mii_color: g(8),
                shop_move: g(1),
                shop_select: g(2),
                shop_back: g(3),
                log_move: g(1),
                log_select: g(2),
                log_back: g(3),
                set_move: g(1),
                set_select: g(2),
                set_back: g(3),
                app_banners: Vec::new(),
            }
        }
        Mode::WiiU => {
            let p = write_embed("wiiu", &EMBED_WIIU);
            let g = |i: usize| p.get(i).cloned();
            SoundBank {
                start: g(0),
                mov: g(1),
                sel: g(2),
                back: g(3),
                notify: g(4),
                error: g(5),
                open: g(2),
                page: g(1),
                done: g(6),
                adjust: g(1),
                mii_adjust: g(1),
                mii_select: g(2),
                mii_back: g(3),
                mii_color: g(1),
                shop_move: g(1),
                shop_select: g(2),
                shop_back: g(3),
                log_move: g(1),
                log_select: g(2),
                log_back: g(3),
                set_move: g(1),
                set_select: g(2),
                set_back: g(3),
                app_banners: Vec::new(),
            }
        }
        Mode::Ps1 => {
            let p = write_embed("ps1", &EMBED_PS1);
            let g = |i: usize| p.get(i).cloned();
            SoundBank {
                start: g(0),
                mov: g(1),
                sel: g(2),
                back: g(3),
                notify: g(4),
                error: g(5),
                open: g(6),
                page: g(7),
                done: g(8),
                adjust: g(9),
                mii_adjust: g(9),
                mii_select: g(2),
                mii_back: g(3),
                mii_color: g(9),
                shop_move: g(1),
                shop_select: g(2),
                shop_back: g(3),
                log_move: g(1),
                log_select: g(2),
                log_back: g(3),
                set_move: g(1),
                set_select: g(2),
                set_back: g(3),
                app_banners: Vec::new(),
            }
        }
    }
}

pub fn load_sounds(root: &Path, mode: Mode) -> SoundBank {
    let bank = load_sounds_real(root, mode);
    // The assets folder is missing or does not have the console sounds: use the console sounds
    // built into the exe for this mode.
    if bank.start.is_none() || bank.mov.is_none() || bank.sel.is_none() || bank.open.is_none() {
        return embedded_sounds(mode);
    }
    bank
}

fn load_sounds_real(root: &Path, mode: Mode) -> SoundBank {
    let a = root.join("assets");
    match mode {
        Mode::ThreeDs => {
            let sfx = a.join("3ds/sfx");
            let home = sfx.join("3DS - HOME Menu - HOME Menu - Sound Effects");
            let mii = sfx.join("3DS - HOME Menu - Mii Maker - Sound Effects");
            let shop = sfx.join("3DS - HOME Menu - Nintendo eShop - Sound Effects");
            let log = sfx.join("3DS - HOME Menu - Activity Log - Sound Effects");
            let set = sfx.join("3DS - HOME Menu - System Settings - Sound Effects");
            let banners = sfx.join("3DS - HOME Menu - Banners - HOME Menu Banners");
            let banner_names = [
                "Nintendo eShop",
                "Mii Maker",
                "System Settings",
                "Activity Log",
                "Nintendo 3DS Music",
                "Nintendo 3DS Camera",
                "Download Play",
                "Health & Safety Information",
                "Nintendo Zone",
            ];
            let mut app_banners = Vec::new();
            for n in banner_names {
                if let Some(p) = find_file(&banners, &format!("{}.wav", n)) {
                    app_banners.push((n.to_string(), p));
                }
            }
            SoundBank {
                start: find_file(&sfx, "3DS-ui1.ogg"),
                mov: find_file(&home, "SE_CTR_HOME_ICON_SCROLL.wav").or_else(|| find_file(&home, "SE_CTR_COMMON_BUTTON.wav")),
                sel: find_file(&home, "SE_CTR_COMMON_OK.wav"),
                back: find_file(&home, "SE_CTR_COMMON_CANCEL.wav"),
                notify: find_file(&home, "SE_CTR_COMMON_NOTICE.wav"),
                error: find_file(&home, "SE_CTR_COMMON_ERROR.wav"),
                open: find_file(&home, "SE_CTR_HOME_BANNER_SHOW.wav"),
                page: find_file(&home, "SE_CTR_COMMON_SCROLL.wav"),
                done: find_file(&shop, "SE_DOWNLOAD_COMPLETE.wav"),
                adjust: find_file(&set, "SE_CTR_MSET_SLIDE_BTN_CENTER.wav"),
                mii_adjust: find_file(&mii, "SE_ADJUST_RIGHT.wav"),
                mii_select: find_file(&mii, "SE_DECIDE.wav"),
                mii_back: find_file(&mii, "SE_CANCEL.wav"),
                mii_color: find_file(&mii, "SE_COLOR.wav"),
                shop_move: find_file(&shop, "SE_MENU_SCROLL_CLICK.wav"),
                shop_select: find_file(&shop, "SE_DECIDE.wav"),
                shop_back: find_file(&shop, "SE_CANCEL.wav"),
                log_move: find_file(&log, "SE_CTR_PLOG_BOOK_PAGE_RIGHT.wav"),
                log_select: find_file(&log, "SE_CTR_PLOG_BOOK_SELECT_ICON.wav"),
                log_back: find_file(&log, "SE_CTR_PLOG_CANCEL.wav"),
                set_move: find_file(&set, "SE_CTR_MSET_SLIDE_BTN_EDGE.wav"),
                set_select: find_file(&set, "SE_CTR_MSET_SLIDE_BTN_CENTER.wav"),
                set_back: find_file(&home, "SE_CTR_COMMON_CANCEL.wav"),
                app_banners,
            }
        }
        Mode::Wii => {
            // Accurate Wii Menu sounds: hover tick, button select, cancel, channel open/close,
            // page next/prev, alert and warning. The old Message Board / Shop samples are not
            // used for navigation any more.
            let menu = a.join("wii/menu");
            let sfx = a.join("wii/sfx");
            SoundBank {
                start: sfx_file(&sfx, "WII-START.wav"),
                mov: sfx_file(&menu, "hover.mp3"),
                sel: sfx_file(&menu, "select.mp3"),
                back: sfx_file(&menu, "cancel.mp3"),
                notify: sfx_file(&menu, "alert.mp3"),
                error: sfx_file(&menu, "warn.mp3"),
                open: sfx_file(&menu, "channel_open.mp3"),
                page: sfx_file(&menu, "nextprev.mp3"),
                done: sfx_file(&sfx, "COPY-FINISH.wav"),
                adjust: sfx_file(&menu, "nextprev.mp3"),
                mii_adjust: sfx_file(&menu, "hover.mp3"),
                mii_select: sfx_file(&menu, "select.mp3"),
                mii_back: sfx_file(&menu, "cancel.mp3"),
                mii_color: sfx_file(&menu, "label_appear.mp3"),
                shop_move: sfx_file(&menu, "hover.mp3"),
                shop_select: sfx_file(&menu, "select.mp3"),
                shop_back: sfx_file(&menu, "cancel.mp3"),
                log_move: sfx_file(&menu, "hover.mp3"),
                log_select: sfx_file(&menu, "select.mp3"),
                log_back: sfx_file(&menu, "cancel.mp3"),
                set_move: sfx_file(&menu, "hover.mp3"),
                set_select: sfx_file(&menu, "select.mp3"),
                set_back: sfx_file(&menu, "cancel.mp3"),
                app_banners: Vec::new(),
            }
        }
        Mode::WiiU => {
            // Wii U system UI sounds from the console common sound bank (BANK_COMMON):
            // 240 cursor, 244 select, 247 back, 248 notification, 246 error, 245 extra.
            let sx = a.join("wiiu/sfx");
            SoundBank {
                start: find_file(&a.join("wiiu/soundtrack"), "BGM_STR_BOOT_TV.dspadpcm.flac")
                    .or_else(|| sfx_file(&sx, "select.wav")),
                mov: sfx_file(&sx, "cursor.wav"),
                sel: sfx_file(&sx, "select.wav"),
                back: sfx_file(&sx, "back.wav"),
                notify: sfx_file(&sx, "notify.wav"),
                error: sfx_file(&sx, "error.wav"),
                open: sfx_file(&sx, "select.wav"),
                page: sfx_file(&sx, "cursor.wav"),
                done: sfx_file(&sx, "extra.wav"),
                adjust: sfx_file(&sx, "cursor.wav"),
                mii_adjust: sfx_file(&sx, "cursor.wav"),
                mii_select: sfx_file(&sx, "select.wav"),
                mii_back: sfx_file(&sx, "back.wav"),
                mii_color: sfx_file(&sx, "cursor.wav"),
                shop_move: sfx_file(&sx, "cursor.wav"),
                shop_select: sfx_file(&sx, "select.wav"),
                shop_back: sfx_file(&sx, "back.wav"),
                log_move: sfx_file(&sx, "cursor.wav"),
                log_select: sfx_file(&sx, "select.wav"),
                log_back: sfx_file(&sx, "back.wav"),
                set_move: sfx_file(&sx, "cursor.wav"),
                set_select: sfx_file(&sx, "select.wav"),
                set_back: sfx_file(&sx, "back.wav"),
                app_banners: Vec::new(),
            }
        }
        Mode::Ps1 => {
            // PlayStation BIOS sounds (SCPH-1001) in assets/ps1/sfx: startup sequence,
            // chimes, whoosh and the low BIOS rumble.
            let sx = a.join("ps1/sfx");
            SoundBank {
                start: sfx_file(&sx, "start.wav"),
                mov: sfx_file(&sx, "mov.wav"),
                sel: sfx_file(&sx, "sel.wav"),
                back: sfx_file(&sx, "back.wav"),
                notify: sfx_file(&sx, "notify.wav"),
                error: sfx_file(&sx, "error.wav"),
                open: sfx_file(&sx, "open.wav"),
                page: sfx_file(&sx, "page.wav"),
                done: sfx_file(&sx, "done.wav"),
                adjust: sfx_file(&sx, "adjust.wav"),
                mii_adjust: sfx_file(&sx, "adjust.wav"),
                mii_select: sfx_file(&sx, "sel.wav"),
                mii_back: sfx_file(&sx, "back.wav"),
                mii_color: sfx_file(&sx, "adjust.wav"),
                shop_move: sfx_file(&sx, "mov.wav"),
                shop_select: sfx_file(&sx, "sel.wav"),
                shop_back: sfx_file(&sx, "back.wav"),
                log_move: sfx_file(&sx, "mov.wav"),
                log_select: sfx_file(&sx, "sel.wav"),
                log_back: sfx_file(&sx, "back.wav"),
                set_move: sfx_file(&sx, "mov.wav"),
                set_select: sfx_file(&sx, "sel.wav"),
                set_back: sfx_file(&sx, "back.wav"),
                app_banners: Vec::new(),
            }
        }
    }
}

/// Screen sound context: 0 general, 1 home, 2 setup, 3 Mii Maker, 4 eShop,
/// 5 activity/messages, 6 settings, 7 profiles.
pub fn sfx_ctx_for(screen: &Screen) -> u8 {
    match screen {
        Screen::Home { .. } => 1,
        Screen::YtHome { .. } | Screen::YtSearch { .. } | Screen::YtList { .. } => 1,
        Screen::Setup { .. } => 2,
        Screen::Mii { .. } => 3,
        Screen::ShopWizard { .. } | Screen::Shop { .. } | Screen::FreeShop { .. } | Screen::PluginStore { .. } | Screen::Popular { .. } | Screen::Search { .. } | Screen::ManualForm { .. } => 4,
        Screen::ActivityLog { .. } | Screen::Notifications { .. } => 5,
        Screen::Settings { .. } | Screen::BannerPick { .. } | Screen::InternetSettings { .. } | Screen::Input { .. } | Screen::AccountSettings { .. } => 6,
        Screen::Chat { .. } => 5,
        Screen::Friends { .. } | Screen::CloudAuth { .. } => 7,
        Screen::Profiles { .. } | Screen::ProfileEdit { .. } | Screen::ProfileDelete { .. } => 7,
        _ => 0,
    }
}

pub fn pick_sfx(sb: &SoundBank, ctx: u8, kind: SfxKind) -> Option<PathBuf> {
    // Context sounds first (Mii Maker, eShop, Activity Log, Settings), then the mode sounds.
    let contextual = match (ctx, kind) {
        (3, SfxKind::Move) | (3, SfxKind::Adjust) => sb.mii_adjust.clone(),
        (3, SfxKind::Select) => sb.mii_select.clone(),
        (3, SfxKind::Back) => sb.mii_back.clone(),
        (4, SfxKind::Move) => sb.shop_move.clone(),
        (4, SfxKind::Select) => sb.shop_select.clone(),
        (4, SfxKind::Back) => sb.shop_back.clone(),
        (5, SfxKind::Move) => sb.log_move.clone(),
        (5, SfxKind::Select) => sb.log_select.clone(),
        (5, SfxKind::Back) => sb.log_back.clone(),
        (6, SfxKind::Move) => sb.set_move.clone(),
        (6, SfxKind::Select) => sb.set_select.clone(),
        (6, SfxKind::Back) => sb.set_back.clone(),
        _ => None,
    };
    if contextual.is_some() {
        return contextual;
    }
    match kind {
        SfxKind::Move => sb.mov.clone().or_else(|| sb.sel.clone()),
        SfxKind::Select => sb.sel.clone().or_else(|| sb.open.clone()),
        SfxKind::Back => sb.back.clone(),
        SfxKind::Notify => sb.notify.clone().or_else(|| sb.sel.clone()),
        SfxKind::Error => sb.error.clone().or_else(|| sb.back.clone()),
        SfxKind::Open => sb.open.clone().or_else(|| sb.sel.clone()),
        SfxKind::OpenApp(name) => sb
            .app_banners
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, p)| p.clone())
            .or_else(|| sb.open.clone())
            .or_else(|| sb.sel.clone()),
        SfxKind::Page => sb.page.clone().or_else(|| sb.mov.clone()),
        SfxKind::Done => sb.done.clone().or_else(|| sb.notify.clone()),
        SfxKind::Adjust => sb.adjust.clone().or_else(|| sb.mov.clone()),
    }
}

pub fn collect_tracks(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    let mut entries: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
    entries.sort();
    for p in entries {
        if p.is_dir() {
            collect_tracks(&p, out);
        } else if p.is_file() {
            let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
            if ext == "mp3" || ext == "flac" || ext == "ogg" || ext == "m4a" || ext == "opus" {
                out.push(p);
            }
        }
    }
}

/// Every music track for the mode's home screens, the eShop screens and the first-time setup.
/// The setup playlist uses the real setup/boot music of the console, so the music changes
/// when setup ends and the home menu playlist starts.
fn low_name(p: &PathBuf) -> String {
    p.file_name().map(|f| f.to_string_lossy().to_ascii_lowercase()).unwrap_or_default()
}

fn move_front(list: &mut Vec<PathBuf>, pred: impl Fn(&str) -> bool) {
    if let Some(i) = list.iter().position(|p| pred(&low_name(p))) {
        let p = list.remove(i);
        list.insert(0, p);
    }
}

fn find_track(list: &[PathBuf], pred: impl Fn(&str) -> bool) -> Option<PathBuf> {
    list.iter().find(|p| pred(&low_name(p))).cloned()
}

/// The track that plays first on the home screen: the console's own home menu music.
pub fn primary_home_track(mode: Mode) -> &'static str {
    match mode {
        Mode::ThreeDs => "home menu - main theme.mp3",
        Mode::Wii => "wii system software - 01. wii menu",
        Mode::WiiU => "bgm_wood_main",
        Mode::Ps1 => "",
    }
}

/// Music for the 3DS Nintendo Network ID setup steps:
/// 1 = account ID / account type (Setup Phase 1), 2 = email (Phase 2), 3 = password (Phase 3),
/// 4 = account created jingle (Complete step when signing in).
pub fn setup_phase_track(home: &[PathBuf], mode: Mode, phase: u8) -> Option<PathBuf> {
    if mode != Mode::ThreeDs || phase == 0 {
        return None;
    }
    let needle = match phase {
        1 => "nintendo network id settings - setup phase 1",
        2 => "nintendo network id settings - setup phase 2",
        3 => "nintendo network id settings - setup phase 3",
        4 => "nintendo network id settings - jingle account created",
        _ => return None,
    };
    find_track(home, |n| n == needle || n.contains(needle))
}

/// The 3DS "System - Initial Setup" music used for the setup steps before the account steps.
pub fn initial_setup_track(home: &[PathBuf]) -> Option<PathBuf> {
    find_track(home, |n| n == "system - initial setup.mp3").or_else(|| find_track(home, |n| n.contains("initial setup")))
}

/// The Nintendo Network ID Settings music for the account settings screen (3DS).
pub fn account_tracks(home: &[PathBuf], mode: Mode) -> Vec<PathBuf> {
    if mode != Mode::ThreeDs {
        return Vec::new();
    }
    let mut v = Vec::new();
    if let Some(p) = find_track(home, |n| n.contains("account settings")) {
        v.push(p);
    }
    for p in home {
        if low_name(p).contains("nintendo network id settings") && !v.contains(p) {
            v.push(p.clone());
        }
    }
    v
}

pub fn build_playlists(root: &Path, mode: Mode) -> (Vec<PathBuf>, Vec<PathBuf>, Vec<PathBuf>, Vec<PathBuf>) {
    let a = root.join("assets");
    let mut home = Vec::new();
    match mode {
        Mode::ThreeDs => {
            collect_tracks(&a.join("3ds/soundtrack-v6"), &mut home);
            move_front(&mut home, |n| n == "home menu - main theme.mp3");
        }
        Mode::Wii => {
            collect_tracks(&a.join("wii/soundtrack"), &mut home);
            collect_tracks(&a.join("wii/software-music"), &mut home);
            move_front(&mut home, |n| n.contains("wii system software - 01. wii menu"));
            move_front(&mut home, |n| n == "wii system soundtrack [flac]__01 wii menu.flac");
        }
        Mode::WiiU => {
            collect_tracks(&a.join("wiiu/soundtrack"), &mut home);
            move_front(&mut home, |n| n.contains("bgm_wood_main"));
            move_front(&mut home, |n| n.contains("top_menu") && !n.contains("drc"));
        }
        Mode::Ps1 => collect_tracks(&a.join("ps1/soundtrack"), &mut home),
    }
    // Shop music: each console uses its own shop soundtrack, never another console's.
    // 3DS: the 3DS eShop menu tracks. Wii: the Wii Shop Channel tracks from the Wii folders.
    // Wii U: the Wii U eShop track (BGM_WAGONU) from the Wii U soundtrack.
    let mut eshop: Vec<PathBuf> = Vec::new();
    match mode {
        Mode::ThreeDs => collect_tracks(&a.join("eshop/soundtrack"), &mut eshop),
        Mode::Wii => {
            for p in &home {
                if low_name(p).contains("shop channel") && !eshop.contains(p) {
                    eshop.push(p.clone());
                }
            }
            move_front(&mut eshop, |n| n.contains("main theme"));
        }
        Mode::WiiU => {
            if let Some(p) = find_track(&home, |n| n.contains("wagonu")) {
                eshop.push(p);
            }
        }
        Mode::Ps1 => {
            for p in &home {
                if low_name(p).contains("store") || low_name(p).contains("shop") {
                    eshop.push(p.clone());
                }
            }
        }
    }
    if eshop.is_empty() {
        eshop = home.iter().take(1).cloned().collect();
    }
    let name_of = |p: &PathBuf| p.file_name().map(|f| f.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    let mut setup: Vec<PathBuf> = Vec::new();
    let mut settings: Vec<PathBuf> = Vec::new();
    match mode {
        // 3DS: the real 3DS "System - Initial Setup" music first, then the Nintendo Network ID
        // setup phases and Miiverse Setup. System Settings uses the System Settings music.
        Mode::ThreeDs => {
            if let Some(p) = home.iter().find(|p| name_of(p) == "system - initial setup.mp3") {
                setup.push(p.clone());
            } else if let Some(p) = home.iter().find(|p| name_of(p).contains("initial setup")) {
                setup.push(p.clone());
            }
            for p in &home {
                let n = name_of(p);
                if (n.contains("setup phase") || n == "miiverse - setup.mp3") && !setup.contains(p) {
                    setup.push(p.clone());
                }
            }
            if setup.is_empty() {
                setup = home.iter().take(1).cloned().collect();
            }
            for p in &home {
                if name_of(p).contains("system settings") {
                    settings.push(p.clone());
                }
            }
            move_front(&mut settings, |n| n == "system settings - main theme.mp3");
        }
        // Wii: the Wii Menu startup tune for setup, the Wii settings music for Wii Options.
        Mode::Wii => {
            if let Some(p) = home.iter().find(|p| name_of(p).contains("startup")) {
                setup.push(p.clone());
            }
            for p in &home {
                if name_of(p).contains("settings") || name_of(p).contains("option") {
                    settings.push(p.clone());
                }
            }
        }
        // Wii U: the Wii U boot music for setup, the Wii U settings music for System Settings.
        Mode::WiiU => {
            if let Some(p) = home.iter().find(|p| name_of(p).contains("boot_tv")) {
                setup.push(p.clone());
            }
            if setup.is_empty() {
                if let Some(p) = home.iter().find(|p| name_of(p).contains("boot")) {
                    setup.push(p.clone());
                }
            }
            for p in &home {
                if name_of(p).contains("setting") {
                    settings.push(p.clone());
                }
            }
        }
        // PS1: the BIOS has no menu music; setup and Console Settings use tracks added to
        // assets/ps1/soundtrack with "boot"/"startup" or "setting" in the name.
        Mode::Ps1 => {
            if let Some(p) = home.iter().find(|p| name_of(p).contains("startup") || name_of(p).contains("boot")) {
                setup.push(p.clone());
            }
            for p in &home {
                if name_of(p).contains("setting") {
                    settings.push(p.clone());
                }
            }
        }
    }
    if setup.is_empty() {
        setup = home.iter().take(1).cloned().collect();
    }
    if settings.is_empty() {
        settings = home.iter().take(1).cloned().collect();
    }
    (home, eshop, setup, settings)
}
