//! Headless end-to-end test of the setup wizards, profile system and new apps.
//! Run with: cwinsole.exe --flowtest
//! No window, no sound and no NVDA speech: it sends key presses to the app logic.

use crate::config::*;
use crate::nvda::Nvda;
use crate::{home_cols_for_test as home_cols, setup_steps, App, HomeApp, Screen, SetupStep};

// Move the Home screen selection to an item index with real key presses (row by row).
fn home_goto(app: &mut App, target: usize) {
    app.screen = Screen::Home { sel: 0 };
    let cols = home_cols(app.mode.unwrap_or(Mode::ThreeDs));
    let len = app.home_items().len();
    let target = target.min(len.saturating_sub(1));
    let mut sel = 0usize;
    while sel + cols <= target {
        app.handle_key(Key::Down, false);
        sel += cols;
    }
    while sel < target {
        app.handle_key(Key::Right, false);
        sel += 1;
    }
}
use minifb::Key;
use std::fs;
use std::path::Path;
use std::time::Duration;

fn key_for(ch: char) -> Option<Key> {
    Some(match ch.to_ascii_lowercase() {
        'a' => Key::A, 'b' => Key::B, 'c' => Key::C, 'd' => Key::D, 'e' => Key::E, 'f' => Key::F,
        'g' => Key::G, 'h' => Key::H, 'i' => Key::I, 'j' => Key::J, 'k' => Key::K, 'l' => Key::L,
        'm' => Key::M, 'n' => Key::N, 'o' => Key::O, 'p' => Key::P, 'q' => Key::Q, 'r' => Key::R,
        's' => Key::S, 't' => Key::T, 'u' => Key::U, 'v' => Key::V, 'w' => Key::W, 'x' => Key::X,
        'y' => Key::Y, 'z' => Key::Z,
        '0'..='9' => {
            let d = ch as u8 - b'0';
            [Key::Key0, Key::Key1, Key::Key2, Key::Key3, Key::Key4, Key::Key5, Key::Key6, Key::Key7, Key::Key8, Key::Key9][d as usize]
        }
        _ => return None,
    })
}

