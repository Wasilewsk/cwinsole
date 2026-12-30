//! Rendering for cwinsole.
//! Each mode looks like the real console UI:
//! - Nintendo 3DS: light grey HOME Menu, status bar (Internet, time, battery),
//!   small applet strip and big software tiles on the lower screen.
//! - Nintendo Wii: pale grey/blue Wii Menu, Wii logo, channel grid 4x3, page arrows,
//!   bottom bar with the round Wii button and Message Board envelope.
//! - Wii U: dark blue background, user icon top-left, clock top-right, tile grid.
//! Setup wizards use a style that matches each console as well.

use crate::config::*;
use crate::draw::{blit_fit, rgb, Canvas, Img, Text, H, W};
use crate::{
    draw_mii_art, setup_steps, DownloadItem, EditProfile, GlobalConfig, HomeApp, HomeItem, Screen,
    SetupStep, ASPECTS, LANGS, MII_EYE, MII_HAIR, MII_SHIRT, MII_SKIN, POPULAR, REGIONS,
};
use std::collections::HashMap;

pub const PROFILE_COLORS: [u32; 8] = [
    0xE60012, 0x0091D2, 0x00A651, 0xF5A623, 0x8E44AD, 0xFF6FA5, 0x00B8A9, 0xE67E22,
];

pub fn home_cols(mode: Mode) -> usize {
    match mode {
        Mode::ThreeDs => 4,
        Mode::Wii => 4,
        Mode::WiiU => 5,
        Mode::Ps1 => 4,
    }
}

pub fn home_rows(mode: Mode) -> usize {
    match mode {
        Mode::ThreeDs => 2,
        Mode::Wii => 3,
        Mode::WiiU => 3,
        Mode::Ps1 => 2,
    }
}

pub struct DrawCtx<'a> {
    pub mode: Option<Mode>,
    pub data: Option<&'a ModeData>,
    pub cfg: &'a GlobalConfig,
    pub banners: &'a HashMap<String, Img>,
    pub downloads: &'a [DownloadItem],
    pub toast: &'a str,
    pub tick: u64,
    pub music: &'a str,
    pub root: &'a std::path::Path,
    pub chat: &'a [crate::cloud::ChatMsg],
    pub friends: &'a [crate::cloud::FriendInfo],
    pub yt_favorites: usize,
    pub yt_history: usize,
    pub yt_favorites_list: &'a [crate::youtube::YtVideo],
    pub yt_history_list: &'a [crate::youtube::YtVideo],
    pub plugin_store: &'a [crate::cloud::StorePlugin],
}

impl<'a> DrawCtx<'a> {
    fn accent(&self) -> u32 {
        let idx = self.data.map(|d| d.settings.accent as usize % 4).unwrap_or(0);
        match self.mode.unwrap_or(Mode::ThreeDs) {
            Mode::ThreeDs => [rgb(230, 0, 18), rgb(0, 145, 210), rgb(0, 166, 81), rgb(245, 166, 35)][idx],
            Mode::Wii => [rgb(0, 148, 222), rgb(60, 170, 90), rgb(255, 112, 67), rgb(140, 90, 200)][idx],
            Mode::WiiU => [rgb(0, 170, 220), rgb(230, 0, 18), rgb(0, 166, 81), rgb(245, 166, 35)][idx],
            // PlayStation: classic blue with red, green and yellow accents.
            Mode::Ps1 => [rgb(0, 112, 204), rgb(214, 40, 50), rgb(0, 150, 90), rgb(240, 170, 30)][idx],
        }
    }

    fn profile(&self) -> Option<&Profile> {
        self.data.and_then(|d| d.current())
    }

    fn player(&self) -> String {
        if let Some(p) = self.profile() {
            return p.name.clone();
        }
        self.data
            .map(|d| d.settings.player_name.clone())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "Player".into())
    }
}

// ---------------- palette ----------------

#[derive(Clone, Copy)]
struct Pal {
    top: u32,
    bottom: u32,
    panel: u32,
    panel_edge: u32,
    item: u32,
    item_sel: u32,
    text: u32,
    sub: u32,
    hint: u32,
    accent: u32,
    light: bool,
}

fn palette(ctx: &DrawCtx) -> Pal {
    let accent = ctx.accent();
    match ctx.mode.unwrap_or(Mode::ThreeDs) {
        Mode::ThreeDs => Pal {
            top: rgb(238, 239, 243),
            bottom: rgb(222, 223, 228),
            panel: rgb(250, 250, 252),
            panel_edge: rgb(206, 210, 218),
            item: rgb(255, 255, 255),
            item_sel: rgb(228, 240, 248),
            text: rgb(42, 46, 58),
            sub: rgb(96, 104, 120),
            hint: rgb(88, 96, 112),
            accent,
            light: true,
        },
        Mode::Wii => Pal {
            top: rgb(240, 243, 247),
            bottom: rgb(212, 221, 232),
            panel: rgb(252, 253, 255),
            panel_edge: rgb(184, 194, 208),
            item: rgb(255, 255, 255),
            item_sel: rgb(224, 240, 253),
            text: rgb(42, 50, 66),
            sub: rgb(100, 112, 130),
            hint: rgb(88, 100, 118),
            accent: rgb(0, 148, 222),
            light: true,
        },
        Mode::WiiU => Pal {
            top: rgb(10, 24, 40),
            bottom: rgb(24, 66, 104),
            panel: rgb(22, 38, 56),
            panel_edge: rgb(54, 82, 112),
            item: rgb(30, 48, 68),
            item_sel: rgb(48, 80, 112),
            text: rgb(244, 248, 252),
            sub: rgb(166, 192, 214),
            hint: rgb(156, 186, 210),
            accent,
            light: false,
        },
        // PlayStation: dark grey-blue background, light text.
        Mode::Ps1 => Pal {
            top: rgb(26, 28, 38),
            bottom: rgb(48, 56, 78),
            panel: rgb(32, 36, 50),
            panel_edge: rgb(74, 84, 108),
            item: rgb(42, 46, 62),
            item_sel: rgb(60, 72, 100),
            text: rgb(244, 246, 250),
            sub: rgb(170, 180, 198),
            hint: rgb(162, 174, 194),
            accent,
            light: false,
        },
    }
}

// ---------------- basic helpers ----------------

fn time_hms() -> String {
    chrono::Local::now().format("%H:%M").to_string()
}

fn date_md() -> String {
    chrono::Local::now().format("%-m/%-d").to_string()
}

fn weekday() -> String {
    chrono::Local::now().format("%a").to_string()
}

fn long_date() -> String {
    chrono::Local::now().format("%A, %B %-d").to_string()
}

fn pattern_squares(c: &mut Canvas, x0: i32, y0: i32, x1: i32, y1: i32, cell: i32, gap: i32, color: u32, r: i32) {
    let mut y = y0;
    while y < y1 {
        let mut x = x0;
        while x < x1 {
            if x + cell > 0 && y + cell > 0 && x < W as i32 && y < H as i32 {
                c.round_rect(x, y, cell, cell, r, color);
            }
            x += cell + gap;
        }
        y += cell + gap;
    }
}

fn draw_bg(c: &mut Canvas, ctx: &DrawCtx, p: &Pal) {
    match ctx.mode {
        Some(Mode::ThreeDs) => {
            c.gradient_v(p.top, p.bottom);
            pattern_squares(c, -18, -10, W as i32, H as i32, 62, 14, rgb(230, 232, 236), 12);
        }
        Some(Mode::Wii) => {
            c.gradient_v(p.top, p.bottom);
            pattern_squares(c, 0, 0, W as i32, H as i32, 78, 22, rgb(232, 236, 242), 16);
        }
        Some(Mode::WiiU) => {
            c.gradient_v(p.top, p.bottom);
            // diagonal lines like the Wii U Menu background
            let line_c = rgb(18, 40, 62);
            let mut k = -(H as i32);
            while k < W as i32 {
                let mut y = 0;
                while y < H as i32 {
                    let x = k + y;
                    if x >= 0 && x < W as i32 {
                        c.rect(x, y, 3, 4, line_c);
                    }
                    y += 4;
                }
                k += 84;
            }
        }
        Some(Mode::Ps1) => {
            c.gradient_v(p.top, p.bottom);
            pattern_squares(c, -18, -10, W as i32, H as i32, 64, 16, rgb(34, 38, 52), 12);
        }
        None => {
            c.gradient_v(rgb(14, 22, 34), rgb(28, 46, 68));
        }
    }
}

fn draw_hints(c: &mut Canvas, t: &mut Text, x: f32, y: f32, hint: &str, color: u32) {
    t.draw(c, x, y, hint, 17.0, color);
}

fn draw_toast(c: &mut Canvas, t: &mut Text, ctx: &DrawCtx) {
    if ctx.toast.is_empty() {
        return;
    }
    c.round_rect(24, H as i32 - 54, W as i32 - 48, 38, 12, rgb(20, 20, 26));
    t.draw(c, 40.0, (H - 47) as f32, ctx.toast, 18.0, rgb(235, 235, 240));
}

fn draw_avatar(c: &mut Canvas, cx: i32, cy: i32, r: i32, prof: Option<&Profile>, fallback: u32) {
    let color = match prof {
        Some(p) => PROFILE_COLORS[p.color as usize % PROFILE_COLORS.len()],
        None => fallback,
    };
    c.round_rect(cx - r, cy - r, r * 2, r * 2, r, rgb(255, 255, 255));
    c.round_rect(cx - r + 3, cy - r + 3, r * 2 - 6, r * 2 - 6, r, color);
    let skin = match prof {
        Some(p) => MII_SKIN[p.skin as usize % MII_SKIN.len()],
        None => MII_SKIN[0],
    };
    let hair = match prof {
        Some(p) => MII_HAIR[p.hair_color as usize % MII_HAIR.len()],
        None => MII_HAIR[0],
    };
    let eye = match prof {
        Some(p) => MII_EYE[p.eye as usize % MII_EYE.len()],
        None => MII_EYE[0],
    };
    let shirt = match prof {
        Some(p) => MII_SHIRT[p.shirt as usize % MII_SHIRT.len()],
        None => MII_SHIRT[2],
    };
    let s = r * 2;
    // body
    c.round_rect(cx - s * 3 / 10, cy + s * 1 / 5, s * 3 / 5, s * 4 / 10, s / 8, shirt);
    // head
    c.round_rect(cx - s * 7 / 20, cy - s * 4 / 10, s * 7 / 10, s * 7 / 10, s * 3 / 10, skin);
    // hair
    c.round_rect(cx - s * 7 / 20, cy - s * 4 / 10, s * 7 / 10, s * 2 / 10, s / 8, hair);
    match prof.map(|p| p.hair % 5).unwrap_or(0) {
        1 => {
            c.round_rect(cx + s / 8, cy - s * 2 / 10, s * 2 / 10, s * 2 / 10, s / 16, hair);
        }
        2 => {
            c.round_rect(cx - s * 8 / 20, cy - s * 2 / 10, s / 12, s * 3 / 10, s / 24, hair);
            c.round_rect(cx + s * 6 / 20, cy - s * 2 / 10, s / 12, s * 3 / 10, s / 24, hair);
        }
        _ => {}
    }
    // eyes
    let e = (s / 16).max(1);
    c.round_rect(cx - s * 3 / 16, cy - s / 10, e, e + 1, e / 2, eye);
    c.round_rect(cx + s / 8, cy - s / 10, e, e + 1, e / 2, eye);
    // mouth
    c.round_rect(cx - s / 14, cy + s / 12, s / 7, s / 30, s / 60, rgb(138, 59, 59));
}

fn glyph(c: &mut Canvas, x: i32, y: i32, s: i32, app: HomeApp, color: u32) {
    let r = (s / 5).max(4);
    c.round_rect(x, y, s, s, r, color);
    let w = rgb(255, 255, 255);
    let f = |v: f32| -> i32 { x + (v * s as f32) as i32 };
    let g = |v: f32| -> i32 { y + (v * s as f32) as i32 };
    let u = |v: f32| -> i32 { ((v * s as f32) as i32).max(1) };
    match app {
        HomeApp::EShop => {
            // shopping bag
            c.round_frame(f(0.32), g(0.20), u(0.36), u(0.26), u(0.10), w, u(0.07));
            c.round_rect(f(0.24), g(0.38), u(0.52), u(0.38), u(0.07), w);
            c.round_rect(f(0.36), g(0.50), u(0.28), u(0.05), u(0.02), color);
        }
        HomeApp::Weather => {
            // sun and cloud
            c.round_rect(f(0.32), g(0.18), u(0.34), u(0.34), u(0.17), rgb(255, 224, 102));
            c.round_rect(f(0.18), g(0.46), u(0.60), u(0.22), u(0.11), w);
            c.round_rect(f(0.32), g(0.38), u(0.34), u(0.24), u(0.12), w);
        }
        HomeApp::MiiMaker => {
            c.round_rect(f(0.24), g(0.20), u(0.52), u(0.56), u(0.24), MII_SKIN[0]);
            c.round_rect(f(0.26), g(0.17), u(0.48), u(0.20), u(0.12), MII_HAIR[1]);
            c.round_rect(f(0.34), g(0.42), u(0.07), u(0.09), u(0.03), rgb(40, 30, 30));
            c.round_rect(f(0.59), g(0.42), u(0.07), u(0.09), u(0.03), rgb(40, 30, 30));
            c.round_rect(f(0.42), g(0.58), u(0.16), u(0.05), u(0.02), rgb(160, 80, 80));
        }
        HomeApp::Profiles => {
            c.round_rect(f(0.36), g(0.20), u(0.28), u(0.28), u(0.14), MII_SKIN[0]);
            c.round_rect(f(0.24), g(0.56), u(0.52), u(0.24), u(0.10), w);
            c.round_rect(f(0.44), g(0.58), u(0.12), u(0.20), u(0.04), color);
        }
        HomeApp::ActivityLog => {
            c.round_rect(f(0.22), g(0.50), u(0.14), u(0.28), u(0.03), w);
            c.round_rect(f(0.43), g(0.30), u(0.14), u(0.48), u(0.03), w);
            c.round_rect(f(0.64), g(0.42), u(0.14), u(0.36), u(0.03), w);
        }
        HomeApp::Notifications => {
            // envelope
            c.round_rect(f(0.20), g(0.30), u(0.60), u(0.42), u(0.07), w);
            c.round_rect(f(0.22), g(0.32), u(0.56), u(0.10), u(0.04), rgb(225, 230, 236));
            c.round_rect(f(0.46), g(0.44), u(0.08), u(0.08), u(0.03), color);
        }
        HomeApp::Downloads => {
            c.round_rect(f(0.44), g(0.20), u(0.12), u(0.34), u(0.03), w);
            c.round_rect(f(0.30), g(0.50), u(0.40), u(0.10), u(0.03), w);
            c.round_rect(f(0.40), g(0.58), u(0.20), u(0.08), u(0.03), w);
            c.round_rect(f(0.24), g(0.70), u(0.52), u(0.07), u(0.03), w);
        }
        HomeApp::Chat => {
            c.round_rect(f(0.18), g(0.22), u(0.64), u(0.44), u(0.16), w);
            c.round_rect(f(0.30), g(0.62), u(0.14), u(0.10), u(0.03), w);
            c.round_rect(f(0.30), g(0.34), u(0.10), u(0.10), u(0.05), color);
            c.round_rect(f(0.45), g(0.34), u(0.10), u(0.10), u(0.05), color);
            c.round_rect(f(0.60), g(0.34), u(0.10), u(0.10), u(0.05), color);
        }
        HomeApp::Friends => {
            c.round_rect(f(0.22), g(0.26), u(0.24), u(0.24), u(0.12), MII_SKIN[0]);
            c.round_rect(f(0.54), g(0.26), u(0.24), u(0.24), u(0.12), MII_SKIN[1]);
            c.round_rect(f(0.16), g(0.56), u(0.36), u(0.20), u(0.08), w);
            c.round_rect(f(0.48), g(0.56), u(0.36), u(0.20), u(0.08), w);
        }
        HomeApp::Settings => {
            let cx = f(0.5);
            let cy = g(0.5);
            c.round_rect(cx - u(0.26), cy - u(0.10), u(0.52), u(0.20), u(0.09), w);
            c.round_rect(cx - u(0.10), cy - u(0.26), u(0.20), u(0.52), u(0.09), w);
            c.round_rect(cx - u(0.18), cy - u(0.18), u(0.36), u(0.36), u(0.18), w);
            c.round_rect(cx - u(0.08), cy - u(0.08), u(0.16), u(0.16), u(0.08), color);
        }
        HomeApp::YouTube => {
            // red rounded box with a white play triangle
            c.round_rect(f(0.16), g(0.24), u(0.68), u(0.52), u(0.14), rgb(255, 0, 0));
            c.round_rect(f(0.42), g(0.35), u(0.12), u(0.30), u(0.03), w);
            c.round_rect(f(0.48), g(0.40), u(0.10), u(0.20), u(0.03), w);
            c.round_rect(f(0.54), g(0.45), u(0.07), u(0.10), u(0.02), w);
        }
        HomeApp::Game(_) => {
            // game disc
            c.round_rect(f(0.20), g(0.20), u(0.60), u(0.60), u(0.30), w);
            c.round_rect(f(0.30), g(0.30), u(0.40), u(0.40), u(0.20), color);
            c.round_rect(f(0.44), g(0.44), u(0.12), u(0.12), u(0.06), w);
        }
    }
}

fn brackets(c: &mut Canvas, x: i32, y: i32, w: i32, h: i32, len: i32, th: i32, color: u32) {
    // corner brackets like the 3DS HOME Menu selection
    c.round_rect(x, y, len, th, th / 2, color);
    c.round_rect(x, y, th, len, th / 2, color);
    c.round_rect(x + w - len, y, len, th, th / 2, color);
    c.round_rect(x + w - th, y, th, len, th / 2, color);
    c.round_rect(x, y + h - th, len, th, th / 2, color);
    c.round_rect(x, y + h - len, th, len, th / 2, color);
    c.round_rect(x + w - len, y + h - th, len, th, th / 2, color);
    c.round_rect(x + w - th, y + h - len, th, len, th / 2, color);
}

fn home_banner<'a>(ctx: &'a DrawCtx, it: &HomeItem) -> Option<&'a Img> {
    if let HomeApp::Game(i) = it.app {
        let d = ctx.data?;
        let g = d.library.get(i)?;
        return ctx.banners.get(&g.id);
    }
    None
}