pub fn run() -> i32 {
    let root = std::env::temp_dir().join("cwinsole_flowtest");
    let _ = fs::remove_dir_all(&root);
    let _ = fs::create_dir_all(&root);
    let mut app = App::new(root.clone());
    app.muted = true;
    app.nvda = Nvda::silent();

    // Mode chooser: keys must work before any mode is open.
    app.handle_key(Key::Down, false);
    let down_ok = matches!(app.screen, Screen::Choose { sel: 1 });
    app.handle_key(Key::Up, false);
    app.handle_key(Key::PageDown, false);
    let up_ok = matches!(app.screen, Screen::Choose { sel: 0 });
    app.handle_key(Key::Enter, false);
    app.update();
    let enter_ok = matches!(app.screen, Screen::Setup { step: 0, .. });
    // Other keys must not move the setup wizard to the next step. Only Enter continues.
    app.handle_key(Key::Up, false);
    app.handle_key(Key::A, false);
    let no_skip_ok = matches!(app.screen, Screen::Setup { step: 0, .. });
    app.stop_to_chooser(0);
    let mut chooser_ok = down_ok && up_ok && enter_ok;
    for m in Mode::ALL {
        let _ = m;
    }
    let mut fails = 0;
    let mut report = |name: String, ok: bool| {
        println!("{} {}", if ok { "PASS" } else { "FAIL" }, name);
        if !ok {
            fails += 1;
        }
    };
    report("chooser: Up, Down, Enter and PageDown work".to_string(), chooser_ok);
    report("setup: other keys do not skip a setup step".to_string(), no_skip_ok);
    // Account form: Up and Down move between the 3 fields and the 2 buttons. Left and Right do not switch buttons.
    {
        let st = setup_steps(Mode::ThreeDs);
        let form_step = st.iter().position(|x| *x == SetupStep::AccountForm).unwrap_or(0);
        app.screen = Screen::Setup { step: form_step, lang: 0, region: 0, aspect: 0, name: "Alex".into(), account_id: "alex".into(), acct: 1, email: String::new(), pass: String::new(), user: String::new(), amode: 1, afield: 0, abusy: false, pin: String::new(), pin2: String::new(), net: 2, err: String::new() };
        let focus = |a: &App| match &a.screen { Screen::Setup { afield, .. } => *afield, _ => 99 };
        app.handle_key(Key::Down, false);
        let f1 = focus(&app);
        app.handle_key(Key::Down, false);
        app.handle_key(Key::Down, false);
        let f3 = focus(&app);
        app.handle_key(Key::Down, false);
        let f4 = focus(&app);
        app.handle_key(Key::Up, false);
        let f3b = focus(&app);
        app.handle_key(Key::Left, false);
        let f3c = focus(&app);
        report("account form: Up and Down move through fields and buttons, Left does not switch buttons".to_string(), f1 == 1 && f3 == 3 && f4 == 4 && f3b == 3 && f3c == 3);
        app.stop_to_chooser(0);
    }
    chooser_ok = true;
    let _ = chooser_ok;

    for m in Mode::ALL {
        let tag = m.id().to_string();
        app.start_mode(m);
        // The flowtest runs in a temp data folder, so load the real asset playlists from the project folder.
        let (h, e, s, st) = crate::sfx::build_playlists(Path::new("."), m);
        app.home_tracks = h;
        app.eshop_tracks = e;
        app.setup_tracks = s;
        app.settings_tracks = st;
        app.account_tracks = crate::sfx::account_tracks(&app.home_tracks, m);
        app.music_ctx = 0;
        app.music_phase = 255;
        app.update();
        let pl_first = app.audio.playlist.first().and_then(|p| p.file_name()).map(|f| f.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
        // PS1 has no music files yet: its playlists stay empty.
        let no_music = m == Mode::Ps1;
        let pl_setup = if no_music {
            app.setup_tracks.is_empty() && app.audio.playlist.is_empty()
        } else if m == Mode::ThreeDs {
            app.audio.playlist.len() == 1 && pl_first.contains("initial setup")
        } else {
            app.audio.playlist.len() == app.setup_tracks.len() && !app.setup_tracks.is_empty()
        };
        report(format!("{}: fresh mode opens setup wizard", tag), matches!(app.screen, Screen::Setup { step: 0, .. }));

        // 3DS setup music changes as you go through the steps.
        if m == Mode::ThreeDs {
            let stp = setup_steps(m);
            let set_step = |app: &mut App, want: SetupStep, acct: u8| {
                if let Screen::Setup { step, acct: a, .. } = &mut app.screen {
                    *step = stp.iter().position(|x| *x == want).unwrap_or(0);
                    *a = acct;
                }
                app.update();
            };
            let pname = |app: &App| app.audio.playlist.first().and_then(|p| p.file_name()).map(|f| f.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
            let phase_ok = pl_setup;
            set_step(&mut app, SetupStep::AccountId, 1);
            let a1 = pname(&app);
            set_step(&mut app, SetupStep::AccountType, 1);
            let a2 = pname(&app);
            set_step(&mut app, SetupStep::AccountForm, 1);
            let a3 = pname(&app);
            set_step(&mut app, SetupStep::Pin, 1);
            let a4 = pname(&app);
            set_step(&mut app, SetupStep::Complete, 1);
            let a5 = pname(&app);
            report(
                format!("{}: setup music changes per step (Initial Setup, NNID Setup Phase 1-3, Account Created)", tag),
                phase_ok && a1.contains("setup phase 1") && a2.contains("setup phase 1") && a3.contains("setup phase 2") && a4.contains("setup phase 3") && a5.contains("account created"),
            );
            set_step(&mut app, SetupStep::Welcome, 0);
            let back = pname(&app);
            report(format!("{}: setup music goes back to Initial Setup on the first steps", tag), back.contains("initial setup"));
        }

        // Walk through the whole setup wizard with key presses (like a user would).
        let mut typed_name = false;
        let mut guard = 0;
        loop {
            guard += 1;
            if guard > 120 {
                break;
            }
            let (cur, net) = match &app.screen {
                Screen::Setup { step, net, .. } => {
                    let st = setup_steps(m);
                    (st[(*step).min(st.len() - 1)], *net)
                }
                _ => break,
            };
            match cur {
                SetupStep::Language | SetupStep::Region | SetupStep::Aspect => {
                    app.handle_key(Key::Right, false);
                    app.update();
                    app.handle_key(Key::Enter, false);
                    app.update();
                }
                SetupStep::Internet => {
                    if net == 1 {
                        std::thread::sleep(Duration::from_millis(60));
                        app.update();
                    } else {
                        app.handle_key(Key::Enter, false);
                        app.update();
                    }
                }
                SetupStep::ProfileName => {
                    if !typed_name {
                        for ch in "Alex".chars() {
                            if let Some(k) = key_for(ch) {
                                app.handle_key(k, ch.is_ascii_uppercase());
                            }
                        }
                        typed_name = true;
                    }
                    app.handle_key(Key::Enter, false);
                    app.update();
                }
                SetupStep::AccountId => {
                    for ch in "alex".chars() {
                        if let Some(k) = key_for(ch) {
                            app.handle_key(k, false);
                        }
                    }
                    app.handle_key(Key::Enter, false);
                    app.update();
                }
                SetupStep::Pin => {
                    for ch in "1234".chars() {
                        if let Some(k) = key_for(ch) {
                            app.handle_key(k, false);
                        }
                    }
                    app.handle_key(Key::Enter, false);
                    app.update();
                }
                SetupStep::PinConfirm => {
                    for ch in "1234".chars() {
                        if let Some(k) = key_for(ch) {
                            app.handle_key(k, false);
                        }
                    }
                    app.handle_key(Key::Enter, false);
                    app.update();
                }
                _ => {
                    app.handle_key(Key::Enter, false);
                    app.update();
                }
            }
        }
        let md = app.data.clone().unwrap_or_default();
        report(
            format!("{}: setup finished and saved (with PIN and first achievement)", tag),
            md.settings.setup_done && md.profiles.len() == 1 && md.profiles[0].name == "Alex" && md.profiles[0].account_id == "alex" && md.profiles[0].pin == "1234" && md.profiles[0].achievements.iter().any(|a| a == "setup") && md.current_profile == "p1",
        );
        let loaded = ModeData::load(m, &root);
        report(
            format!("{}: setup and profile on disk", tag),
            loaded.settings.setup_done && loaded.profiles.len() == 1 && loaded.settings.language == "Español",
        );
        report(format!("{}: lands on HOME menu", tag), matches!(app.screen, Screen::Home { .. }));
        report(format!("{}: setup uses the setup music playlist, then home music starts", tag), pl_setup && app.music_ctx == 1);

        // Music playlists: home playlist has every track, eShop screens switch to the eShop soundtrack.
        app.update();
        let pl_home = if no_music { app.home_tracks.is_empty() && app.audio.playlist.is_empty() } else { app.audio.playlist.len() == app.home_tracks.len() && !app.home_tracks.is_empty() };
        let saved_screen = std::mem::replace(&mut app.screen, Screen::Shop { sel: 0 });
        app.update();
        let pl_shop = if no_music { app.eshop_tracks.is_empty() && app.audio.playlist.is_empty() } else { app.audio.playlist.len() == app.eshop_tracks.len() && !app.eshop_tracks.is_empty() };
        let skipped = app.audio.next_track(1);
        app.screen = saved_screen;
        app.update();
        let pl_back = if no_music { app.home_tracks.is_empty() && app.audio.playlist.is_empty() } else { app.audio.playlist.len() == app.home_tracks.len() };
        let skip_ok = if no_music { skipped == "No music tracks." } else { !skipped.is_empty() && skipped != "No music tracks." };
        report(
            format!("{}: music playlists cover all tracks ({} home + {} eShop), switch in eShop, skip works", tag, app.home_tracks.len(), app.eshop_tracks.len()),
            pl_home && pl_shop && pl_back && skip_ok,
        );

        // cwinsole Games: the eShop installs a free game into the library and the home menu.
        {
            let exe_name = if m == Mode::ThreeDs { "cwinsole-kart.exe" } else { "cwinsole-mushroom.exe" };
            let proj_exe = Path::new("games").join(exe_name);
            let list = app.free_games();
            let mut g = list[0].clone();
            // Use the local games folder copy (no network in the test).
            g.url = String::new();
            g.local = Some(proj_exe.clone());
            app.screen = Screen::FreeShop { sel: 0 };
            app.start_free_install(&g);
            let gid = format!("free-{}", g.id);
            let mut installed_ok = false;
            for _ in 0..300 {
                std::thread::sleep(Duration::from_millis(10));
                app.update();
                if app.data.as_ref().map(|d| d.library.iter().any(|x| x.id == gid && x.installed)).unwrap_or(false) {
                    installed_ok = true;
                    break;
                }
            }
            let dest_ok = app
                .mode
                .map(|mm| mm.downloads_dir(&root).join(&g.file).is_file())
                .unwrap_or(false);
            let on_home = app.home_items().iter().any(|x| x.title == g.title);
            report(
                format!("{}: eShop downloads {} and it shows on the home menu", tag, g.title),
                installed_ok && dest_ok && on_home,
            );
            app.screen = Screen::Home { sel: 0 };
            app.update();
        }

        // Plugins setting: off by default, toggles on and off.
        let plug_before = app.cfg.plugins_enabled;
        app.setting_adjust(crate::SettingAct::TogglePlugins, 1);
        let plug_on = app.cfg.plugins_enabled;
        app.setting_adjust(crate::SettingAct::TogglePlugins, 1);
        let plug_off = !app.cfg.plugins_enabled;
        report(format!("{}: Plugins setting toggles on and off", tag), !plug_before && plug_on && plug_off);

        fn wii_start(app: &mut App) -> bool {
            // On the Wii a channel shows the Start / Cancel screen with banner music first.
            if app.mode == Some(Mode::Wii) && matches!(app.screen, Screen::ChannelLaunch { .. }) {
                let banner = !app.channel_track.is_empty();
                app.handle_key(Key::Enter, false);
                app.update();
                return banner;
            }
            true
        }
        fn home_press(app: &mut App, rights: usize) {
            app.stop_to_chooser(0);
            app.start_mode(app.mode.unwrap_or(Mode::ThreeDs));
            app.handle_key(Key::Enter, false); // profile prompt off path: not used
        }
        let _ = home_press;

        // User Profiles app: create a second profile "Sam".
        for _ in 0..3 {
            app.handle_key(Key::Right, false);
        }
        app.handle_key(Key::Enter, false);
        app.update();
        let wii_banner_ok = wii_start(&mut app);
        report(format!("{}: User Profiles opens", tag), matches!(app.screen, Screen::Profiles { .. }));
        if app.mode == Some(Mode::Wii) {
            report(format!("{}: Wii channel shows Start/Cancel with banner music", tag), wii_banner_ok);
        }
        app.handle_key(Key::Down, false);
        app.handle_key(Key::Down, false);
        app.handle_key(Key::Enter, false);
        app.update();
        report(format!("{}: create profile form opens", tag), matches!(app.screen, Screen::ProfileEdit { is_new: true, .. }));
        for ch in "Sam".chars() {
            if let Some(k) = key_for(ch) {
                app.handle_key(k, ch.is_ascii_uppercase());
            }
        }
        app.handle_key(Key::Down, false);
        for ch in "sam".chars() {
            if let Some(k) = key_for(ch) {
                app.handle_key(k, false);
            }
        }
        for _ in 0..7 {
            app.handle_key(Key::Down, false);
        }
        app.handle_key(Key::Enter, false);
        app.update();
        let md = app.data.clone().unwrap_or_default();
        report(
            format!("{}: second profile created and selected", tag),
            md.profiles.len() == 2 && md.profiles[1].name == "Sam" && md.profiles[1].account_id == "sam" && md.current_profile == md.profiles[1].id,
        );

        // Delete profile "Sam".
        for _ in 0..3 {
            app.handle_key(Key::Down, false);
        }
        app.handle_key(Key::Enter, false);
        app.update();
        app.handle_key(Key::Down, false);
        app.handle_key(Key::Enter, false);
        app.update();
        let confirm_shown = matches!(app.screen, Screen::Confirm { .. });
        app.handle_key(Key::Left, false);
        app.handle_key(Key::Enter, false);
        app.update();
        let md = app.data.clone().unwrap_or_default();
        report(
            format!("{}: delete profile (confirm shown and profile removed)", tag),
            confirm_shown && md.profiles.len() == 1 && md.profiles[0].name == "Alex" && md.current_profile == md.profiles[0].id,
        );
        app.handle_key(Key::Backspace, false);
        app.update();

        // Settings opens to categories. Settings tile is app 9 on the home grid.
        home_goto(&mut app, 9);
        app.handle_key(Key::Enter, false);
        app.update();
        wii_start(&mut app);
        report(format!("{}: settings opens to categories", tag), matches!(app.screen, Screen::Settings { cat: 0, .. }));
        app.update();
        let set_ok = if no_music { app.music_ctx == 5 && app.audio.playlist.is_empty() } else { app.music_ctx == 5 && app.audio.playlist.len() == app.settings_tracks.len() && !app.settings_tracks.is_empty() };
        report(format!("{}: settings plays the settings music playlist", tag), set_ok);
        // Category 2 = Profile and Network ID (Down once, Enter). Item 2 = Ask for a profile at start (Down once, Enter).
        app.handle_key(Key::Down, false);
        app.handle_key(Key::Enter, false);
        app.update();
        let in_network = matches!(app.screen, Screen::Settings { cat: 2, .. });
        app.handle_key(Key::Down, false);
        app.handle_key(Key::Enter, false);
        app.update();
        let md = app.data.clone().unwrap_or_default();
        report(format!("{}: ask-for-profile setting toggles", tag), in_network && !md.settings.user_select_on_boot && matches!(app.screen, Screen::Settings { cat: 2, .. }));
        // cwinsole Network account opens the Network ID settings screen with its own music.
        app.handle_key(Key::Down, false);
        app.handle_key(Key::Enter, false);
        app.update();
        let acc_open = matches!(app.screen, Screen::AccountSettings { .. });
        let acc_music = app.music_ctx == 6 && {
            let want = if app.account_tracks.is_empty() { &app.settings_tracks } else { &app.account_tracks };
            app.audio.playlist == *want && !want.is_empty()
        };
        let acc_name = app.audio.playlist.first().and_then(|p| p.file_name()).map(|f| f.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
        let acc_music_ok = if m == Mode::Ps1 {
            acc_open && app.music_ctx == 6 && app.audio.playlist.is_empty()
        } else if m == Mode::ThreeDs {
            acc_music && acc_name.contains("account settings")
        } else {
            acc_music
        };
        report(format!("{}: Network ID settings opens and plays the ID settings music", tag), acc_open && acc_music_ok);
        app.handle_key(Key::Backspace, false);
        app.handle_key(Key::Backspace, false);
        app.handle_key(Key::Backspace, false);
        app.update();

        // Plugins: warning dialog, OK enables plugins.
        home_goto(&mut app, 9);
        app.handle_key(Key::Enter, false);
        app.update();
        wii_start(&mut app);
        // Category 6 = Advanced: Down 5 times, Enter. Plugins is item 4 on that list (Down 3, Enter).
        for _ in 0..5 {
            app.handle_key(Key::Down, false);
        }
        app.handle_key(Key::Enter, false);
        app.update();
        for _ in 0..3 {
            app.handle_key(Key::Down, false);
        }
        app.handle_key(Key::Enter, false);
        app.update();
        let warn_shown = matches!(app.screen, Screen::Confirm { .. }) && !app.cfg.plugins_enabled;
        app.handle_key(Key::Left, false);
        app.handle_key(Key::Enter, false);
        app.update();
        let enabled_after_ok = app.cfg.plugins_enabled;
        if enabled_after_ok {
            app.setting_adjust(crate::SettingAct::TogglePlugins, 1);
        }
        report(format!("{}: plugin warning shown and OK enables plugins", tag), warn_shown && enabled_after_ok && !app.cfg.plugins_enabled);
        app.handle_key(Key::Backspace, false);
        app.handle_key(Key::Backspace, false);
        app.update();

        // Internet and Weather category opens the Windows adapter screen.
        home_goto(&mut app, 9);
        app.handle_key(Key::Enter, false);
        app.update();
        wii_start(&mut app);
        app.handle_key(Key::Down, false);
        app.handle_key(Key::Down, false);
        app.handle_key(Key::Enter, false);
        app.update();
        let in_inet = matches!(app.screen, Screen::Settings { cat: 3, .. });
        app.handle_key(Key::Enter, false);
        app.update();
        let inet_screen = matches!(app.screen, Screen::InternetSettings { .. });
        let adapter_count = if let Screen::InternetSettings { adapters, .. } = &app.screen { adapters.len() } else { 0 };
        report(format!("{}: Internet Settings opens with {} Windows adapters", tag, adapter_count), in_inet && inet_screen && adapter_count > 0);
        app.handle_key(Key::Backspace, false);
        app.handle_key(Key::Backspace, false);
        app.handle_key(Key::Backspace, false);
        app.update();

        // Notifications (app 5): clear all messages.
        let notif_pos = app.home_items().iter().position(|it| it.app == HomeApp::Notifications).unwrap_or(5);
        home_goto(&mut app, notif_pos);
        app.handle_key(Key::Enter, false);
        app.update();
        wii_start(&mut app);
        report(format!("{}: notifications opens", tag), matches!(app.screen, Screen::Notifications { .. }));
        let n = app.data.as_ref().map(|d| d.notifications.len()).unwrap_or(0);
        for _ in 0..n {
            app.handle_key(Key::Down, false);
        }
        app.handle_key(Key::Enter, false);
        app.update();
        let confirm_shown = matches!(app.screen, Screen::Confirm { .. });
        app.handle_key(Key::Left, false);
        app.handle_key(Key::Enter, false);
        app.update();
        let md = app.data.clone().unwrap_or_default();
        report(format!("{}: clear messages (confirm shown and list empty)", tag), confirm_shown && md.notifications.is_empty());
        app.handle_key(Key::Backspace, false);
        app.update();
        app.screen = Screen::Home { sel: 0 };

        // Start mode again with two profiles and profile selection on: ask "who is using this console?"
        if let Some(d) = &mut app.data {
            d.profiles.push(Profile { id: "p9".into(), name: "Second".into(), account_id: "second".into(), color: 2, ..Default::default() });
            d.settings.user_select_on_boot = true;
        }
        app.save_mode();
        app.stop_to_chooser(crate::mode_pos(m));
        app.start_mode(m);
        let asked = matches!(app.screen, Screen::Profiles { .. });
        if asked {
            app.handle_key(Key::Down, false);
            app.handle_key(Key::Enter, false);
            app.update();
        }
        let md = app.data.clone().unwrap_or_default();
        report(
            format!("{}: profile select at start works", tag),
            asked && md.current_profile == "p9" && matches!(app.screen, Screen::Home { .. }),
        );

        // YouTube app: open from home, search screen, favorite toggle, favorites list and back.
        app.screen = Screen::Home { sel: 0 };
        let yt_pos = app.home_items().iter().position(|it| it.title == "YouTube").unwrap_or(0);
        app.screen = Screen::Home { sel: yt_pos };
        app.handle_key(Key::Enter, false);
        app.update();
        if matches!(app.screen, Screen::ChannelLaunch { .. }) {
            app.handle_key(Key::Enter, false);
        }
        app.update();
        let yt_home = matches!(app.screen, Screen::YtHome { .. });
        app.handle_key(Key::Enter, false);
        app.update();
        let yt_search_open = matches!(app.screen, Screen::YtSearch { .. });
        app.screen = Screen::YtSearch {
            query: "test".into(),
            items: vec![crate::youtube::YtVideo {
                id: "yt-test-1".into(),
                title: "Test Video".into(),
                channel: "Test Channel".into(),
                duration: 125,
                views: 15200,
                url: "https://www.youtube.com/watch?v=yt-test-1".into(),
                description: String::new(),
            }],
            sel: 0,
            focus: 1,
            loading: false,
            error: String::new(),
        };
        app.handle_key(Key::F, false);
        let fav_added = app.yt_store.is_favorite("yt-test-1") && app.yt_store.favorites.len() == 1;
        app.handle_key(Key::Escape, false);
        let back_to_yt_home = matches!(app.screen, Screen::YtHome { .. });
        app.screen = Screen::YtList { kind: 0, sel: 0, msg: String::new() };
        app.handle_key(Key::F, false);
        let fav_removed = !app.yt_store.is_favorite("yt-test-1") && app.yt_store.favorites.is_empty();
        app.handle_key(Key::Backspace, false);
        let list_back = matches!(app.screen, Screen::YtHome { .. });
        report(
            format!("{}: YouTube app opens, searches, keeps favorites and goes back", tag),
            yt_home && yt_search_open && fav_added && back_to_yt_home && fav_removed && list_back,
        );
        app.stop_to_chooser(0);
    }
    let _ = fs::remove_dir_all(&root);
    if fails == 0 {
        println!("ALL FLOWTESTS PASSED");
        0
    } else {
        println!("FLOWTEST FAILURES: {}", fails);
        1
    }
}