// ---------------- general screens ----------------

pub fn draw_screen(c: &mut Canvas, t: &mut Text, ctx: &DrawCtx, screen: &Screen) {
    let pal = palette(ctx);
    draw_bg(c, ctx, &pal);
    match screen {
        Screen::Choose { sel } => draw_choose(c, t, *sel),
        Screen::Reset { sel } => draw_reset(c, t, *sel),
        Screen::Setup { step, lang, region, aspect, name, account_id, acct, email, pass, user, amode, afield, abusy, pin, pin2, net, err } => {
            draw_setup(c, t, ctx, &pal, *step, *lang, *region, *aspect, name, account_id, *acct, email, pass, user, *amode, *afield, *abusy, pin, pin2, *net, err)
        }
        Screen::Profiles { sel } => draw_profiles(c, t, ctx, &pal, *sel),
        Screen::ProfileEdit { edit, field, is_new, err } => draw_profile_edit(c, t, ctx, &pal, edit, *field, *is_new, err),
        Screen::ProfileDelete { sel } => draw_profile_delete(c, t, ctx, &pal, *sel),
        Screen::ActivityLog { sel } => draw_activity(c, t, ctx, &pal, *sel),
        Screen::Notifications { sel } => draw_notifications(c, t, ctx, &pal, *sel),
        Screen::Home { sel } => draw_home(c, t, ctx, &pal, *sel),
        Screen::ShopWizard { step, use_steam, use_epic, use_itch, use_manual } => {
            draw_wizard(c, t, ctx, &pal, *step, [*use_steam, *use_epic, *use_itch, *use_manual])
        }
        Screen::Shop { sel } => draw_shop(c, t, ctx, &pal, *sel),
        Screen::Popular { sel } => draw_popular(c, t, ctx, &pal, *sel),
        Screen::FreeShop { sel } => draw_free_shop(c, t, ctx, &pal, *sel),
        Screen::PluginStore { sel, loading, err } => draw_plugin_store(c, t, ctx, &pal, *sel, *loading, err),
        Screen::Online { sel, game, room, invites, msg, .. } => draw_online(c, t, ctx, &pal, *sel, *game, room.as_ref(), invites, msg),
        Screen::VoiceCall { friend, status } => draw_voice_call(c, t, ctx, &pal, friend, status),
        Screen::Search { source, query, items, sel, focus, loading, error } => {
            draw_search(c, t, ctx, &pal, source, query, items, *sel, *focus, *loading, error)
        }
        Screen::ManualForm { title, path, banner, focus, error } => {
            draw_manual_form(c, t, ctx, &pal, title, path, banner, *focus, error)
        }
        Screen::Weather { info, error, loading } => draw_weather(c, t, ctx, &pal, info.as_ref(), error, *loading),
        Screen::Mii { name, field, skin, hair, hair_color, eye, shirt, msg } => {
            draw_mii(c, t, ctx, &pal, name, *field, *skin, *hair, *hair_color, *eye, *shirt, msg)
        }
        Screen::Settings { cat, sel } => draw_settings(c, t, ctx, &pal, *cat, *sel),
        Screen::Chat { input, loading, err } => draw_chat(c, t, ctx, &pal, input, *loading, err),
        Screen::Friends { sel, loading, err } => draw_friends(c, t, ctx, &pal, *sel, *loading, err),
        Screen::CloudAuth { mode, email, password, username, field, busy, err } => draw_cloud_auth(c, t, ctx, &pal, *mode, email, password, username, *field, *busy, err),
        Screen::AccountSettings { sel } => draw_account_settings(c, t, ctx, &pal, *sel),
        Screen::ChannelLaunch { sel, button } => draw_channel_launch(c, t, ctx, &pal, *sel, *button),
        Screen::InternetSettings { sel, adapters, msg } => draw_internet_settings(c, t, ctx, &pal, *sel, adapters, msg),
        Screen::BannerPick { sel } => draw_banner_pick(c, t, ctx, &pal, *sel),
        Screen::Downloads { sel } => draw_downloads(c, t, ctx, &pal, *sel),
        Screen::YtHome { sel } => draw_yt_home(c, t, ctx, &pal, *sel),
        Screen::YtSearch { query, items, sel, focus, loading, error } => {
            draw_yt_search(c, t, ctx, &pal, query, items, *sel, *focus, *loading, error)
        }
        Screen::YtList { kind, sel, msg } => draw_yt_list(c, t, ctx, &pal, *kind, *sel, msg),
        Screen::Input { title, value, .. } => draw_input(c, t, ctx, &pal, title, value),
        Screen::Confirm { msg, yes, action } => draw_confirm(c, t, ctx, &pal, msg, *yes, matches!(action, crate::ConfirmAct::EnablePlugins)),
        Screen::Message { title, body } => draw_message(c, t, ctx, &pal, title, body),
    }
    draw_toast(c, t, ctx);
}

fn draw_choose(c: &mut Canvas, t: &mut Text, sel: usize) {
    c.gradient_v(rgb(12, 20, 32), rgb(26, 44, 66));
    t.draw_centered(c, W as f32 / 2.0, 48.0, "cwinsole", 64.0, rgb(240, 245, 255));
    t.draw_centered(c, W as f32 / 2.0, 124.0, "Turn your Windows PC into a console", 24.0, rgb(170, 195, 220));
    let items: [(&str, &str, u32); 5] = [
        ("Nintendo 3DS", "Dual screen HOME Menu, eShop, Mii Maker, Weather", rgb(230, 0, 18)),
        ("Nintendo Wii", "Wii Menu channels, Wii Shop, Mii Channel, Forecast", rgb(0, 160, 233)),
        ("Nintendo Wii U", "Wii U Menu tiles, eShop, Mii Maker, profiles", rgb(0, 154, 199)),
        ("Sony PlayStation", "PlayStation menu, PlayStation Store, Character Maker, profiles", rgb(0, 100, 190)),
        ("Reset data", "Delete mode data or all data", rgb(110, 110, 125)),
    ];
    for (i, (name, desc, color)) in items.iter().enumerate() {
        let y = 160 + i as i32 * 98;
        let selected = i == sel;
        c.round_rect(190, y, 900, 88, 18, if selected { rgb(40, 56, 78) } else { rgb(26, 38, 54) });
        c.round_rect(190, y, 16, 88, 8, *color);
        if selected {
            c.frame(186, y - 4, 908, 96, 3, rgb(245, 245, 255));
        }
        t.draw(c, 232.0, y as f32 + 12.0, name, 32.0, rgb(245, 248, 255));
        t.draw(c, 232.0, y as f32 + 52.0, desc, 18.0, rgb(170, 190, 210));
    }
    draw_hints(c, t, 40.0, (H - 40) as f32, "Up and Down: choose mode   Enter: start   Ctrl+Q: quit", rgb(190, 205, 220));
}

fn draw_reset(c: &mut Canvas, t: &mut Text, sel: usize) {
    t.draw_centered(c, W as f32 / 2.0, 70.0, "Reset data", 48.0, rgb(240, 245, 255));
    let labels = [
        "Reset Nintendo 3DS data",
        "Reset Nintendo Wii data",
        "Reset Nintendo Wii U data",
        "Reset Sony PlayStation data",
        "Reset all data",
        "Back",
    ];
    for (i, l) in labels.iter().enumerate() {
        let y = 170 + i as i32 * 72;
        let selected = i == sel;
        c.round_rect(320, y, 640, 62, 14, if selected { rgb(50, 66, 90) } else { rgb(30, 42, 60) });
        if selected {
            c.frame(316, y - 4, 648, 70, 3, rgb(245, 245, 255));
        }
        t.draw_centered(c, W as f32 / 2.0, y as f32 + 17.0, l, 26.0, rgb(240, 244, 250));
    }
    draw_hints(c, t, 40.0, (H - 40) as f32, "Up and Down: choose   Enter: select   Backspace: back", rgb(190, 205, 220));
}

// ---------------- headers / panels for app screens ----------------

fn draw_header(c: &mut Canvas, t: &mut Text, ctx: &DrawCtx, p: &Pal, title: &str) {
    // thin accent bar at top
    c.rect(0, 0, W as i32, 5, p.accent);
    let prof = ctx.profile();
    let fallback = PROFILE_COLORS[0];
    draw_avatar(c, 50, 48, 24, prof, fallback);
    t.draw(c, 86.0, 16.0, title, 30.0, p.text);
    let sub = match prof {
        Some(x) => format!("{}  -  cwinsole ID {}", x.name, x.account_id),
        None => format!("Player: {}", ctx.player()),
    };
    t.draw(c, 86.0, 50.0, &sub, 15.0, p.sub);
    let clock = time_hms();
    let date = long_date();
    t.draw_right(c, (W - 32) as f32, 18.0, &clock, 30.0, p.text);
    t.draw_right(c, (W - 32) as f32, 52.0, &date, 16.0, p.sub);
    c.rect(28, 78, W as i32 - 56, 2, p.panel_edge);
}

fn panel(c: &mut Canvas, x: i32, y: i32, w: i32, h: i32, p: &Pal) {
    if p.light {
        c.round_rect(x, y + 3, w, h, 18, rgb(196, 200, 210));
    }
    c.round_rect(x, y, w, h, 18, p.panel);
    if p.light {
        c.round_frame(x, y, w, h, 18, p.panel_edge, 2);
    } else {
        c.round_frame(x, y, w, h, 18, p.panel_edge, 2);
    }
    c.round_rect(x + 16, y, 96, 5, 2, p.accent);
}

fn row(c: &mut Canvas, x: i32, y: i32, w: i32, h: i32, selected: bool, p: &Pal, radius: i32) {
    if p.light {
        c.round_rect(x, y, w, h, radius, if selected { p.item_sel } else { p.item });
        c.round_frame(x, y, w, h, radius, if selected { p.accent } else { rgb(214, 218, 226) }, if selected { 3 } else { 1 });
    } else {
        c.round_rect(x, y, w, h, radius, if selected { p.item_sel } else { p.item });
        c.round_frame(x, y, w, h, radius, if selected { p.accent } else { p.panel_edge }, if selected { 3 } else { 1 });
    }
}

fn list_hints(c: &mut Canvas, t: &mut Text, p: &Pal, s: &str) {
    draw_hints(c, t, 36.0, (H - 34) as f32, s, p.hint);
}

// ---------------- HOME: Nintendo 3DS ----------------

fn draw_home(c: &mut Canvas, t: &mut Text, ctx: &DrawCtx, _p: &Pal, sel: usize) {
    let mode = ctx.mode.unwrap_or(Mode::ThreeDs);
    let items = crate::home_items_for_draw(ctx);
    if items.is_empty() {
        return;
    }
    let sel = sel.min(items.len() - 1);
    match mode {
        Mode::ThreeDs => draw_home_3ds(c, t, ctx, &items, sel),
        Mode::Wii => draw_home_wii(c, t, ctx, &items, sel),
        Mode::WiiU => draw_home_wiiu(c, t, ctx, &items, sel),
        Mode::Ps1 => draw_home_ps1(c, t, ctx, &items, sel),
    }
}

// ---------------- HOME: Sony PlayStation ----------------

fn draw_home_ps1(c: &mut Canvas, t: &mut Text, ctx: &DrawCtx, items: &[HomeItem], sel: usize) {
    let accent = ctx.accent();
    let per = home_cols(Mode::Ps1) * home_rows(Mode::Ps1);
    let page = sel / per;
    let pages = (items.len() + per - 1) / per;
    let pstart = page * per;
    let pend = (pstart + per).min(items.len());
    let white = rgb(244, 246, 250);
    let sub = rgb(174, 184, 202);

    // Top bar: PlayStation name, current profile, clock.
    t.draw(c, 48.0, 24.0, "PlayStation", 38.0, white);
    let prof = ctx.profile();
    draw_avatar(c, W as i32 - 250, 30, 22, prof, rgb(0, 112, 204));
    t.draw(c, (W as i32 - 215) as f32, 26.0, &ctx.player(), 22.0, white);
    t.draw_right(c, (W - 40) as f32, 22.0, &time_hms(), 30.0, white);
    t.draw_right(c, (W - 40) as f32, 56.0, &long_date(), 15.0, sub);

    // Tiles 4 x 2.
    let cols = home_cols(Mode::Ps1);
    let tw = 248;
    let th = 116;
    let gx = 28;
    let gy = 14;
    let grid_w = cols as i32 * tw + (cols as i32 - 1) * gx;
    let x0 = (W as i32 - grid_w) / 2;
    let y0 = 104;
    for (k, i) in (pstart..pend).enumerate() {
        let col = (k % cols) as i32;
        let row = (k / cols) as i32;
        let x = x0 + col * (tw + gx);
        let y = y0 + row * (th + gy);
        let it = &items[i];
        let selected = i == sel;
        c.round_rect(x, y, tw, th, 12, rgb(40, 46, 64));
        c.round_rect(x + 4, y + 4, 62, th - 8, 9, crate::lerp_shade(it.color, 0.6));
        if let Some(img) = home_banner(ctx, it) {
            blit_fit(c, img, x + 7, y + 7, 56, th - 14);
        } else {
            glyph(c, x + 8, y + (th - 54) / 2, 54, it.app, it.color);
        }
        t.draw(c, (x + 76) as f32, (y + 26) as f32, &it.title, 17.0, white);
        if selected {
            c.round_frame(x - 4, y - 4, tw + 8, th + 8, 14, accent, 4);
        }
    }

    // Selected description at the bottom.
    let cur = &items[sel];
    let iy = 544;
    c.round_rect(60, iy, W as i32 - 120, 92, 14, rgb(28, 32, 46));
    c.round_frame(60, iy, W as i32 - 120, 92, 14, rgb(74, 84, 108), 2);
    t.draw(c, 84.0, (iy + 12) as f32, &cur.title, 26.0, white);
    let short = if cur.desc.len() > 96 { format!("{}...", &cur.desc[..96]) } else { cur.desc.clone() };
    t.draw(c, 84.0, (iy + 50) as f32, &short, 16.0, sub);

    draw_hints(c, t, 64.0, (H - 40) as f32, "Arrows: move   Enter: open   Backspace: mode select", sub);
    t.draw_right(c, (W - 64) as f32, (H - 40) as f32, &format!("PlayStation Menu   Page {} of {}", page + 1, pages.max(1)), 16.0, sub);
}

fn draw_home_3ds(c: &mut Canvas, t: &mut Text, ctx: &DrawCtx, items: &[HomeItem], sel: usize) {
    let accent = ctx.accent();
    let per = home_cols(Mode::ThreeDs) * home_rows(Mode::ThreeDs);
    let page = sel / per;
    let pages = (items.len() + per - 1) / per;
    let pstart = page * per;
    let pend = (pstart + per).min(items.len());
    let bg = rgb(235, 237, 241);
    let txt = rgb(44, 48, 60);
    let sub = rgb(100, 108, 124);

    // ===== top screen (0..396) =====
    c.rect(0, 0, W as i32, 396, bg);
    pattern_squares(c, -16, 46, W as i32, 396, 60, 12, rgb(227, 229, 234), 10);
    // status bar
    c.rect(0, 0, W as i32, 44, rgb(246, 247, 249));
    // Internet pill (blue, left) with signal bars
    c.round_rect(18, 7, 150, 30, 15, rgb(58, 155, 222));
    for i in 0..4 {
        let bh = 6 + i * 4;
        c.round_rect(32 + i * 8, 30 - bh, 5, bh, 2, rgb(255, 255, 255));
    }
    t.draw(c, 68.0, 11.0, "Internet", 18.0, rgb(255, 255, 255));
    // profile in the center-left
    let prof = ctx.profile();
    draw_avatar(c, 208, 22, 15, prof, rgb(230, 0, 18));
    t.draw(c, 230.0, 12.0, &ctx.player(), 18.0, txt);
    // date and time (right)
    let dt = format!("{} ({}) {}", date_md(), weekday(), time_hms());
    t.draw_right(c, (W - 70) as f32, 11.0, &dt, 20.0, txt);
    // battery
    c.round_frame(W as i32 - 58, 11, 36, 20, 5, txt, 2);
    c.rect(W as i32 - 21, 16, 4, 10, txt);
    c.round_rect(W as i32 - 55, 14, 26, 14, 3, rgb(90, 190, 110));

    // top screen grid: show current page items, small icons with names
    let cols = 4usize;
    let cw = 280;
    let ch = 150;
    let x0 = (W as i32 - cols as i32 * cw) / 2;
    let y0 = 66;
    for (k, i) in (pstart..pend).enumerate() {
        let col = (k % cols) as i32;
        let row = (k / cols) as i32;
        let x = x0 + col * cw;
        let y = y0 + row * ch;
        let it = &items[i];
        let selected = i == sel;
        let icon = 78;
        let ix = x + (cw - icon) / 2;
        let iy = y + 12;
        if let Some(img) = home_banner(ctx, it) {
            c.round_rect(ix - 3, iy - 3, icon + 6, icon + 6, 14, rgb(255, 255, 255));
            blit_fit(c, img, ix + 2, iy + 2, icon - 4, icon - 4);
        } else {
            c.round_rect(ix - 3, iy - 3, icon + 6, icon + 6, 14, rgb(255, 255, 255));
            glyph(c, ix + 6, iy + 6, icon - 12, it.app, it.color);
        }
        t.draw_centered(c, (x + cw / 2) as f32, (iy + icon + 10) as f32, &it.title, 16.0, txt);
        if selected {
            brackets(c, x + 40, y + 6, cw - 80, icon + 10, 26, 5, accent);
        }
    }

    // ===== bottom screen (400..720) =====
    c.rect(0, 396, W as i32, 6, rgb(70, 74, 86));
    c.rect(0, 402, W as i32, H as i32 - 402, rgb(223, 225, 230));
    // applet strip (like the small system applets on the real 3DS)
    c.round_rect(24, 412, W as i32 - 48, 40, 10, rgb(240, 241, 244));
    c.round_frame(24, 412, W as i32 - 48, 40, 10, rgb(208, 211, 218), 1);
    let applets: [(&str, u32, HomeApp); 8] = [
        ("Home", rgb(120, 130, 150), HomeApp::Settings),
        ("Mii", rgb(0, 166, 81), HomeApp::MiiMaker),
        ("Notes", rgb(240, 170, 30), HomeApp::ActivityLog),
        ("Chat", rgb(80, 170, 160), HomeApp::Notifications),
        ("Browser", rgb(58, 155, 222), HomeApp::Weather),
        ("eShop", rgb(240, 145, 0), HomeApp::EShop),
        ("Photos", rgb(225, 130, 50), HomeApp::Profiles),
        ("Save", rgb(95, 140, 220), HomeApp::Downloads),
    ];
    for (i, (name, col, app)) in applets.iter().enumerate() {
        let x = 44 + i as i32 * 76;
        glyph(c, x, 419, 26, *app, *col);
        t.draw(c, (x + 31) as f32, 425.0, name, 12.0, sub);
    }

    // bottom software grid, 4 x 2 big tiles
    let cols = home_cols(Mode::ThreeDs);
    let tw = 248;
    let th = 106;
    let gx = 28;
    let gy = 10;
    let grid_w = cols as i32 * tw + (cols as i32 - 1) * gx;
    let x0 = (W as i32 - grid_w) / 2;
    let y0 = 462;
    for (k, i) in (pstart..pend).enumerate() {
        let col = (k % cols) as i32;
        let row = (k / cols) as i32;
        let x = x0 + col * (tw + gx);
        let y = y0 + row * (th + gy);
        let it = &items[i];
        let selected = i == sel;
        c.round_rect(x, y + 2, tw, th, 12, rgb(198, 201, 210));
        c.round_rect(x, y, tw, th, 12, rgb(248, 249, 251));
        c.round_frame(x, y, tw, th, 12, if selected { accent } else { rgb(206, 210, 218) }, if selected { 3 } else { 1 });
        let icon = 70;
        let ix = x + 16;
        let iy = y + (th - icon) / 2;
        if let Some(img) = home_banner(ctx, it) {
            c.round_rect(ix - 3, iy - 3, icon + 6, icon + 6, 10, rgb(255, 255, 255));
            blit_fit(c, img, ix + 2, iy + 2, icon - 4, icon - 4);
        } else {
            glyph(c, ix, iy, icon, it.app, it.color);
        }
        t.draw(c, (ix + icon + 12) as f32, (y + 28) as f32, &it.title, 19.0, txt);
        let short = if it.desc.len() > 28 { format!("{}...", &it.desc[..28]) } else { it.desc.clone() };
        t.draw(c, (ix + icon + 12) as f32, (y + 58) as f32, &short, 13.0, sub);
        if selected {
            brackets(c, x - 6, y - 6, tw + 12, th + 12, 22, 5, accent);
        }
    }

    // corner L / R arrows and page text
    c.round_rect(26, 676, 46, 30, 8, rgb(248, 249, 251));
    c.round_frame(26, 676, 46, 30, 8, rgb(190, 194, 204), 2);
    t.draw_centered(c, 49.0, 682.0, "L", 18.0, txt);
    c.round_rect(W as i32 - 72, 676, 46, 30, 8, rgb(248, 249, 251));
    c.round_frame(W as i32 - 72, 676, 46, 30, 8, rgb(190, 194, 204), 2);
    t.draw_centered(c, (W - 49) as f32, 682.0, "R", 18.0, txt);
    let hint = format!("Page {} of {}   Arrows: move   Enter: open   Backspace: mode select", page + 1, pages.max(1));
    t.draw_centered(c, W as f32 / 2.0, 682.0, &hint, 16.0, sub);
    let cur = &items[sel];
    if cur.app == HomeApp::Weather || cur.app == HomeApp::EShop {
        // show the selected description on the top screen bottom edge
        t.draw_centered(c, W as f32 / 2.0, 370.0, &cur.desc, 15.0, sub);
    }
}

// ---------------- HOME: Nintendo Wii ----------------

fn draw_home_wii(c: &mut Canvas, t: &mut Text, ctx: &DrawCtx, items: &[HomeItem], sel: usize) {
    let accent = rgb(0, 148, 222);
    let per = home_cols(Mode::Wii) * home_rows(Mode::Wii);
    let page = sel / per;
    let pages = (items.len() + per - 1) / per;
    let pstart = page * per;
    let pend = (pstart + per).min(items.len());
    let txt = rgb(42, 50, 66);
    let sub = rgb(102, 112, 128);

    // Wii logo circle top-left
    c.round_rect(30, 22, 58, 58, 29, rgb(255, 255, 255));
    c.round_frame(30, 22, 58, 58, 29, rgb(190, 196, 206), 2);
    t.draw_centered(c, 59.0, 33.0, "Wii", 26.0, rgb(120, 128, 140));
    t.draw(c, 100.0, 28.0, "Wii Menu", 24.0, txt);
    let pm = format!("Page {} of {}", page + 1, pages.max(1));
    t.draw(c, 100.0, 56.0, &pm, 16.0, sub);

    // clock top-right
    t.draw_right(c, (W - 36) as f32, 22.0, &format!("{} {}", time_hms(), weekday()), 30.0, txt);
    t.draw_right(c, (W - 36) as f32, 56.0, &long_date(), 17.0, sub);

    // channel grid 4 x 3
    let cols = home_cols(Mode::Wii);
    let tw = 246;
    let th = 162;
    let gx = 22;
    let gy = 12;
    let grid_w = cols as i32 * tw + (cols as i32 - 1) * gx;
    let x0 = (W as i32 - grid_w) / 2;
    let y0 = 92;
    for (k, i) in (pstart..pend).enumerate() {
        let col = (k % cols) as i32;
        let row = (k / cols) as i32;
        let x = x0 + col * (tw + gx);
        let y = y0 + row * (th + gy);
        let it = &items[i];
        let selected = i == sel;
        // channel tile: white rounded with soft shadow
        c.round_rect(x, y + 3, tw, th, 16, rgb(188, 198, 212));
        c.round_rect(x, y, tw, th, 16, rgb(255, 255, 255));
        c.round_frame(x, y, tw, th, 16, if selected { accent } else { rgb(190, 198, 210) }, if selected { 4 } else { 2 });
        // inner channel icon area
        let iw = tw - 24;
        let ih = 100;
        let ix = x + 12;
        let iy = y + 12;
        if let Some(img) = home_banner(ctx, it) {
            c.round_rect(ix, iy, iw, ih, 10, rgb(236, 240, 246));
            blit_fit(c, img, ix + 2, iy + 2, iw - 4, ih - 4);
        } else {
            c.round_rect(ix, iy, iw, ih, 10, rgb(238, 242, 248));
            c.round_frame(ix, iy, iw, ih, 10, rgb(222, 228, 236), 1);
            glyph(c, ix + (iw - 68) / 2, iy + (ih - 68) / 2, 68, it.app, it.color);
        }
        t.draw_centered(c, (x + tw / 2) as f32, (y + ih + 20) as f32, &it.title, 18.0, txt);
        if selected {
            c.round_frame(x - 5, y - 5, tw + 10, th + 10, 20, accent, 3);
        }
    }

    // side arrows
    let ay = y0 + (3 * th + 2 * gy) / 2 - 24;
    c.round_rect(36, ay, 48, 48, 24, rgb(255, 255, 255));
    c.round_frame(36, ay, 48, 48, 24, accent, 2);
    t.draw_centered(c, 60.0, (ay + 10) as f32, "<", 26.0, accent);
    c.round_rect(W as i32 - 84, ay, 48, 48, 24, rgb(255, 255, 255));
    c.round_frame(W as i32 - 84, ay, 48, 48, 24, accent, 2);
    t.draw_centered(c, (W - 60) as f32, (ay + 10) as f32, ">", 26.0, accent);

    // page dots
    let dy = y0 + 3 * th + 2 * gy + 8;
    let dots = (pages.max(1)) as i32;
    let dw = dots * 22;
    for d in 0..dots {
        let col = if d as usize == page { accent } else { rgb(170, 182, 198) };
        c.round_rect((W as i32 - dw) / 2 + d * 22 + 5, dy, 12, 12, 6, col);
    }

    // bottom bar with Wii button and Message Board envelope
    let by = 632;
    c.round_rect(28, by + 3, W as i32 - 56, 60, 24, rgb(198, 204, 214));
    c.round_rect(28, by, W as i32 - 56, 60, 24, rgb(230, 234, 240));
    c.round_frame(28, by, W as i32 - 56, 60, 24, rgb(172, 180, 192), 2);
    // round Wii button
    c.round_rect(40, by - 12, 78, 78, 39, rgb(255, 255, 255));
    c.round_frame(40, by - 12, 78, 78, 39, accent, 3);
    t.draw_centered(c, 79.0, (by + 1) as f32, "Wii", 26.0, rgb(90, 98, 112));
    // round Message Board envelope button
    c.round_rect(W as i32 - 118, by - 12, 78, 78, 39, rgb(255, 255, 255));
    c.round_frame(W as i32 - 118, by - 12, 78, 78, 39, accent, 3);
    glyph(c, W as i32 - 99, by + 8, 38, HomeApp::Notifications, accent);
    // center text: selected channel + date
    let cur = &items[sel];
    t.draw(c, 138.0, (by + 4) as f32, &cur.title, 21.0, txt);
    let short = if cur.desc.len() > 70 { format!("{}...", &cur.desc[..70]) } else { cur.desc.clone() };
    t.draw(c, 138.0, (by + 31) as f32, &short, 15.0, sub);
    draw_hints(c, t, 44.0, 697.0, "Arrows: move   Enter: open   Backspace: mode select", rgb(120, 132, 148));
}

// ---------------- HOME: Wii U ----------------

fn draw_home_wiiu(c: &mut Canvas, t: &mut Text, ctx: &DrawCtx, items: &[HomeItem], sel: usize) {
    let accent = ctx.accent();
    let per = home_cols(Mode::WiiU) * home_rows(Mode::WiiU);
    let page = sel / per;
    let pages = (items.len() + per - 1) / per;
    let pstart = page * per;
    let pend = (pstart + per).min(items.len());
    let white = rgb(246, 250, 255);
    let sub = rgb(180, 204, 224);

    // top-left current user (like the real Wii U Menu)
    let prof = ctx.profile();
    draw_avatar(c, 62, 48, 26, prof, rgb(230, 0, 18));
    t.draw(c, 100.0, 22.0, &ctx.player(), 25.0, white);
    let idline = match prof {
        Some(p) => format!("cwinsole ID {}", p.account_id),
        None => "No profile".to_string(),
    };
    t.draw(c, 100.0, 54.0, &idline, 15.0, sub);
    // clock top-right
    t.draw_right(c, (W - 38) as f32, 16.0, &time_hms(), 36.0, white);
    t.draw_right(c, (W - 38) as f32, 58.0, &long_date(), 17.0, sub);

    // tiles 5 x 3
    let cols = home_cols(Mode::WiiU);
    let tw = 210;
    let th = 116;
    let gx = 18;
    let gy = 14;
    let grid_w = cols as i32 * tw + (cols as i32 - 1) * gx;
    let x0 = (W as i32 - grid_w) / 2;
    let y0 = 104;
    for (k, i) in (pstart..pend).enumerate() {
        let col = (k % cols) as i32;
        let row = (k / cols) as i32;
        let x = x0 + col * (tw + gx);
        let y = y0 + row * (th + gy);
        let it = &items[i];
        let selected = i == sel;
        // tile body
        c.round_rect(x, y, tw, th, 12, rgb(34, 56, 80));
        if let Some(img) = home_banner(ctx, it) {
            c.round_rect(x + 4, y + 4, tw - 8, th - 40, 9, rgb(20, 34, 50));
            blit_fit(c, img, x + 6, y + 6, tw - 12, th - 44);
        } else {
            // colored header with icon
            let top = it.color;
            let dark = crate::lerp_shade(top, 0.55);
            c.round_rect(x + 4, y + 4, tw - 8, th - 40, 9, dark);
            glyph(c, x + (tw - 58) / 2, y + (th - 40 - 58) / 2 + 2, 58, it.app, top);
        }
        // label strip
        c.round_rect(x + 2, y + th - 34, tw - 4, 32, 9, rgb(16, 28, 42));
        t.draw_centered(c, (x + tw / 2) as f32, (y + th - 28) as f32, &it.title, 16.0, white);
        if selected {
            // light blue glow frame like the real Wii U selection
            c.round_frame(x - 5, y - 5, tw + 10, th + 10, 15, rgb(255, 255, 255), 2);
            c.round_frame(x - 3, y - 3, tw + 6, th + 6, 14, accent, 4);
        }
    }

    // selected title info panel at bottom
    let cur = &items[sel];
    let iy = 544;
    c.round_rect(60, iy, W as i32 - 120, 92, 14, rgb(14, 28, 44));
    c.round_frame(60, iy, W as i32 - 120, 92, 14, rgb(52, 82, 112), 2);
    t.draw(c, 84.0, (iy + 12) as f32, &cur.title, 28.0, white);
    let short = if cur.desc.len() > 96 { format!("{}...", &cur.desc[..96]) } else { cur.desc.clone() };
    t.draw(c, 84.0, (iy + 52) as f32, &short, 17.0, sub);
    // page dots on the right of the panel
    let dots = pages.max(1) as i32;
    let dw = dots * 20;
    let dx = W as i32 - 90 - dw;
    for d in 0..dots {
        let col = if d as usize == page { accent } else { rgb(110, 140, 168) };
        c.round_rect(dx + d * 20, iy + 40, 11, 11, 6, col);
    }

    // bottom line
    draw_hints(c, t, 64.0, (H - 40) as f32, "Arrows: move   Enter: open   Backspace: mode select", sub);
    t.draw_right(c, (W - 64) as f32, (H - 40) as f32, &format!("Wii U Menu   Page {} of {}", page + 1, pages.max(1)), 17.0, sub);
}

// ---------------- setup wizards ----------------

fn step_progress(steps: &[SetupStep], step: usize) -> (usize, usize) {
    // Do not count the Welcome and Complete screens in the numbered steps
    let total = steps.len().saturating_sub(2).max(1);
    let cur = step.saturating_sub(1).min(total - 1) + 1;
    (cur, total)
}

fn opt_selector(c: &mut Canvas, t: &mut Text, cx: i32, y: i32, w: i32, value: &str, text: u32, accent: u32) {
    c.round_rect(cx - w / 2, y, w, 70, 35, rgb(255, 255, 255));
    c.round_frame(cx - w / 2, y, w, 70, 35, accent, 3);
    t.draw_centered(c, (cx - w / 2 + 42) as f32, (y + 14) as f32, "<", 34.0, accent);
    t.draw_centered(c, (cx + w / 2 - 42) as f32, (y + 14) as f32, ">", 34.0, accent);
    t.draw_centered(c, cx as f32, (y + 16) as f32, value, 30.0, text);
}

fn text_field(c: &mut Canvas, t: &mut Text, cx: i32, y: i32, w: i32, value: &str, hint: &str, accent: u32, text: u32, sub: u32) {
    c.round_rect(cx - w / 2, y, w, 72, 16, rgb(255, 255, 255));
    c.round_frame(cx - w / 2, y, w, 72, 16, accent, 3);
    let shown = if value.is_empty() { hint.to_string() } else { value.to_string() };
    let col = if value.is_empty() { sub } else { text };
    t.draw(c, (cx - w / 2 + 26) as f32, (y + 22) as f32, &shown, 28.0, col);
    let vw = if value.is_empty() { 0.0 } else { t.measure(value, 28.0) };
    c.rect(cx - w / 2 + 28 + vw as i32, y + 18, 3, 36, accent);
}

#[allow(clippy::too_many_arguments)]
fn draw_auth_form(
    c: &mut Canvas,
    t: &mut Text,
    x: i32,
    w: i32,
    y: i32,
    email: &str,
    pass: &str,
    user: &str,
    afield: usize,
    _amode: u8,
    busy: bool,
    err: &str,
    accent: u32,
    text: u32,
    sub: u32,
) -> i32 {
    // Same form as the cwinsole Network screen. Up and Down move between the 3 fields
    // and the 2 buttons at the bottom.
    let pass_mask = "*".repeat(pass.len().min(40));
    let labels = ["Email", "Password", "User name"];
    let values = [email.to_string(), pass_mask, user.to_string()];
    let top = y + 10;
    for i in 0..3 {
        let fy = top + i as i32 * 62;
        t.draw(c, x as f32, fy as f32, labels[i], 15.0, sub);
        let focused = afield == i;
        c.round_rect(x, fy + 18, w, 40, 10, rgb(255, 255, 255));
        c.round_frame(x, fy + 18, w, 40, 10, if focused { accent } else { rgb(196, 202, 212) }, if focused { 3 } else { 1 });
        let shown = if values[i].is_empty() {
            match i {
                0 => "Type your email".to_string(),
                1 => "Type your password".to_string(),
                _ => "Type your user name".to_string(),
            }
        } else {
            values[i].clone()
        };
        let col = if values[i].is_empty() { sub } else { text };
        t.draw(c, (x + 16) as f32, (fy + 25) as f32, &shown, 19.0, col);
        if focused {
            let vw = if values[i].is_empty() { 0.0 } else { t.measure(&values[i], 19.0) };
            c.rect(x + 18 + vw as i32, fy + 23, 2, 28, accent);
        }
    }
    let by = top + 3 * 62 + 6;
    let bw = (w - 12) / 2;
    let sign_focus = afield == 3;
    let create_focus = afield == 4;
    c.round_rect(x, by, bw, 44, 22, if sign_focus { accent } else { rgb(188, 198, 210) });
    t.draw_centered(c, (x + bw / 2) as f32, (by + 9) as f32, "Sign in", 22.0, rgb(255, 255, 255));
    c.round_rect(x + bw + 12, by, bw, 44, 22, if create_focus { accent } else { rgb(188, 198, 210) });
    t.draw_centered(c, (x + bw + 12 + bw / 2) as f32, (by + 9) as f32, "Create account", 22.0, rgb(255, 255, 255));
    if busy {
        t.draw(c, x as f32, (by + 52) as f32, "Talking to the cloud server...", 17.0, sub);
    } else if !err.is_empty() {
        let short: String = if err.chars().count() > 60 { err.chars().take(57).collect::<String>() + "..." } else { err.to_string() };
        t.draw(c, x as f32, (by + 52) as f32, &short, 17.0, rgb(200, 50, 50));
    }
    by + 74
}

#[allow(clippy::too_many_arguments)]
fn draw_setup(
    c: &mut Canvas,
    t: &mut Text,
    ctx: &DrawCtx,
    p: &Pal,
    step: usize,
    lang: usize,
    region: usize,
    aspect: usize,
    name: &str,
    account_id: &str,
    acct: u8,
    email: &str,
    pass: &str,
    user: &str,
    amode: u8,
    afield: usize,
    abusy: bool,
    pin: &str,
    pin2: &str,
    net: u8,
    err: &str,
) {
    let pin_mask = "*".repeat(pin.len().min(4));
    let pin2_mask = "*".repeat(pin2.len().min(4));
    let pass_mask = "*".repeat(pass.len().min(40));
    let mode = ctx.mode.unwrap_or(Mode::ThreeDs);
    let steps = setup_steps(mode);
    let total = steps.len();
    let step = step.min(total - 1);
    let cur = steps[step];
    let (prog, prog_total) = step_progress(&steps, step);
    // Save settings that the wizard is about to use after finishing
    let s = ctx.data.map(|d| d.settings.clone()).unwrap_or_default();
    let _ = &s;
    let accent = p.accent;

    match mode {
        // ============ Nintendo 3DS style: blue/white top screen + light bottom screen ============
        Mode::ThreeDs => {
            let blue_top = rgb(0, 150, 205);
            let blue_dark = rgb(0, 112, 164);
            // top screen
            c.rect(0, 0, W as i32, 400, rgb(250, 251, 253));
            c.gradient_v(blue_top, blue_dark);
            c.rect(0, 0, W as i32, 400, rgb(0, 150, 205));
            let _ = blue_top;
            // redo the top: gradient header only (Canvas gradient fills all), then white body
            c.gradient_v(blue_top, blue_dark);
            c.rect(0, 86, W as i32, 314, rgb(250, 251, 253));
            c.rect(0, 84, W as i32, 3, rgb(0, 112, 164));
            t.draw(c, 40.0, 20.0, "Nintendo 3DS Setup", 36.0, rgb(255, 255, 255));
            if cur != SetupStep::Welcome && cur != SetupStep::Complete {
                t.draw_right(c, (W - 40) as f32, 28.0, &format!("Step {} of {}", prog, prog_total), 22.0, rgb(220, 242, 252));
            }
            // top screen content: big title + message
            let (title, body): (&str, String) = match cur {
                SetupStep::Welcome => ("Welcome", "Let's set up your Nintendo 3DS.\nLanguage, region, date and time, Internet, and your profile.\nPress Enter to begin.".to_string()),
                SetupStep::Language => ("Language", "Choose the language for menus and messages.\nUse Left and Right to change it.".to_string()),
                SetupStep::Region => ("Country or region", "Choose where you live.\nUse Left and Right to change it.".to_string()),
                SetupStep::DateTime => ("Date and time", format!("Today is {}.\nThe time is {}.\ncwinsole uses your Windows date and time.", long_date(), time_hms())),
                SetupStep::Internet => ("Internet", "Let's test your Internet connection.\ncwinsole uses the Internet for eShop, Weather and downloads.".to_string()),
                SetupStep::ProfileName => ("Profile", "Make your profile.\nThis is your local user on this console.\nType your name with the keyboard.".to_string()),
                SetupStep::AccountId => ("cwinsole ID", "Make your cwinsole ID.\nThis is your local account name.\nIt is not a Nintendo Network ID.\nUse letters and numbers.".to_string()),
                SetupStep::AccountType => ("cwinsole Account", if acct == 0 { "Local profile only.\nIt stays on this PC.\nLeft and Right change it, Enter continues.".to_string() } else { "Sign in with email.\nUse cwinsole Network for friends, chat and achievements on your profile.\nLeft and Right change it, Enter continues.".to_string() }),
                SetupStep::AccountForm => ("cwinsole Account", String::new()),
                SetupStep::Pin => ("PIN", "Keep your profile safe with a 4 digit PIN.\nType 4 digits, then press Enter.\nPress Enter with an empty field to skip.".to_string()),
                SetupStep::PinConfirm => ("Confirm PIN", "Type the same 4 digit PIN again.\nPress Enter to continue.".to_string()),
                SetupStep::Complete => ("Setup complete", "All done!\nYour Nintendo 3DS is ready to use.".to_string()),
                _ => ("", String::new()),
            };
            if cur != SetupStep::AccountForm {
                t.draw(c, 56.0, 116.0, title, 40.0, rgb(30, 52, 74));
                t.draw_wrapped(c, 56.0, 180.0, &body, 24.0, rgb(64, 84, 106), 1160.0, 36.0, 4);
            }
            match cur {
                SetupStep::Language => opt_selector(c, t, W as i32 / 2, 310, 760, LANGS[lang % LANGS.len()], rgb(30, 52, 74), rgb(0, 150, 205)),
                SetupStep::Region => opt_selector(c, t, W as i32 / 2, 310, 760, REGIONS[region % REGIONS.len()], rgb(30, 52, 74), rgb(0, 150, 205)),
                SetupStep::ProfileName => text_field(c, t, W as i32 / 2, 310, 760, name, "Type your name", rgb(0, 150, 205), rgb(30, 52, 74), rgb(140, 154, 170)),
                SetupStep::AccountId => text_field(c, t, W as i32 / 2, 310, 760, account_id, "Type your cwinsole ID (letters and numbers)", rgb(0, 150, 205), rgb(30, 52, 74), rgb(140, 154, 170)),
                SetupStep::AccountType => opt_selector(c, t, W as i32 / 2, 310, 760, if acct == 0 { "Local profile only" } else { "Sign in with email" }, rgb(30, 52, 74), rgb(0, 150, 205)),
                SetupStep::AccountForm if acct == 1 => { draw_auth_form(c, t, 220, W as i32 - 440, 104, email, pass, user, afield, amode, abusy, err, rgb(0, 150, 205), rgb(30, 52, 74), rgb(110, 124, 140)); }
                SetupStep::Pin => text_field(c, t, W as i32 / 2, 310, 760, &pin_mask, "Type 4 digits, or leave empty to skip", rgb(0, 150, 205), rgb(30, 52, 74), rgb(140, 154, 170)),
                SetupStep::PinConfirm => text_field(c, t, W as i32 / 2, 310, 760, &pin2_mask, "Type the same 4 digits again", rgb(0, 150, 205), rgb(30, 52, 74), rgb(140, 154, 170)),
                _ => {}
            }

            // bottom screen: light grey with a white card and the Next button
            c.rect(0, 400, W as i32, 6, rgb(60, 64, 76));
            c.rect(0, 406, W as i32, H as i32 - 406, rgb(226, 228, 233));
            pattern_squares(c, -16, 420, W as i32, H as i32, 58, 12, rgb(218, 220, 226), 10);
            panel(c, 120, 432, W as i32 - 240, 232, p);
            let line1 = match cur {
                SetupStep::Welcome => "Enter: start setup".to_string(),
                SetupStep::Language => format!("Language: {}", LANGS[lang % LANGS.len()]),
                SetupStep::Region => format!("Country or region: {}", REGIONS[region % REGIONS.len()]),
                SetupStep::DateTime => format!("{}  {}", long_date(), time_hms()),
                SetupStep::Internet => match net {
                    1 => "Testing your Internet connection...".to_string(),
                    2 => "Connection test: successful".to_string(),
                    3 => "Connection test: failed. Enter: continue without Internet   R: try again".to_string(),
                    _ => "Enter: test the connection".to_string(),
                },
                SetupStep::ProfileName => format!("Name: {}", if name.is_empty() { "(empty)" } else { name }),
                SetupStep::AccountId => format!("cwinsole ID: {}", if account_id.is_empty() { "(empty)" } else { account_id }),
                SetupStep::AccountType => if acct == 0 { "Account: Local profile only".to_string() } else { "Account: Sign in with email".to_string() },
                SetupStep::AccountForm => if acct == 0 { "Account: Local profile only".to_string() } else if afield == 3 { "Account: Sign in".to_string() } else if afield == 4 { "Account: Create account".to_string() } else { "Account: Sign in or create account".to_string() },
                SetupStep::Pin => if pin.is_empty() { "PIN: (empty, press Enter to skip)".to_string() } else { format!("PIN: {} digits", pin.len()) },
                SetupStep::PinConfirm => if pin.is_empty() { "No PIN. Press Enter to continue.".to_string() } else { format!("Confirm PIN: {} digits", pin2.len()) },
                SetupStep::Complete => format!(
                    "Language: {}\nRegion: {}\nProfile: {}\ncwinsole ID: {}\nPIN: {}\nInternet: {}",
                    LANGS[lang % LANGS.len()],
                    REGIONS[region % REGIONS.len()],
                    name,
                    account_id,
                    if pin.is_empty() { "Not set" } else { "Set" },
                    if net == 2 { "Connected" } else { "Not tested" }
                ),
                _ => String::new(),
            };
            t.draw_centered(c, W as f32 / 2.0, 470.0, &line1, 26.0, rgb(40, 44, 56));
            if !err.is_empty() {
                t.draw_centered(c, W as f32 / 2.0, 512.0, err, 20.0, rgb(200, 40, 40));
            }
            // Next button + hint
            if cur == SetupStep::Complete {
                c.round_rect(W as i32 / 2 - 170, 560, 340, 62, 31, rgb(0, 150, 205));
                t.draw_centered(c, W as f32 / 2.0, 575.0, "Start using this 3DS", 24.0, rgb(255, 255, 255));
            } else {
                c.round_rect(W as i32 / 2 - 100, 560, 200, 58, 29, rgb(0, 150, 205));
                t.draw_centered(c, W as f32 / 2.0, 574.0, "Next", 26.0, rgb(255, 255, 255));
            }
            t.draw_centered(c, W as f32 / 2.0, 694.0, "Left / Right: change   Enter: next   Backspace: back   Escape: mode select", 17.0, rgb(96, 104, 118));
            let _ = (accent, p);
        }
        // ============ Nintendo Wii style: pale screens, Wii logo, light blue accent ============
        Mode::Wii => {
            // Wii logo top-left
            c.round_rect(36, 22, 58, 58, 29, rgb(255, 255, 255));
            c.round_frame(36, 22, 58, 58, 29, rgb(184, 192, 204), 2);
            t.draw_centered(c, 65.0, 33.0, "Wii", 26.0, rgb(110, 118, 132));
            t.draw(c, 108.0, 24.0, "Wii System Setup", 32.0, rgb(42, 50, 66));
            if cur != SetupStep::Welcome && cur != SetupStep::Complete {
                t.draw_right(c, (W - 40) as f32, 32.0, &format!("Step {} of {}", prog, prog_total), 20.0, rgb(96, 108, 126));
            }
            // big white panel
            c.round_rect(180, 104, W as i32 - 360, 486, 22, rgb(196, 202, 214));
            c.round_rect(180, 100, W as i32 - 360, 486, 22, rgb(255, 255, 255));
            c.round_frame(180, 100, W as i32 - 360, 486, 22, rgb(184, 194, 208), 2);
            let cx = W as i32 / 2;
            let (title, body): (&str, String) = match cur {
                SetupStep::Welcome => ("Welcome to your Wii", "This guide helps you set up your Wii.\nLanguage, TV settings, Internet and your profile.\nPress Enter to start.".to_string()),
                SetupStep::Safety => ("Health and Safety Information", "Take a break of about 15 minutes every hour.\nStop playing if you feel tired or unwell.\nSit away from the screen and keep the room bright.\nKeep the volume at a safe level.".to_string()),
                SetupStep::Wrist => ("Wrist Strap", "Put the wrist strap on your wrist before you play.\nHold the controller firmly and keep the strap tight.\nDo not swing the controller near other people or objects.".to_string()),
                SetupStep::Language => ("Language", "Choose the language for menus and messages.\nUse Left and Right to change it.".to_string()),
                SetupStep::Aspect => ("TV Aspect Ratio", "Choose the shape of your TV screen.\n16:9 is widescreen. 4:3 is standard.".to_string()),
                SetupStep::DateTime => ("Date and Time", format!("Today is {}.\nThe time is {}.\ncwinsole uses your Windows date and time.", long_date(), time_hms())),
                SetupStep::Internet => ("Internet Connection", "Let's test your Internet connection.\ncwinsole uses it for Wii Shop, Forecast Channel and downloads.".to_string()),
                SetupStep::ProfileName => ("Your Profile", "Make your profile for this Wii.\nType your name with the keyboard.".to_string()),
                SetupStep::AccountId => ("cwinsole ID", "Make your local account name.\nUse letters and numbers.\nIt is not a Nintendo Network ID.".to_string()),
                SetupStep::AccountType => ("cwinsole Account", if acct == 0 { "Local profile only. It stays on this PC.\nLeft and Right change it, Enter continues.".to_string() } else { "Sign in with email for cwinsole Network.\nLeft and Right change it, Enter continues.".to_string() }),
                SetupStep::AccountForm => ("cwinsole Account", String::new()),
                SetupStep::Pin => ("PIN", "Keep your profile safe with a 4 digit PIN.\nType 4 digits, then press Enter.\nPress Enter with an empty field to skip.".to_string()),
                SetupStep::PinConfirm => ("Confirm PIN", "Type the same 4 digit PIN again.\nPress Enter to continue.".to_string()),
                SetupStep::Complete => ("Setup Complete", "Your Wii is ready to use!\nPress Enter to open the Wii Menu.".to_string()),
                _ => ("", String::new()),
            };
            if cur != SetupStep::AccountForm {
                t.draw_centered(c, cx as f32, 136.0, title, 36.0, rgb(42, 50, 66));
                t.draw_wrapped(c, 260.0, 196.0, &body, 23.0, rgb(74, 86, 104), 760.0, 34.0, 5);
            }
            match cur {
                SetupStep::Language => opt_selector(c, t, cx, 380, 720, LANGS[lang % LANGS.len()], rgb(42, 50, 66), rgb(0, 148, 222)),
                SetupStep::Aspect => opt_selector(c, t, cx, 380, 720, ASPECTS[aspect % ASPECTS.len()], rgb(42, 50, 66), rgb(0, 148, 222)),
                SetupStep::ProfileName => text_field(c, t, cx, 380, 720, name, "Type your name", rgb(0, 148, 222), rgb(42, 50, 66), rgb(140, 152, 168)),
                SetupStep::AccountId => text_field(c, t, cx, 380, 720, account_id, "Type your cwinsole ID", rgb(0, 148, 222), rgb(42, 50, 66), rgb(140, 152, 168)),
                SetupStep::AccountType => opt_selector(c, t, cx, 380, 720, if acct == 0 { "Local profile only" } else { "Sign in with email" }, rgb(42, 50, 66), rgb(0, 148, 222)),
                SetupStep::AccountForm if acct == 1 => { draw_auth_form(c, t, 260, 760, 130, email, pass, user, afield, amode, abusy, err, rgb(0, 148, 222), rgb(42, 50, 66), rgb(120, 132, 148)); }
                SetupStep::Pin => text_field(c, t, cx, 380, 720, &pin_mask, "Type 4 digits, or leave empty to skip", rgb(0, 148, 222), rgb(42, 50, 66), rgb(140, 152, 168)),
                SetupStep::PinConfirm => text_field(c, t, cx, 380, 720, &pin2_mask, "Type the same 4 digits again", rgb(0, 148, 222), rgb(42, 50, 66), rgb(140, 152, 168)),
                SetupStep::Internet => {
                    let (status, col) = match net {
                        1 => ("Testing connection...".to_string(), rgb(0, 148, 222)),
                        2 => ("Connection test: successful".to_string(), rgb(0, 150, 80)),
                        3 => ("Connection test: failed. Enter: try again   Escape: skip".to_string(), rgb(200, 50, 50)),
                        _ => ("Enter: test connection".to_string(), rgb(96, 108, 126)),
                    };
                    t.draw_centered(c, cx as f32, 430.0, &status, 26.0, col);
                }
                SetupStep::DateTime => {
                    t.draw_centered(c, cx as f32, 430.0, &format!("{}  {}", long_date(), time_hms()), 28.0, rgb(0, 148, 222));
                }
                _ => {}
            }
            if cur == SetupStep::Wrist {
                // wrist strap picture hint
                c.round_rect(cx - 70, 350, 140, 140, 24, rgb(236, 240, 246));
                c.round_frame(cx - 70, 350, 140, 140, 24, rgb(200, 208, 220), 2);
                glyph(c, cx - 32, 388, 64, HomeApp::Profiles, rgb(0, 148, 222));
            }
            if !err.is_empty() {
                t.draw_centered(c, cx as f32, 470.0, err, 20.0, rgb(200, 40, 40));
            }
            // Next button
            let label = if cur == SetupStep::Complete { "Open the Wii Menu" } else { "Next" };
            c.round_rect(cx - 140, 516, 280, 54, 27, rgb(0, 148, 222));
            t.draw_centered(c, cx as f32, 528.0, label, 24.0, rgb(255, 255, 255));
            // bottom bar
            c.round_rect(28, 640, W as i32 - 56, 56, 20, rgb(228, 232, 238));
            c.round_frame(28, 640, W as i32 - 56, 56, 20, rgb(176, 186, 200), 2);
            t.draw_centered(c, cx as f32, 657.0, "Left / Right: change   Enter: next   Backspace: back   Escape: mode select", 18.0, rgb(84, 96, 114));
        }
        // ============ Wii U style: white card on the dark blue Wii U background ============
        // The PlayStation setup uses the same card layout with PlayStation text.
        Mode::WiiU | Mode::Ps1 => {
            let ps1 = mode == Mode::Ps1;
            // header
            t.draw(c, 48.0, 30.0, if ps1 { "PlayStation Setup" } else { "Wii U Setup" }, 36.0, rgb(246, 250, 255));
            if cur != SetupStep::Welcome && cur != SetupStep::Complete {
                t.draw_right(c, (W - 48) as f32, 40.0, &format!("Step {} of {}", prog, prog_total), 22.0, rgb(180, 206, 228));
            }
            // white rounded card
            c.round_rect(250, 108, W as i32 - 500, 500, 26, rgb(6, 16, 28));
            c.round_rect(250, 100, W as i32 - 500, 500, 26, rgb(250, 251, 253));
            c.round_rect(250, 100, W as i32 - 500, 10, 5, accent);
            let cx = W as i32 / 2;
            let (title, body): (&str, String) = match cur {
                SetupStep::Welcome => if ps1 { ("Welcome to PlayStation", "Let's set up your PlayStation.\nLanguage, country, date and time, Internet and your profile.\nPress Enter to begin.".to_string()) } else { ("Welcome to Wii U", "Let's set up your Wii U.\nLanguage, country, date and time, TV, Internet and your user.\nPress Enter to begin.".to_string()) },
                SetupStep::Language => ("Language", "Choose the language for menus and messages.\nUse Left and Right to change it.".to_string()),
                SetupStep::Region => ("Country", "Choose your country.\nUse Left and Right to change it.".to_string()),
                SetupStep::DateTime => ("Date and Time", format!("Today is {}.\nThe time is {}.\ncwinsole uses your Windows date and time.", long_date(), time_hms())),
                SetupStep::Aspect => ("TV Aspect Ratio", "Choose the shape of your TV screen.\n16:9 is widescreen. 4:3 is standard.".to_string()),
                SetupStep::Internet => ("Internet Connection", if ps1 { "Let's test your Internet connection.\ncwinsole uses it for PlayStation Store, Weather and downloads.".to_string() } else { "Let's test your Internet connection.\ncwinsole uses it for eShop, Weather and downloads.".to_string() }),
                SetupStep::ProfileName => if ps1 { ("Profile", "Make your profile on this PlayStation.\nType your name with the keyboard.".to_string()) } else { ("Create a User", "Make your user on this Wii U.\nType your name with the keyboard.".to_string()) },
                SetupStep::AccountId => ("cwinsole ID", "Make your local account name.\nUse letters and numbers.\nIt is not a Nintendo Network ID.".to_string()),
                SetupStep::AccountType => ("cwinsole Account", if acct == 0 { "Local profile only. It stays on this PC.\nLeft and Right change it, Enter continues.".to_string() } else { "Sign in with email for cwinsole Network.\nLeft and Right change it, Enter continues.".to_string() }),
                SetupStep::AccountForm => ("cwinsole Account", String::new()),
                SetupStep::Pin => ("PIN", "Keep your profile safe with a 4 digit PIN.\nType 4 digits, then press Enter.\nPress Enter with an empty field to skip.".to_string()),
                SetupStep::PinConfirm => ("Confirm PIN", "Type the same 4 digit PIN again.\nPress Enter to continue.".to_string()),
                SetupStep::Complete => if ps1 { ("Setup Complete", "Your PlayStation is ready to use!\nPress Enter to open the PlayStation Menu.".to_string()) } else { ("Setup Complete", "Your Wii U is ready to use!\nPress Enter to open the Wii U Menu.".to_string()) },
                _ => ("", String::new()),
            };
            if cur != SetupStep::AccountForm {
                t.draw_centered(c, cx as f32, 136.0, title, 36.0, rgb(38, 50, 66));
                t.draw_wrapped(c, 310.0, 196.0, &body, 23.0, rgb(76, 94, 112), 660.0, 34.0, 4);
            }
            match cur {
                SetupStep::Language => opt_selector(c, t, cx, 372, 660, LANGS[lang % LANGS.len()], rgb(38, 50, 66), accent),
                SetupStep::Region => opt_selector(c, t, cx, 372, 660, REGIONS[region % REGIONS.len()], rgb(38, 50, 66), accent),
                SetupStep::Aspect => opt_selector(c, t, cx, 372, 660, ASPECTS[aspect % ASPECTS.len()], rgb(38, 50, 66), accent),
                SetupStep::ProfileName => text_field(c, t, cx, 372, 660, name, "Type your name", accent, rgb(38, 50, 66), rgb(140, 152, 168)),
                SetupStep::AccountId => text_field(c, t, cx, 372, 660, account_id, "Type your cwinsole ID", accent, rgb(38, 50, 66), rgb(140, 152, 168)),
                SetupStep::AccountType => opt_selector(c, t, cx, 372, 660, if acct == 0 { "Local profile only" } else { "Sign in with email" }, rgb(38, 50, 66), accent),
                SetupStep::AccountForm if acct == 1 => { draw_auth_form(c, t, 340, 620, 118, email, pass, user, afield, amode, abusy, err, accent, rgb(38, 50, 66), rgb(120, 132, 148)); }
                SetupStep::Pin => text_field(c, t, cx, 372, 660, &pin_mask, "Type 4 digits, or leave empty to skip", accent, rgb(38, 50, 66), rgb(140, 152, 168)),
                SetupStep::PinConfirm => text_field(c, t, cx, 372, 660, &pin2_mask, "Type the same 4 digits again", accent, rgb(38, 50, 66), rgb(140, 152, 168)),
                SetupStep::Internet => {
                    let (status, col) = match net {
                        1 => ("Testing connection...".to_string(), accent),
                        2 => ("Connection test: successful".to_string(), rgb(0, 150, 80)),
                        3 => ("Connection test: failed. Enter: try again   Escape: skip".to_string(), rgb(200, 50, 50)),
                        _ => ("Enter: test connection".to_string(), rgb(96, 108, 126)),
                    };
                    t.draw_centered(c, cx as f32, 424.0, &status, 26.0, col);
                }
                _ => {}
            }
            if cur == SetupStep::Complete {
                let summary = format!(
                    "Language: {}\nCountry: {}\nTV: {}\nUser: {}\ncwinsole ID: {}\nInternet: {}",
                    LANGS[lang % LANGS.len()],
                    REGIONS[region % REGIONS.len()],
                    if aspect % 2 == 0 { "16:9" } else { "4:3" },
                    name,
                    account_id,
                    if net == 2 { "Connected" } else { "Not tested" }
                );
                for (i, l) in summary.lines().enumerate() {
                    t.draw_centered(c, cx as f32, 322.0 + i as f32 * 27.0, l, 19.0, rgb(72, 90, 108));
                }
            }
            if !err.is_empty() {
                t.draw_centered(c, cx as f32, 480.0, err, 20.0, rgb(200, 40, 40));
            }
            let label = if cur == SetupStep::Complete { if ps1 { "Open the PlayStation Menu" } else { "Open the Wii U Menu" } } else { "Next" };
            c.round_rect(cx - 150, 520, 300, 54, 27, accent);
            t.draw_centered(c, cx as f32, 532.0, label, 24.0, rgb(255, 255, 255));
            t.draw_centered(c, cx as f32, 662.0, "Left / Right: change   Enter: next   Backspace: back   Escape: mode select", 18.0, rgb(176, 202, 226));
        }
    }
}

// ---------------- profiles (local account system) ----------------

fn profile_list_labels(c: &Canvas, _p: &Pal) -> Vec<&'static str> {
    let _ = c;
    vec!["Edit current profile", "Create new profile", "Delete a profile", "Friends", "Back"]
}

fn draw_profiles(c: &mut Canvas, t: &mut Text, ctx: &DrawCtx, p: &Pal, sel: usize) {
    let Some(d) = ctx.data else { return };
    let mode = ctx.mode.unwrap_or(Mode::ThreeDs);
    let title = match mode {
        Mode::ThreeDs => "User Profiles",
        Mode::Wii => "Users",
        Mode::WiiU => "User Profiles",
        Mode::Ps1 => "Profiles",
    };
    draw_header(c, t, ctx, p, title);
    panel(c, 160, 92, W as i32 - 320, 576, p);
    t.draw(c, 196.0, 108.0, "Who is using this console?", 24.0, p.text);
    t.draw(c, 196.0, 142.0, "Each profile is a local cwinsole account. It works on this PC only. It does not use Nintendo services.", 16.0, p.sub);
    let labels = profile_list_labels(c, p);
    let len = d.profiles.len() + labels.len();
    let sel = sel.min(len - 1);
    let visible = 8;
    let top = if sel >= visible { sel + 1 - visible } else { 0 };
    for i in top..len.min(top + visible) {
        let row_i = i - top;
        let y = 176 + row_i as i32 * 50;
        let selected = i == sel;
        row(c, 196, y, W as i32 - 392, 42, selected, p, 10);
        if i < d.profiles.len() {
            let pr = &d.profiles[i];
            draw_avatar(c, 226, y + 21, 16, Some(pr), PROFILE_COLORS[0]);
            t.draw(c, 256.0, (y + 8) as f32, &pr.name, 22.0, p.text);
            t.draw(c, 530.0, (y + 11) as f32, &format!("cwinsole ID: {}", pr.account_id), 18.0, p.sub);
            if !pr.achievements.is_empty() {
                t.draw_right(c, (W - 330) as f32, (y + 11) as f32, &format!("{} achievements", pr.achievements.len()), 16.0, p.sub);
            }
            if pr.id == d.current_profile {
                t.draw_right(c, (W - 220) as f32, (y + 11) as f32, "Current", 18.0, p.accent);
            }
        } else {
            let l = labels[i - d.profiles.len()];
            t.draw(c, 226.0, (y + 8) as f32, l, 22.0, p.text);
        }
    }
    if d.profiles.is_empty() {
        t.draw(c, 226.0, 520.0, "No profiles yet. Choose Create new profile.", 20.0, p.sub);
    }
    list_hints(c, t, p, "Up and Down: choose   Enter: select   Backspace: home");
}

fn draw_profile_edit(c: &mut Canvas, t: &mut Text, ctx: &DrawCtx, p: &Pal, e: &EditProfile, field: usize, is_new: bool, err: &str) {
    let mode = ctx.mode.unwrap_or(Mode::ThreeDs);
    let title = match (mode, is_new) {
        (Mode::Wii, true) => "Create a User".to_string(),
        (Mode::Wii, false) => "Edit User".to_string(),
        (_, true) => "Create a Profile".to_string(),
        (_, false) => "Edit Profile".to_string(),
    };
    draw_header(c, t, ctx, p, &title);
    panel(c, 70, 92, 640, 576, p);
    panel(c, 740, 92, 470, 576, p);
    let labels = ["Name", "cwinsole ID", "Avatar color", "Skin tone", "Hair style", "Hair color", "Eye color", "Shirt color", "Save", "Cancel"];
    for (i, l) in labels.iter().enumerate() {
        let y = 108 + i as i32 * 46;
        let selected = i == field;
        row(c, 92, y, 596, 38, selected, p, 9);
        let value = match i {
            0 => if e.name.is_empty() { "(type your name)".to_string() } else { e.name.clone() },
            1 => if e.account_id.is_empty() { "(type a cwinsole ID)".to_string() } else { e.account_id.clone() },
            2 => format!("{} of {}", e.color + 1, PROFILE_COLORS.len()),
            3 => format!("{} of 6", e.skin + 1),
            4 => format!("{} of 5", e.hair + 1),
            5 => format!("{} of 8", e.hair_color + 1),
            6 => format!("{} of 6", e.eye + 1),
            7 => format!("{} of 10", e.shirt + 1),
            _ => String::new(),
        };
        t.draw(c, 108.0, (y + 7) as f32, l, 19.0, p.text);
        t.draw_right(c, 672.0, (y + 7) as f32, &value, 19.0, p.sub);
    }
    if !err.is_empty() {
        t.draw_wrapped(c, 96.0, 584.0, err, 18.0, rgb(220, 70, 70), 580.0, 24.0, 2);
    } else if field == 1 {
        t.draw_wrapped(c, 96.0, 584.0, "Letters and numbers only. This is your local account name, like a Nintendo Network ID.", 16.0, p.sub, 580.0, 22.0, 2);
    }
    // preview: avatar circle plus full Mii
    let cx = 975;
    t.draw_centered(c, cx as f32, 112.0, "Preview", 18.0, p.sub);
    draw_avatar(c, cx, 178, 46, None, PROFILE_COLORS[e.color as usize % PROFILE_COLORS.len()]);
    let s = 250;
    draw_mii_art(
        c,
        cx - s / 2,
        248,
        s,
        MII_SKIN[e.skin as usize % MII_SKIN.len()],
        e.hair,
        MII_HAIR[e.hair_color as usize % MII_HAIR.len()],
        MII_EYE[e.eye as usize % MII_EYE.len()],
        MII_SHIRT[e.shirt as usize % MII_SHIRT.len()],
    );
    let shown = if e.name.is_empty() { "New Profile" } else { &e.name };
    t.draw_centered(c, cx as f32, 596.0, shown, 28.0, p.text);
    let idl = if e.account_id.is_empty() { "cwinsole ID".to_string() } else { format!("cwinsole ID {}", e.account_id) };
    t.draw_centered(c, cx as f32, 634.0, &idl, 18.0, p.sub);
    list_hints(c, t, p, "Up and Down: field   Left and Right: change   Type: name and ID   Enter: next or save   Backspace: back");
}

fn draw_profile_delete(c: &mut Canvas, t: &mut Text, ctx: &DrawCtx, p: &Pal, sel: usize) {
    let Some(d) = ctx.data else { return };
    draw_header(c, t, ctx, p, "Delete a Profile");
    panel(c, 220, 110, W as i32 - 440, 540, p);
    t.draw(c, 260.0, 128.0, "Choose the profile to delete. This cannot be undone.", 22.0, p.text);
    let len = d.profiles.len() + 1;
    let sel = sel.min(len - 1);
    for i in 0..len {
        let y = 176 + i as i32 * 52;
        let selected = i == sel;
        row(c, 260, y, W as i32 - 520, 44, selected, p, 10);
        if i < d.profiles.len() {
            let pr = &d.profiles[i];
            draw_avatar(c, 290, y + 22, 16, Some(pr), PROFILE_COLORS[0]);
            t.draw(c, 320.0, (y + 9) as f32, &pr.name, 22.0, p.text);
            t.draw(c, 600.0, (y + 12) as f32, &format!("cwinsole ID: {}", pr.account_id), 18.0, p.sub);
        } else {
            t.draw(c, 290.0, (y + 9) as f32, "Back", 22.0, p.text);
        }
    }
    list_hints(c, t, p, "Up and Down: choose   Enter: delete   Backspace: back");
}

// ---------------- activity log / notifications ----------------

fn draw_activity(c: &mut Canvas, t: &mut Text, ctx: &DrawCtx, p: &Pal, sel: usize) {
    let Some(d) = ctx.data else { return };
    let mode = ctx.mode.unwrap_or(Mode::ThreeDs);
    let title = if mode == Mode::Wii { "Today - Activity Log" } else { "Activity Log" };
    draw_header(c, t, ctx, p, title);
    panel(c, 120, 92, W as i32 - 240, 576, p);
    if d.stats.is_empty() {
        t.draw(c, 160.0, 120.0, "No activity yet. Launch a game and it shows here.", 22.0, p.sub);
    }
    let n = d.stats.len();
    let len = n + 2;
    let sel = sel.min(len - 1);
    let visible = 8;
    let top = if sel >= visible { sel + 1 - visible } else { 0 };
    for i in top..len.min(top + visible) {
        let row_i = i - top;
        let y = 110 + row_i as i32 * 54;
        let selected = i == sel;
        row(c, 150, y, W as i32 - 300, 46, selected, p, 10);
        if i < n {
            let st = &d.stats[i];
            t.draw(c, 170.0, (y + 6) as f32, &st.title, 22.0, p.text);
            let who = if st.profile.is_empty() { String::new() } else { format!("  ({})", st.profile) };
            t.draw(c, 170.0, (y + 29) as f32, &format!("Played {} time(s). Last: {}{}", st.launches, st.last_played, who), 14.0, p.sub);
            t.draw_right(c, (W - 180) as f32, (y + 12) as f32, &format!("{}x", st.launches), 22.0, p.accent);
        } else if i == n {
            t.draw(c, 170.0, (y + 10) as f32, "Clear Activity Log", 22.0, p.text);
        } else {
            t.draw(c, 170.0, (y + 10) as f32, "Back", 22.0, p.text);
        }
    }
    let total: u64 = d.stats.iter().map(|s| s.launches).sum();
    t.draw_right(c, (W - 160) as f32, 644.0, &format!("{} games, {} launches", n, total), 16.0, p.sub);
    list_hints(c, t, p, "Up and Down: choose   Enter: clear or back   Backspace: home");
}

fn draw_notifications(c: &mut Canvas, t: &mut Text, ctx: &DrawCtx, p: &Pal, sel: usize) {
    let Some(d) = ctx.data else { return };
    let mode = ctx.mode.unwrap_or(Mode::ThreeDs);
    let title = match mode {
        Mode::Wii => "Message Board",
        Mode::WiiU => "Notifications",
        _ => "Notifications",
    };
    draw_header(c, t, ctx, p, title);
    panel(c, 140, 92, W as i32 - 280, 576, p);
    if d.notifications.is_empty() {
        t.draw(c, 180.0, 120.0, "No messages yet. News about your games shows here.", 22.0, p.sub);
    }
    let n = d.notifications.len();
    let len = n + 2;
    let sel = sel.min(len - 1);
    let visible = 8;
    let top = if sel >= visible { sel + 1 - visible } else { 0 };
    for i in top..len.min(top + visible) {
        let row_i = i - top;
        let y = 124 + row_i as i32 * 54;
        let selected = i == sel;
        row(c, 170, y, W as i32 - 340, 46, selected, p, 10);
        if i < n {
            let txt = &d.notifications[i];
            let shown = if txt.chars().count() > 96 { txt.chars().take(96).collect::<String>() + "..." } else { txt.clone() };
            t.draw(c, 190.0, (y + 12) as f32, &shown, 19.0, p.text);
        } else if i == n {
            t.draw(c, 190.0, (y + 12) as f32, "Clear messages", 21.0, p.text);
        } else {
            t.draw(c, 190.0, (y + 12) as f32, "Back", 21.0, p.text);
        }
    }
    list_hints(c, t, p, "Up and Down: choose   Enter: clear or back   Backspace: home");
}

// ---------------- eShop and friends ----------------

fn draw_shop(c: &mut Canvas, t: &mut Text, ctx: &DrawCtx, p: &Pal, sel: usize) {
    let mode = ctx.mode.unwrap_or(Mode::ThreeDs);
    let title = match mode {
        Mode::Wii => "Wii Shop Channel",
        Mode::Ps1 => "PlayStation Store",
        _ => "eShop",
    };
    draw_header(c, t, ctx, p, title);
    panel(c, 160, 92, W as i32 - 320, 576, p);
    t.draw(c, 196.0, 106.0, title, 30.0, p.text);
    let s = ctx.data.map(|d| d.settings.clone()).unwrap_or_default();
    let mut items: Vec<(String, String)> = Vec::new();
    items.push(("cwinsole Games".into(), "Free games made for cwinsole: Turbo Kart, Mushroom Quest and more".into()));
    if s.use_steam {
        items.push(("Search Steam".into(), "Find games on Steam and install them through Steam".into()));
    }
    if s.use_epic {
        items.push(("Search Epic Games".into(), "Find games on Epic Games store and install with Legendary".into()));
    }
    if s.use_itch {
        items.push(("Search itch.io".into(), "Find indie games on itch.io and add them".into()));
    }
    items.push(("Popular free games".into(), "Common free games like Counter-Strike 2 and Apex Legends".into()));
    if s.use_manual {
        items.push(("Add a game manually".into(), "Add any program on this PC with your own title and banner".into()));
    }
    items.push((format!("{} setup", title), "Choose which launchers and sources to use".into()));
    items.push(("Downloads".into(), format!("{} items", ctx.downloads.len())));
    items.push(("Back to home".into(), "Return to the home menu".into()));
    let sel = sel.min(items.len() - 1);
    for (i, (name, desc)) in items.iter().enumerate() {
        let y = 156 + i as i32 * 54;
        let selected = i == sel;
        row(c, 196, y, W as i32 - 392, 46, selected, p, 10);
        t.draw(c, 218.0, (y + 10) as f32, name, 23.0, p.text);
        t.draw(c, 530.0, (y + 13) as f32, desc, 15.0, p.sub);
    }
    list_hints(c, t, p, "Up and Down: choose   Enter: open   Backspace: home");
}

fn draw_wizard(c: &mut Canvas, t: &mut Text, ctx: &DrawCtx, p: &Pal, step: usize, a: [bool; 4]) {
    let mode = ctx.mode.unwrap_or(Mode::ThreeDs);
    let title = match mode {
        Mode::Wii => "Wii Shop Channel Setup",
        Mode::Ps1 => "PlayStation Store Setup",
        _ => "eShop Setup",
    };
    let shop = match mode {
        Mode::Wii => "Wii Shop Channel",
        Mode::Ps1 => "PlayStation Store",
        _ => "eShop",
    };
    draw_header(c, t, ctx, p, title);
    panel(c, 140, 92, W as i32 - 280, 576, p);
    let questions = [
        "Do you have Steam installed?",
        "Do you want to use Epic Games through Legendary?",
        "Do you want to search itch.io games?",
        "Do you want to add games manually?",
    ];
    if step < 4 {
        t.draw(c, 190.0, 116.0, &format!("Step {} of 4", step + 1), 20.0, p.sub);
        t.draw_wrapped(c, 190.0, 152.0, questions[step], 34.0, p.text, 900.0, 42.0, 2);
        let yes = a[step];
        row(c, 190, 280, 240, 72, yes, p, 18);
        row(c, 450, 280, 240, 72, !yes, p, 18);
        t.draw_centered(c, 310.0, 298.0, "Yes", 28.0, p.text);
        t.draw_centered(c, 570.0, 298.0, "No", 28.0, p.text);
        let info = match step {
            0 => {
                if ctx.cfg.steam_path.trim().is_empty() {
                    format!("{} asks Steam to install games and reads the download progress here.", shop)
                } else {
                    format!("Steam folder: {}", ctx.cfg.steam_path)
                }
            }
            1 => "Legendary is the Epic Games command line tool. Install it and log in with legendary auth to install Epic games.".to_string(),
            2 => "You can search itch.io for games and add them to your library. Set an itch.io API key in Settings to download files in the app.".to_string(),
            _ => "Manual add lets you add any game or program on this PC with your own title and banner picture.".to_string(),
        };
        t.draw_wrapped(c, 190.0, 400.0, &info, 20.0, p.sub, 900.0, 28.0, 3);
    } else {
        t.draw(c, 190.0, 118.0, "Setup complete", 34.0, p.text);
        let lines = [
            format!("Steam: {}", if a[0] { "On" } else { "Off" }),
            format!("Epic Games through Legendary: {}", if a[1] { "On" } else { "Off" }),
            format!("itch.io: {}", if a[2] { "On" } else { "Off" }),
            format!("Manual add: {}", if a[3] { "On" } else { "Off" }),
        ];
        for (i, l) in lines.iter().enumerate() {
            t.draw(c, 210.0, 190.0 + i as f32 * 46.0, l, 24.0, p.text);
        }
        t.draw(c, 190.0, 400.0, &format!("Press Enter to save and open the {}.", shop), 22.0, p.accent);
    }
    list_hints(c, t, p, "Left and Right: choose Yes or No   Enter: next   Backspace: back");
}

fn draw_online(c: &mut Canvas, t: &mut Text, ctx: &DrawCtx, p: &Pal, sel: usize, game: u8, room: Option<&crate::cloud::RoomState>, invites: &[crate::cloud::InviteInfo], msg: &str) {
    draw_header(c, t, ctx, p, "Online Games");
    panel(c, 110, 92, W as i32 - 220, 576, p);
    let gname = |g: &str| if g == "c4" { "Connect Four" } else { "Tic Tac Toe" };
    if let Some(r) = room {
        t.draw(c, 160.0, 108.0, &format!("{}   Room code {}", gname(&r.game), r.code), 24.0, p.text);
        let you = if r.you == "host" { "X" } else { "O" };
        let status = match r.status.as_str() {
            "waiting" => "Waiting for your friend. Share the room code.".to_string(),
            "playing" => if r.turn == r.you { format!("You are {}. Your turn. Arrows move, Enter places your mark.", you) } else { format!("You are {}. Waiting for the other player...", you) },
            "draw" => "Draw. Press Enter to leave the room.".to_string(),
            "host_won" | "guest_won" => {
                let won = (r.status == "host_won" && r.you == "host") || (r.status == "guest_won" && r.you == "guest");
                if won { "You win! Press Enter to leave the room.".to_string() } else { "You lose. Press Enter to leave the room.".to_string() }
            }
            _ => r.status.clone(),
        };
        t.draw(c, 160.0, 142.0, &format!("{} vs {}", r.host, if r.guest.is_empty() { "(waiting)" } else { &r.guest }), 17.0, p.sub);
        t.draw(c, 160.0, 166.0, &status, 18.0, p.accent);
        let b: Vec<char> = r.board.chars().collect();
        let playing = r.status == "playing" && r.turn == r.you;
        if r.game == "c4" {
            let cell = 64;
            let x0 = (W as i32 - 7 * cell) / 2;
            let y0 = 206;
            for row in 0..6 {
                for col in 0..7 {
                    let ch = b.get(row * 7 + col).copied().unwrap_or('.');
                    let cx = x0 + col as i32 * cell + cell / 2;
                    let cy = y0 + row as i32 * cell + cell / 2;
                    if ch == 'X' {
                        c.round_rect(cx - 22, cy - 22, 44, 44, 22, rgb(220, 50, 50));
                    } else if ch == 'O' {
                        c.round_rect(cx - 22, cy - 22, 44, 44, 22, rgb(240, 190, 40));
                    } else {
                        c.round_rect(cx - 22, cy - 22, 44, 44, 22, rgb(230, 234, 240));
                    }
                    if playing && col == sel {
                        c.round_frame(cx - 28, cy - 28, 56, 56, 28, p.accent, 3);
                    }
                }
            }
        } else {
            let cell = 104;
            let x0 = (W as i32 - 3 * cell) / 2;
            let y0 = 210;
            for i in 0..9 {
                let row = i / 3;
                let col = i % 3;
                let x = x0 + col as i32 * cell;
                let y = y0 + row as i32 * cell;
                let ch = b.get(i).copied().unwrap_or(' ');
                c.round_rect(x + 4, y + 4, cell - 8, cell - 8, 14, if playing && i == sel { rgb(228, 240, 252) } else { rgb(236, 240, 246) });
                c.round_frame(x + 4, y + 4, cell - 8, cell - 8, 14, if playing && i == sel { p.accent } else { p.panel_edge }, if playing && i == sel { 3 } else { 1 });
                let (label, colr) = match ch {
                    'X' => ("X", rgb(220, 50, 50)),
                    'O' => ("O", rgb(240, 170, 40)),
                    _ => ("", p.sub),
                };
                if !label.is_empty() {
                    t.draw_centered(c, (x + cell / 2) as f32, (y + 28) as f32, label, 52.0, colr);
                }
            }
        }
        if !msg.is_empty() {
            t.draw(c, 160.0, 580.0, msg, 17.0, rgb(200, 60, 60));
        }
        list_hints(c, t, p, "Arrows: move mark   Enter: place mark or leave   Esc: close room");
        return;
    }
    let friends = ctx.friends;
    let ins = invites.len();
    let total = ins + friends.len() + 1;
    if total <= 1 && friends.is_empty() && invites.is_empty() {
        t.draw(c, 160.0, 140.0, "No friends yet. Add a friend first.", 22.0, p.sub);
    }
    let sel = if total > 0 { sel.min(total - 1) } else { 0 };
    for i in 0..total.min(8) {
        let y = 132 + i as i32 * 56;
        row(c, 150, y, W as i32 - 300, 46, i == sel, p, 10);
        if i < ins {
            let iv = &invites[i];
            t.draw(c, 172.0, (y + 10) as f32, &format!("Join {}'s {}", iv.host, gname(&iv.game)), 22.0, p.text);
            t.draw_right(c, (W - 174) as f32, (y + 13) as f32, &format!("code {}", iv.code), 17.0, p.accent);
        } else if i < ins + friends.len() {
            let f = &friends[i - ins];
            t.draw(c, 172.0, (y + 10) as f32, &format!("Invite {} to {}", f.username, if game == 0 { "Tic Tac Toe" } else { "Connect Four" }), 22.0, p.text);
            t.draw_right(c, (W - 174) as f32, (y + 13) as f32, &f.code, 17.0, p.sub);
        } else {
            t.draw(c, 172.0, (y + 10) as f32, "Back to Friends", 22.0, p.text);
        }
    }
    if !msg.is_empty() {
        t.draw(c, 160.0, 600.0, msg, 17.0, rgb(200, 60, 60));
    }
    list_hints(c, t, p, "Up and Down: choose   Left and Right: game   Enter: play or invite   R: refresh   Backspace: friends");
}

fn draw_voice_call(c: &mut Canvas, t: &mut Text, ctx: &DrawCtx, p: &Pal, friend: &str, status: &str) {
    draw_header(c, t, ctx, p, "Voice Call");
    panel(c, 240, 150, W as i32 - 480, 400, p);
    t.draw_centered(c, W as f32 / 2.0, 200.0, friend, 42.0, p.text);
    t.draw_centered(c, W as f32 / 2.0, 276.0, status, 26.0, p.accent);
    t.draw_centered(c, W as f32 / 2.0, 344.0, "Voice call over cwinsole Network", 20.0, p.sub);
    t.draw_centered(c, W as f32 / 2.0, 386.0, "Keep cwinsole open. Press Escape to hang up.", 20.0, p.sub);
    list_hints(c, t, p, "Escape: hang up");
}

fn draw_plugin_store(c: &mut Canvas, t: &mut Text, ctx: &DrawCtx, p: &Pal, sel: usize, loading: bool, err: &str) {
    draw_header(c, t, ctx, p, "Plugin Store");
    panel(c, 140, 92, W as i32 - 280, 576, p);
    t.draw(c, 180.0, 108.0, "Plugins from the cwinsole store", 28.0, p.text);
    if loading {
        t.draw(c, 180.0, 160.0, "Loading plugins...", 22.0, p.sub);
    } else if ctx.plugin_store.is_empty() {
        t.draw(c, 180.0, 160.0, "No plugins in the store yet. Press R to try again.", 22.0, p.sub);
    } else {
        let len = ctx.plugin_store.len();
        let sel = sel.min(len - 1);
        let top = if sel > 4 { sel - 4 } else { 0 };
        for (row_i, i) in (top..len.min(top + 5)).enumerate() {
            let p_item = &ctx.plugin_store[i];
            let y = 158 + row_i as i32 * 92;
            let selected = i == sel;
            row(c, 180, y, W as i32 - 360, 78, selected, p, 12);
            t.draw(c, 202.0, (y + 10) as f32, &p_item.title, 25.0, p.text);
            let installed = crate::plugins::store_plugin_installed(ctx.root, &p_item.id);
            t.draw_right(c, (W - 204) as f32, (y + 13) as f32, if installed { "Installed" } else { "Free" }, 18.0, p.accent);
            let line = format!("by {}   {}", p_item.author, p_item.description);
            let short: String = if line.chars().count() > 96 { line.chars().take(93).collect::<String>() + "..." } else { line };
            t.draw(c, 202.0, (y + 44) as f32, &short, 16.0, p.sub);
        }
    }
    if !err.is_empty() {
        t.draw_wrapped(c, 180.0, 580.0, err, 17.0, rgb(200, 60, 60), 900.0, 24.0, 2);
    }
    list_hints(c, t, p, "Up and Down: plugin   Enter: install   R: refresh   Backspace: shop menu");
}

fn draw_popular(c: &mut Canvas, t: &mut Text, ctx: &DrawCtx, p: &Pal, sel: usize) {
    draw_header(c, t, ctx, p, "Popular free games");
    panel(c, 160, 92, W as i32 - 320, 576, p);
    t.draw(c, 196.0, 108.0, "Free games on Steam", 26.0, p.text);
    for (i, (name, appid)) in POPULAR.iter().enumerate() {
        let y = 152 + i as i32 * 56;
        let selected = i == sel;
        row(c, 196, y, W as i32 - 392, 48, selected, p, 10);
        t.draw(c, 218.0, (y + 11) as f32, name, 23.0, p.text);
        t.draw_right(c, (W - 220) as f32, (y + 14) as f32, &format!("Steam app {}", appid), 17.0, p.sub);
    }
    list_hints(c, t, p, "Up and Down: choose   Enter: add and install with Steam   Backspace: back");
}

fn draw_free_shop(c: &mut Canvas, t: &mut Text, ctx: &DrawCtx, p: &Pal, sel: usize) {
    draw_header(c, t, ctx, p, "cwinsole Games");
    panel(c, 140, 92, W as i32 - 280, 576, p);
    t.draw(c, 180.0, 108.0, "Free games from cwinsole", 28.0, p.text);
    let items = crate::free_games_for_draw(ctx);
    if items.is_empty() {
        t.draw(c, 180.0, 156.0, "No games are available.", 22.0, p.sub);
    }
    let sel = if items.is_empty() { 0 } else { sel.min(items.len() - 1) };
    for (i, (title, desc, status)) in items.iter().enumerate() {
        let y = 158 + i as i32 * 92;
        let selected = i == sel;
        row(c, 180, y, W as i32 - 360, 78, selected, p, 12);
        t.draw(c, 202.0, (y + 10) as f32, title, 25.0, p.text);
        t.draw_right(c, (W - 204) as f32, (y + 13) as f32, status, 18.0, p.accent);
        let short: String = if desc.chars().count() > 96 { desc.chars().take(93).collect::<String>() + "..." } else { desc.clone() };
        t.draw(c, 202.0, (y + 44) as f32, &short, 16.0, p.sub);
    }
    list_hints(c, t, p, "Up and Down: choose   Enter: download or play   Backspace: shop menu");
}

#[allow(clippy::too_many_arguments)]
fn draw_search(c: &mut Canvas, t: &mut Text, ctx: &DrawCtx, p: &Pal, source: &str, query: &str, items: &[crate::net::SearchItem], sel: usize, focus: usize, loading: bool, error: &str) {
    draw_header(c, t, ctx, p, &format!("Search {}", crate::source_label(source)));
    panel(c, 70, 92, W as i32 - 140, 576, p);
    let box_sel = focus == 0;
    c.round_rect(100, 116, W as i32 - 200, 58, 14, if p.light { rgb(255, 255, 255) } else { rgb(14, 26, 40) });
    c.round_frame(100, 116, W as i32 - 200, 58, 14, if box_sel { p.accent } else { p.panel_edge }, if box_sel { 3 } else { 1 });
    let shown = if query.is_empty() { "Type a game name and press Enter to search".to_string() } else { query.to_string() };
    t.draw(c, 122.0, 130.0, &shown, 26.0, if query.is_empty() { p.sub } else { p.text });
    if box_sel {
        let w = t.measure(query, 26.0);
        c.rect(124 + w as i32, 128, 3, 34, p.accent);
    }
    if loading {
        t.draw(c, 122.0, 188.0, "Searching...", 22.0, p.accent);
    } else if !error.is_empty() {
        t.draw_wrapped(c, 122.0, 188.0, error, 20.0, rgb(210, 70, 70), 1000.0, 28.0, 2);
    } else if items.is_empty() {
        t.draw(c, 122.0, 188.0, "No results yet.", 20.0, p.sub);
    }
    let sel = if items.is_empty() { 0 } else { sel.min(items.len() - 1) };
    let top = if sel > 8 { sel - 8 } else { 0 };
    for (row_i, i) in (top..items.len().min(top + 9)).enumerate() {
        let it = &items[i];
        let y = 224 + row_i as i32 * 46;
        let selected = i == sel && focus == 1;
        row(c, 100, y, W as i32 - 200, 40, selected, p, 8);
        t.draw(c, 118.0, (y + 8) as f32, &format!("{}. {}", i + 1, it.title), 21.0, p.text);
        t.draw_right(c, (W - 122) as f32, (y + 10) as f32, &it.detail, 15.0, p.sub);
    }
    list_hints(c, t, p, "Type: search text   Enter: search or add game   Down: results   Esc: back");
}

fn draw_manual_form(c: &mut Canvas, t: &mut Text, ctx: &DrawCtx, p: &Pal, title: &str, path: &str, banner: &str, focus: usize, error: &str) {
    draw_header(c, t, ctx, p, "Add a game manually");
    panel(c, 140, 92, W as i32 - 280, 576, p);
    let fields = [("Game title", title, "Type the name shown on the tile"), ("Program path", path, "Full path of the .exe or file to open"), ("Banner image path (optional)", banner, "Full path of a PNG or JPG picture")];
    for (i, (label, value, hint)) in fields.iter().enumerate() {
        let y = 132 + i as i32 * 132;
        t.draw(c, 186.0, y as f32, label, 21.0, p.sub);
        let focused = i == focus;
        c.round_rect(186, y + 32, W as i32 - 372, 58, 12, if p.light { rgb(255, 255, 255) } else { rgb(14, 26, 40) });
        c.round_frame(186, y + 32, W as i32 - 372, 58, 12, if focused { p.accent } else { p.panel_edge }, if focused { 3 } else { 1 });
        let shown = if value.is_empty() { hint.to_string() } else { value.to_string() };
        t.draw(c, 204.0, (y + 47) as f32, &shown, 21.0, if value.is_empty() { p.sub } else { p.text });
    }
    if !error.is_empty() {
        t.draw(c, 190.0, 560.0, error, 21.0, rgb(210, 70, 70));
    }
    list_hints(c, t, p, "Up and Down: field   Enter: add game   Backspace: delete or back");
}

fn draw_weather(c: &mut Canvas, t: &mut Text, ctx: &DrawCtx, p: &Pal, info: Option<&crate::net::WeatherInfo>, error: &str, loading: bool) {
    let mode = ctx.mode.unwrap_or(Mode::ThreeDs);
    let title = if mode == Mode::Wii { "Forecast Channel" } else { "Weather" };
    draw_header(c, t, ctx, p, title);
    panel(c, 130, 92, W as i32 - 260, 576, p);
    if loading {
        t.draw_centered(c, W as f32 / 2.0, 300.0, "Loading weather...", 32.0, p.text);
    } else if !error.is_empty() {
        t.draw_centered(c, W as f32 / 2.0, 220.0, "Weather is not available", 32.0, rgb(210, 70, 70));
        t.draw_wrapped(c, 200.0, 280.0, error, 22.0, p.text, 880.0, 30.0, 4);
        t.draw(c, 200.0, 410.0, "Press R to try again, or change the city and key in Settings.", 20.0, p.sub);
    } else if let Some(w) = info {
        t.draw(c, 180.0, 116.0, &w.place, 34.0, p.text);
        t.draw(c, 180.0, 178.0, &format!("{:.0} C", w.temp), 92.0, p.accent);
        t.draw(c, 470.0, 200.0, &w.desc, 32.0, p.text);
        t.draw(c, 470.0, 248.0, &format!("Feels like {}", w.feels), 22.0, p.sub);
        t.draw(c, 180.0, 310.0, &format!("Humidity {}    Wind {}", w.humidity, w.wind), 23.0, p.sub);
        for (i, d) in w.days.iter().enumerate() {
            let y = 364 + i as i32 * 56;
            row(c, 170, y, W as i32 - 340, 46, false, p, 10);
            t.draw(c, 190.0, (y + 11) as f32, &d.name, 22.0, p.text);
            t.draw(c, 520.0, (y + 12) as f32, &d.desc, 19.0, p.sub);
            t.draw_right(c, (W - 190) as f32, (y + 11) as f32, &format!("{:.0} / {:.0} C", d.hi, d.lo), 22.0, p.text);
        }
    }
    list_hints(c, t, p, "R: refresh   Backspace: home");
}

#[allow(clippy::too_many_arguments)]
fn draw_mii(c: &mut Canvas, t: &mut Text, ctx: &DrawCtx, p: &Pal, name: &str, field: usize, skin: u8, hair: u8, hair_color: u8, eye: u8, shirt: u8, msg: &str) {
    let mode = ctx.mode.unwrap_or(Mode::ThreeDs);
    let title = match mode {
        Mode::Wii => "Mii Channel",
        Mode::Ps1 => "Character Maker",
        _ => "Mii Maker",
    };
    draw_header(c, t, ctx, p, title);
    panel(c, 60, 92, 560, 576, p);
    let labels = ["Name", "Skin tone", "Hair style", "Hair color", "Eye color", "Shirt color", "Save picture", "Send picture to a friend", "Back"];
    for (i, l) in labels.iter().enumerate() {
        let y = 110 + i as i32 * 46;
        let selected = i == field;
        row(c, 82, y, 516, 38, selected, p, 9);
        let value = match i {
            0 => if name.is_empty() { "(empty)".to_string() } else { name.to_string() },
            1 => format!("{} / 6", skin + 1),
            2 => format!("{} / 5", hair + 1),
            3 => format!("{} / 8", hair_color + 1),
            4 => format!("{} / 6", eye + 1),
            5 => format!("{} / 10", shirt + 1),
            _ => String::new(),
        };
        t.draw(c, 98.0, (y + 8) as f32, l, 19.0, p.text);
        t.draw_right(c, 582.0, (y + 8) as f32, &value, 19.0, p.sub);
    }
    if !msg.is_empty() {
        t.draw_wrapped(c, 84.0, 540.0, msg, 16.0, p.sub, 510.0, 22.0, 4);
    }
    panel(c, 650, 92, 570, 576, p);
    c.round_rect(670, 150, 530, 380, 20, rgb(200, 220, 240));
    draw_mii_art(
        c,
        660,
        140,
        540,
        MII_SKIN[skin as usize % MII_SKIN.len()],
        hair,
        MII_HAIR[hair_color as usize % MII_HAIR.len()],
        MII_EYE[eye as usize % MII_EYE.len()],
        MII_SHIRT[shirt as usize % MII_SHIRT.len()],
    );
    let shown = if name.is_empty() { "Mii" } else { name };
    t.draw_centered(c, 935.0, 572.0, shown, 28.0, p.text);
    list_hints(c, t, p, "Up and Down: item   Left and Right: change   Type: name   Enter: save or send");
}

const SETTINGS_CATS: [(&str, &str); 6] = [
    ("Console and sound", "Music, sound effects, volume and theme accent"),
    ("Profile and Network ID", "Profile, sign in, cloud server, friends and achievements"),
    ("Internet and Weather", "Windows internet settings, connection test, weather city and key"),
    ("Shop and downloads", "Shop sources, itch.io key, banners and shop setup"),
    ("System", "Updates, console setup, reset, change mode and exit"),
    ("Advanced", "Steam, Legendary, NVDA DLL and plugins"),
];

fn settings_ui_items(ctx: &DrawCtx, cat: usize) -> Vec<(String, String)> {
    let s = ctx.data.map(|d| d.settings.clone()).unwrap_or_default();
    let onoff = |b: bool| if b { "On".to_string() } else { "Off".to_string() };
    let secret = |b: &str| if b.trim().is_empty() { "Not set".to_string() } else { "Set".to_string() };
    let prof = ctx.profile();
    let pname = match prof {
        Some(x) => format!("{} ({})", x.name, x.account_id),
        None => s.player_name.clone(),
    };
    match cat {
        0 => {
            let mut v: Vec<(String, String)> = SETTINGS_CATS.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
            v.push(("Back to home".into(), String::new()));
            v
        }
        1 => vec![
            ("Music".into(), onoff(s.music)),
            ("Sound effects".into(), onoff(s.sound)),
            ("Volume".into(), format!("{} of 10", ctx.cfg.volume)),
            ("Theme accent".into(), format!("{} of 4", (s.accent % 4) + 1)),
            ("Language".into(), s.language.clone()),
            ("Country or region".into(), s.region.clone()),
            ("Screen aspect".into(), s.aspect.clone()),
            ("Date and time".into(), "Windows time".into()),
            ("Back".into(), String::new()),
        ],
        2 => {
            let acct = if s.cloud_email.trim().is_empty() { "Not signed in".to_string() } else { format!("{} ({})", s.cloud_email, if s.cloud_friend_code.is_empty() { "no friend code" } else { &s.cloud_friend_code }) };
            vec![
                ("Current profile".into(), pname),
                ("Ask for a profile at start".into(), onoff(s.user_select_on_boot)),
                ("cwinsole Network account".into(), acct),
                ("Cloud server URL".into(), if ctx.cfg.cloud_url.trim().is_empty() { "Not set".into() } else { ctx.cfg.cloud_url.clone() }),
                ("Friends".into(), format!("{} friends", ctx.friends.len())),
                ("Back".into(), String::new()),
            ]
        }
        3 => vec![
            ("Internet Settings".into(), "on or off".into()),
            ("Test Internet connection".into(), "Test".into()),
            ("Weather city".into(), s.city.clone()),
            ("Weather provider".into(), ctx.cfg.weather_provider.clone()),
            ("Weather API key (OpenWeatherMap)".into(), secret(&ctx.cfg.weather_api_key)),
            ("Back".into(), String::new()),
        ],
        4 => vec![
            ("itch.io API key".into(), secret(&ctx.cfg.itch_api_key)),
            ("Shop source: Steam".into(), onoff(s.use_steam)),
            ("Shop source: Epic Games (Legendary)".into(), onoff(s.use_epic)),
            ("Shop source: itch.io".into(), onoff(s.use_itch)),
            ("Shop source: Manual add".into(), onoff(s.use_manual)),
            ("Change game banners".into(), "Open".into()),
            ("Run shop setup again".into(), "Open".into()),
            ("Back".into(), String::new()),
        ],
        5 => vec![
            ("Check for updates".into(), format!("Version {}", crate::update::CURRENT)),
            ("Run console setup again".into(), "Open".into()),
            ("Reset this mode's data".into(), "Reset".into()),
            ("Reset all data".into(), "Reset".into()),
            ("Change mode".into(), "Choose mode".into()),
            ("Exit cwinsole".into(), "Exit".into()),
            ("Back".into(), String::new()),
        ],
        6 => vec![
            ("Steam folder (advanced)".into(), if ctx.cfg.steam_path.trim().is_empty() { "Auto".into() } else { ctx.cfg.steam_path.clone() }),
            ("Legendary path (advanced)".into(), if ctx.cfg.legendary_path.trim().is_empty() { "Auto".into() } else { ctx.cfg.legendary_path.clone() }),
            ("NVDA client DLL (advanced)".into(), if ctx.cfg.nvda_dll.trim().is_empty() { "Auto".into() } else { ctx.cfg.nvda_dll.clone() }),
            ("Plugins (advanced)".into(), onoff(ctx.cfg.plugins_enabled)),
            ("Back".into(), String::new()),
        ],
        _ => Vec::new(),
    }
}

fn draw_settings(c: &mut Canvas, t: &mut Text, ctx: &DrawCtx, p: &Pal, cat: usize, sel: usize) {
    let mode = ctx.mode.unwrap_or(Mode::ThreeDs);
    let base_title = match mode {
        Mode::Wii => "Wii Options",
        Mode::Ps1 => "Console Settings",
        _ => "System Settings",
    };
    let title = if cat == 0 { base_title.to_string() } else { format!("{} - {}", base_title, SETTINGS_CATS[(cat - 1).min(SETTINGS_CATS.len() - 1)].0) };
    draw_header(c, t, ctx, p, &title);
    panel(c, 90, 92, W as i32 - 180, 576, p);
    let items = settings_ui_items(ctx, cat);
    let len = items.len().max(1);
    let sel = sel.min(len - 1);
    let visible = 11;
    let top = if sel >= visible { sel + 1 - visible } else { 0 };
    for (row_i, i) in (top..len.min(top + visible)).enumerate() {
        let y = 108 + row_i as i32 * 47;
        let selected = i == sel;
        row(c, 112, y, W as i32 - 224, 39, selected, p, 8);
        t.draw(c, 130.0, (y + 8) as f32, &items[i].0, 19.0, p.text);
        t.draw_right(c, (W - 140) as f32, (y + 8) as f32, &items[i].1, 19.0, p.sub);
    }
    let np = if ctx.music.is_empty() { "Music: off".to_string() } else { format!("Music: {}", ctx.music) };
    let np_short: String = if np.chars().count() > 70 { np.chars().take(67).collect::<String>() + "..." } else { np };
    t.draw_right(c, (W - 130) as f32, 634.0, &np_short, 14.0, p.sub);
    if cat == 0 {
        list_hints(c, t, p, "Up and Down: category   Enter: open   PgUp / PgDn: music track   Backspace: home");
    } else {
        list_hints(c, t, p, "Up and Down: item   Left and Right: change   Enter: open   Backspace: settings");
    }
}

fn draw_chat(c: &mut Canvas, t: &mut Text, ctx: &DrawCtx, p: &Pal, input: &str, loading: bool, err: &str) {
    draw_header(c, t, ctx, p, "Everyone Chat");
    panel(c, 90, 92, W as i32 - 180, 576, p);
    let signed = !ctx.data.map(|d| &d.settings).map(|s| s.cloud_token.trim().is_empty()).unwrap_or(true);
    if ctx.chat.is_empty() {
        t.draw(c, 126.0, 124.0, if loading { "Loading chat..." } else { "No messages yet. Say hello!" }, 24.0, p.sub);
    }
    let start = ctx.chat.len().saturating_sub(9);
    for (row_i, m) in ctx.chat.iter().skip(start).enumerate() {
        let y = 122 + row_i as i32 * 46;
        let line = format!("{}: {}", m.user, m.text);
        let short: String = if line.chars().count() > 96 { line.chars().take(93).collect::<String>() + "..." } else { line };
        t.draw(c, 126.0, y as f32, &short, 20.0, p.text);
    }
    c.round_rect(120, 574, W as i32 - 240, 54, 12, if p.light { rgb(255, 255, 255) } else { rgb(14, 26, 40) });
    c.round_frame(120, 574, W as i32 - 240, 54, 12, p.accent, 2);
    let shown = if input.is_empty() { if signed { "Type a message and press Enter to send".to_string() } else { "Sign in to cwinsole Network to send messages".to_string() } } else { input.to_string() };
    t.draw(c, 140.0, 588.0, &shown, 21.0, if input.is_empty() { p.sub } else { p.text });
    if !err.is_empty() {
        t.draw(c, 126.0, 536.0, err, 17.0, rgb(200, 60, 60));
    } else if loading {
        t.draw(c, 126.0, 536.0, "Loading...", 17.0, p.sub);
    }
    list_hints(c, t, p, "Type: message   Enter: send   R: refresh   Backspace: delete or home   Esc: home");
}

fn draw_friends(c: &mut Canvas, t: &mut Text, ctx: &DrawCtx, p: &Pal, sel: usize, loading: bool, err: &str) {
    draw_header(c, t, ctx, p, "Friends");
    panel(c, 140, 92, W as i32 - 280, 576, p);
    let s = ctx.data.map(|d| d.settings.clone()).unwrap_or_default();
    let signed = !s.cloud_token.trim().is_empty();
    if signed {
        t.draw(c, 180.0, 108.0, &format!("Your friend code: {}   Account: {}", if s.cloud_friend_code.is_empty() { "-" } else { &s.cloud_friend_code }, s.cloud_email), 20.0, p.accent);
    } else {
        t.draw_wrapped(c, 180.0, 112.0, "You are not signed in. Sign in to cwinsole Network in Settings, Profile and Network ID, to add friends.", 20.0, p.sub, 900.0, 28.0, 2);
    }
    if ctx.friends.is_empty() {
        t.draw(c, 180.0, 190.0, if loading { "Loading friends..." } else if signed { "No friends yet. Press A to add a friend by friend code." } else { "" }, 22.0, p.sub);
    }
    let sel = if ctx.friends.is_empty() { 0 } else { sel.min(ctx.friends.len() - 1) };
    for (i, f) in ctx.friends.iter().enumerate().take(7) {
        let y = 186 + i as i32 * 52;
        row(c, 180, y, W as i32 - 360, 44, i == sel, p, 10);
        t.draw(c, 202.0, (y + 9) as f32, &f.username, 22.0, p.text);
        t.draw(c, 470.0, (y + 12) as f32, &f.code, 18.0, p.sub);
        t.draw_right(c, (W - 204) as f32, (y + 12) as f32, &format!("{} achievements", f.achievements), 17.0, p.sub);
    }
    if !err.is_empty() {
        t.draw_wrapped(c, 180.0, 560.0, err, 17.0, rgb(200, 60, 60), 900.0, 24.0, 2);
    }
    list_hints(c, t, p, "Up and Down: friend   A: add friend   Enter: remove   R: refresh   Backspace: home");
}

#[allow(clippy::too_many_arguments)]
fn draw_cloud_auth(c: &mut Canvas, t: &mut Text, ctx: &DrawCtx, p: &Pal, _mode: u8, email: &str, password: &str, username: &str, field: usize, busy: bool, err: &str) {
    draw_header(c, t, ctx, p, "cwinsole Network");
    panel(c, 190, 112, W as i32 - 380, 520, p);
    t.draw(c, 250.0, 140.0, if ctx.cfg.cloud_url.trim().is_empty() { "Cloud server URL: not set (Settings, Profile and Network ID)" } else { "Cloud server: set" }, 17.0, p.sub);
    let pass_mask = "*".repeat(password.len().min(40));
    let labels = ["Email", "Password", "User name"];
    let values = [email.to_string(), pass_mask, username.to_string()];
    for i in 0..3 {
        let y = 186 + i as i32 * 86;
        t.draw(c, 250.0, y as f32, labels[i], 19.0, p.sub);
        let focused = i == field;
        c.round_rect(250, y + 28, W as i32 - 500, 52, 12, if p.light { rgb(255, 255, 255) } else { rgb(14, 26, 40) });
        c.round_frame(250, y + 28, W as i32 - 500, 52, 12, if focused { p.accent } else { p.panel_edge }, if focused { 3 } else { 1 });
        let shown = if values[i].is_empty() {
            match i {
                0 => "Type your email".to_string(),
                1 => "Type your password".to_string(),
                _ => "Type your user name".to_string(),
            }
        } else {
            values[i].clone()
        };
        let col = if values[i].is_empty() { p.sub } else { p.text };
        t.draw(c, 270.0, (y + 40) as f32, &shown, 21.0, col);
    }
    let by = 456;
    let bw = (W as i32 - 500 - 16) / 2;
    let sign_focus = field == 3;
    let create_focus = field == 4;
    c.round_rect(250, by, bw, 50, 25, if sign_focus { p.accent } else { p.panel_edge });
    t.draw_centered(c, (250 + bw / 2) as f32, (by + 12) as f32, "Sign in", 22.0, if sign_focus { rgb(255, 255, 255) } else { p.text });
    c.round_rect(250 + bw + 16, by, bw, 50, 25, if create_focus { p.accent } else { p.panel_edge });
    t.draw_centered(c, (250 + bw + 16 + bw / 2) as f32, (by + 12) as f32, "Create account", 22.0, if create_focus { rgb(255, 255, 255) } else { p.text });
    if busy {
        t.draw(c, 250.0, 548.0, "Talking to the cloud server...", 20.0, p.sub);
    } else if !err.is_empty() {
        t.draw_wrapped(c, 250.0, 540.0, err, 18.0, rgb(200, 60, 60), 760.0, 24.0, 2);
    }
    // hint mentions controls
    list_hints(c, t, p, "Up and Down: field or button   Enter: next field or send   Esc: back");
}

fn draw_account_settings(c: &mut Canvas, t: &mut Text, ctx: &DrawCtx, p: &Pal, sel: usize) {
    draw_header(c, t, ctx, p, "cwinsole Network ID Settings");
    panel(c, 190, 112, W as i32 - 380, 520, p);
    let s = ctx.data.map(|d| d.settings.clone()).unwrap_or_default();
    let signed = !s.cloud_email.trim().is_empty();
    let mut items: Vec<(String, String)> = Vec::new();
    if signed {
        let code = if s.cloud_friend_code.is_empty() { "no friend code".to_string() } else { s.cloud_friend_code.clone() };
        items.push(("Account details".into(), s.cloud_email.clone()));
        items.push(("Change user name".into(), "Change".into()));
        items.push(("Change password".into(), "Change".into()));
        items.push(("Sign out".into(), format!("friend code {}", code)));
        items.push(("Delete account".into(), "Delete".into()));
        items.push(("Back".into(), String::new()));
    } else {
        items.push(("Sign in or create account".into(), "Open".into()));
        items.push(("Back".into(), String::new()));
    }
    let len = items.len().max(1);
    let sel = sel.min(len - 1);
    let top = if sel >= 7 { sel + 1 - 7 } else { 0 };
    for (row_i, i) in (top..len.min(top + 7)).enumerate() {
        let y = 150 + row_i as i32 * 50;
        row(c, 230, y, W as i32 - 460, 40, i == sel, p, 10);
        t.draw(c, 252.0, (y + 9) as f32, &items[i].0, 21.0, p.text);
        t.draw_right(c, (W - 252) as f32, (y + 10) as f32, &items[i].1, 17.0, p.sub);
    }
    if signed {
        t.draw(c, 230.0, 512.0, "Signed in to cwinsole Network", 18.0, p.accent);
    } else {
        let note = if ctx.cfg.cloud_url.trim().is_empty() { "Not signed in. Cloud server URL is not set." } else { "Not signed in. Sign in or create an account." };
        t.draw(c, 230.0, 512.0, note, 18.0, p.sub);
    }
    list_hints(c, t, p, "Up and Down: item   Enter: open   Backspace: settings");
}

fn draw_internet_settings(c: &mut Canvas, t: &mut Text, ctx: &DrawCtx, p: &Pal, sel: usize, adapters: &[crate::net::NetAdapter], msg: &str) {
    draw_header(c, t, ctx, p, "Internet Settings");
    panel(c, 130, 92, W as i32 - 260, 576, p);
    t.draw(c, 170.0, 106.0, "Windows network adapters", 26.0, p.text);
    let actions = ["Test Internet connection", "Open Windows network settings", "Back"];
    let total = adapters.len() + actions.len();
    let sel = sel.min(total.saturating_sub(1));
    let visible = 8;
    let top = if sel >= visible { sel + 1 - visible } else { 0 };
    if adapters.is_empty() {
        t.draw(c, 170.0, 146.0, "No network adapters found.", 20.0, p.sub);
    }
    for (row_i, i) in (top..total.min(top + visible)).enumerate() {
        let y = 146 + row_i as i32 * 44;
        let selected = i == sel;
        row(c, 170, y, W as i32 - 340, 36, selected, p, 9);
        if i < adapters.len() {
            let a = &adapters[i];
            t.draw(c, 190.0, (y + 7) as f32, &a.name, 20.0, p.text);
            let state = format!("{}  {}", if a.enabled { "On" } else { "Off" }, if a.connected { "Connected" } else { "Not connected" });
            t.draw_right(c, (W - 190) as f32, (y + 8) as f32, &state, 17.0, if a.enabled { p.accent } else { p.sub });
        } else {
            t.draw(c, 190.0, (y + 7) as f32, actions[i - adapters.len()], 20.0, p.text);
        }
    }
    if !msg.is_empty() {
        let short: String = if msg.chars().count() > 110 { msg.chars().take(107).collect::<String>() + "..." } else { msg.to_string() };
        t.draw(c, 170.0, 600.0, &short, 17.0, p.sub);
    }
    list_hints(c, t, p, "Up and Down: item   Enter: turn adapter on or off   R: refresh   Backspace: settings");
}

fn draw_channel_launch(c: &mut Canvas, t: &mut Text, ctx: &DrawCtx, p: &Pal, sel: usize, button: usize) {
    let items = crate::home_items_for_draw(ctx);
    let title = items.get(sel).map(|x| x.title.clone()).unwrap_or_else(|| "Channel".into());
    let desc = items.get(sel).map(|x| x.desc.clone()).unwrap_or_default();
    let mode = ctx.mode.unwrap_or(Mode::Wii);
    if mode == Mode::Wii {
        c.gradient_v(rgb(236, 244, 250), rgb(208, 228, 242));
    } else {
        draw_bg(c, ctx, p);
    }
    panel(c, 110, 110, W as i32 - 220, 470, p);
    t.draw(c, 160.0, 140.0, &title, 40.0, p.text);
    t.draw_wrapped(c, 160.0, 216.0, &desc, 23.0, p.sub, 900.0, 32.0, 4);
    let y = 430;
    for (i, label) in ["Start", "Cancel"].iter().enumerate() {
        let x = 360 + i as i32 * 290;
        let selected = i == button;
        row(c, x, y, 250, 74, selected, p, 18);
        if selected {
            let col = if i == 0 { p.accent } else { rgb(120, 126, 140) };
            c.round_rect(x, y, 250, 74, 18, col);
        }
        t.draw_centered(c, (x + 125) as f32, (y + 20) as f32, label, 29.0, if selected { rgb(255, 255, 255) } else { p.text });
    }
    list_hints(c, t, p, "Left and Right: Start or Cancel   Enter: confirm   Backspace: cancel");
}

fn draw_banner_pick(c: &mut Canvas, t: &mut Text, ctx: &DrawCtx, p: &Pal, sel: usize) {
    draw_header(c, t, ctx, p, "Change game banners");
    panel(c, 170, 92, W as i32 - 340, 576, p);
    let mut labels: Vec<String> = ctx.data.map(|d| d.library.iter().map(|g| g.title.clone()).collect()).unwrap_or_default();
    labels.push("Back".to_string());
    let len = labels.len();
    let sel = sel.min(len - 1);
    let visible = 9;
    let top = if sel >= visible { sel + 1 - visible } else { 0 };
    if labels.len() <= 1 {
        t.draw(c, 206.0, 128.0, "No games in the library yet. Add a game in the shop first.", 22.0, p.sub);
    }
    for (row_i, i) in (top..len.min(top + visible)).enumerate() {
        let y = 124 + row_i as i32 * 52;
        let selected = i == sel;
        row(c, 206, y, W as i32 - 412, 44, selected, p, 10);
        t.draw(c, 226.0, (y + 9) as f32, &labels[i], 22.0, p.text);
    }
    list_hints(c, t, p, "Up and Down: choose   Enter: set banner path   Backspace: settings");
}

fn draw_downloads(c: &mut Canvas, t: &mut Text, ctx: &DrawCtx, p: &Pal, sel: usize) {
    draw_header(c, t, ctx, p, "Downloads");
    panel(c, 90, 92, W as i32 - 180, 576, p);
    if ctx.downloads.is_empty() {
        t.draw(c, 130.0, 128.0, "No downloads yet. Add a game from the shop.", 24.0, p.sub);
    }
    let sel = if ctx.downloads.is_empty() { 0 } else { sel.min(ctx.downloads.len() - 1) };
    for (i, d) in ctx.downloads.iter().enumerate() {
        if i >= 9 {
            break;
        }
        let y = 112 + i as i32 * 58;
        let selected = i == sel;
        if selected {
            row(c, 110, y - 4, W as i32 - 220, 54, true, p, 10);
        }
        t.draw(c, 130.0, y as f32, &format!("{}  [{}]", d.title, d.source), 22.0, p.text);
        let sc = if d.done && d.ok { rgb(20, 150, 80) } else if d.done { rgb(200, 60, 60) } else { p.sub };
        let line = if p.light { sc } else if d.done && d.ok { rgb(150, 230, 170) } else if d.done { rgb(230, 130, 130) } else { p.sub };
        t.draw_right(c, (W - 120) as f32, y as f32, &format!("{:.0}%  {}", d.percent, d.status), 17.0, line);
        let fg = if d.done && !d.ok { rgb(200, 70, 70) } else if d.done { rgb(60, 180, 110) } else { p.accent };
        c.progress(130, y + 30, W as i32 - 260, 14, d.percent / 100.0, fg, if p.light { rgb(222, 226, 234) } else { rgb(40, 56, 76) });
    }
    list_hints(c, t, p, "Up and Down: choose   R: refresh   Backspace: home");
}

// ---------------- YouTube ----------------

fn draw_yt_home(c: &mut Canvas, t: &mut Text, ctx: &DrawCtx, p: &Pal, sel: usize) {
    draw_header(c, t, ctx, p, "YouTube");
    panel(c, 180, 92, W as i32 - 360, 576, p);
    let favs = ctx.yt_favorites;
    let hist = ctx.yt_history;
    let items: [(String, String); 4] = [
        ("Search YouTube".into(), "Find videos and play them".into()),
        ("Favorites".into(), format!("{} videos", favs)),
        ("History".into(), format!("{} videos", hist)),
        ("Back to home".into(), String::new()),
    ];
    for (i, (name, sub)) in items.iter().enumerate() {
        let y = 132 + i as i32 * 74;
        let selected = i == sel;
        row(c, 214, y, W as i32 - 428, 58, selected, p, 12);
        t.draw(c, 236.0, (y + 14) as f32, name, 25.0, p.text);
        t.draw_right(c, (W - 240) as f32, (y + 18) as f32, sub, 18.0, p.sub);
    }
    // red play badge
    c.round_rect(W as i32 / 2 - 46, 470, 92, 66, 18, rgb(255, 0, 0));
    c.round_rect(W as i32 / 2 - 8, 486, 16, 34, 5, rgb(255, 255, 255));
    c.round_rect(W as i32 / 2 - 2, 492, 12, 22, 4, rgb(255, 255, 255));
    list_hints(c, t, p, "Up and Down: choose   Enter: open   Backspace: home");
}

#[allow(clippy::too_many_arguments)]
fn draw_yt_search(c: &mut Canvas, t: &mut Text, ctx: &DrawCtx, p: &Pal, query: &str, items: &[crate::youtube::YtVideo], sel: usize, focus: usize, loading: bool, error: &str) {
    draw_header(c, t, ctx, p, "YouTube - Search");
    panel(c, 70, 92, W as i32 - 140, 576, p);
    let box_sel = focus == 0;
    c.round_rect(100, 116, W as i32 - 200, 58, 14, if p.light { rgb(255, 255, 255) } else { rgb(14, 26, 40) });
    c.round_frame(100, 116, W as i32 - 200, 58, 14, if box_sel { rgb(255, 0, 0) } else { p.panel_edge }, if box_sel { 3 } else { 1 });
    let shown = if query.is_empty() { "Type what you want to watch, then press Enter".to_string() } else { query.to_string() };
    t.draw(c, 122.0, 130.0, &shown, 26.0, if query.is_empty() { p.sub } else { p.text });
    if box_sel {
        let w = t.measure(query, 26.0);
        c.rect(124 + w as i32, 128, 3, 34, rgb(255, 0, 0));
    }
    if loading {
        t.draw(c, 122.0, 188.0, "Searching YouTube...", 22.0, rgb(255, 0, 0));
    } else if !error.is_empty() {
        t.draw_wrapped(c, 122.0, 188.0, error, 20.0, rgb(210, 70, 70), 1050.0, 28.0, 2);
    } else if items.is_empty() {
        t.draw(c, 122.0, 188.0, "No results yet. yt-dlp is needed to search and play YouTube videos.", 20.0, p.sub);
    }
    let sel = if items.is_empty() { 0 } else { sel.min(items.len() - 1) };
    let top = if sel > 8 { sel - 8 } else { 0 };
    for (row_i, i) in (top..items.len().min(top + 9)).enumerate() {
        let v = &items[i];
        let y = 224 + row_i as i32 * 46;
        let selected = i == sel && focus == 1;
        row(c, 100, y, W as i32 - 200, 40, selected, p, 8);
        let num = if focus == 1 { format!("{}. ", i + 1) } else { format!("{}. ", i + 1) };
        let mut title = format!("{}{}", num, v.title);
        if title.len() > 56 {
            title = format!("{}...", &title[..53]);
        }
        t.draw(c, 118.0, (y + 8) as f32, &title, 20.0, p.text);
        let mut right = v.channel.clone();
        let dur = crate::youtube::format_duration(v.duration);
        if !dur.is_empty() {
            right = format!("{}  {}", right, dur);
        }
        t.draw_right(c, (W - 122) as f32, (y + 10) as f32, &right, 15.0, p.sub);
    }
    list_hints(c, t, p, "Type: words   Enter: search or play   Down: results   F: favorite   R: search again   Esc: back");
}

fn draw_yt_list(c: &mut Canvas, t: &mut Text, ctx: &DrawCtx, p: &Pal, kind: u8, sel: usize, msg: &str) {
    let title = if kind == 0 { "YouTube - Favorites" } else { "YouTube - History" };
    draw_header(c, t, ctx, p, title);
    panel(c, 70, 92, W as i32 - 140, 576, p);
    let items: Vec<crate::youtube::YtVideo> = if kind == 0 { ctx.yt_favorites_list.to_vec() } else { ctx.yt_history_list.to_vec() };
    if items.is_empty() {
        let hint = if kind == 0 { "No favorite videos yet. Press F on a video in search to add it." } else { "No videos watched yet. Search YouTube and play a video." };
        t.draw_centered(c, W as f32 / 2.0, 300.0, hint, 24.0, p.sub);
    }
    let sel = if items.is_empty() { 0 } else { sel.min(items.len() - 1) };
    let top = if sel > 8 { sel - 8 } else { 0 };
    for (row_i, i) in (top..items.len().min(top + 9)).enumerate() {
        let v = &items[i];
        let y = 116 + row_i as i32 * 46;
        let selected = i == sel;
        row(c, 100, y, W as i32 - 200, 40, selected, p, 8);
        let mut line = format!("{}. {}", i + 1, v.title);
        if line.len() > 56 {
            line = format!("{}...", &line[..53]);
        }
        t.draw(c, 118.0, (y + 8) as f32, &line, 20.0, p.text);
        let mut right = v.channel.clone();
        let dur = crate::youtube::format_duration(v.duration);
        if !dur.is_empty() {
            right = format!("{}  {}", right, dur);
        }
        t.draw_right(c, (W - 122) as f32, (y + 10) as f32, &right, 15.0, p.sub);
    }
    if !msg.is_empty() {
        t.draw(c, 110.0, 628.0, msg, 18.0, p.sub);
    }
    let hints = if kind == 0 { "Enter: play   F: remove from favorites   Esc: back" } else { "Enter: play   F: add or remove favorite   Delete: remove from history   Esc: back" };
    list_hints(c, t, p, hints);
}

fn draw_input(c: &mut Canvas, t: &mut Text, ctx: &DrawCtx, p: &Pal, title: &str, value: &str) {
    draw_header(c, t, ctx, p, title);
    panel(c, 150, 130, W as i32 - 300, 430, p);
    t.draw(c, 200.0, 160.0, title, 28.0, p.text);
    c.round_rect(200, 240, W as i32 - 400, 70, 14, if p.light { rgb(255, 255, 255) } else { rgb(14, 26, 40) });
    c.round_frame(200, 240, W as i32 - 400, 70, 14, p.accent, 3);
    t.draw(c, 220.0, 260.0, value, 27.0, p.text);
    let w = t.measure(value, 27.0);
    c.rect(222 + w as i32, 258, 3, 36, p.accent);
    t.draw(c, 200.0, 340.0, "Type to edit. Enter: save. Backspace: delete. Esc: cancel.", 19.0, p.sub);
}

fn draw_confirm(c: &mut Canvas, t: &mut Text, ctx: &DrawCtx, p: &Pal, msg: &str, yes: bool, ok_labels: bool) {
    draw_header(c, t, ctx, p, "Please confirm");
    panel(c, 190, 140, W as i32 - 380, 430, p);
    let (l_yes, l_no) = if ok_labels { ("OK", "Cancel") } else { ("Yes", "No") };
    let msg = if ok_labels { msg.strip_suffix(" and you must click OK to continue.").unwrap_or(msg).to_string() + " Press Enter on OK to continue." } else { msg.to_string() };
    t.draw_wrapped(c, 240.0, 176.0, &msg, 23.0, p.text, 800.0, 32.0, 6);
    row(c, 300, 450, 240, 68, yes, p, 16);
    row(c, 580, 450, 240, 68, !yes, p, 16);
    if yes {
        c.round_rect(300, 450, 240, 68, 16, rgb(200, 60, 60));
        t.draw_centered(c, 420.0, 466.0, l_yes, 29.0, rgb(255, 255, 255));
        t.draw_centered(c, 700.0, 466.0, l_no, 29.0, p.text);
    } else {
        c.round_rect(580, 450, 240, 68, 16, p.accent);
        t.draw_centered(c, 420.0, 466.0, l_yes, 29.0, p.text);
        t.draw_centered(c, 700.0, 466.0, l_no, 29.0, rgb(255, 255, 255));
    }
    list_hints(c, t, p, "Left and Right: choose   Enter: confirm   Backspace: cancel");
}

fn draw_message(c: &mut Canvas, t: &mut Text, ctx: &DrawCtx, p: &Pal, title: &str, body: &str) {
    draw_header(c, t, ctx, p, title);
    panel(c, 190, 180, W as i32 - 380, 340, p);
    t.draw_wrapped(c, 250.0, 222.0, body, 25.0, p.text, 780.0, 34.0, 5);
    list_hints(c, t, p, "Enter: back to home");
}
