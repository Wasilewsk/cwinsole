# cwinsole

cwinsole turns a Windows PC into a console-like launcher. It has four modes: Nintendo 3DS, Nintendo Wii, Nintendo Wii U, and Sony PlayStation. Each mode has its own data folder, its own look, its own sounds, and its own library.

This is a fan project. It does not emulate games and does not use Nintendo accounts. Games come from Steam, Epic Games (via Legendary), itch.io, or manual add.

## Build and run

```
cargo build --release
.\target\release\cwinsole.exe
```

You can start the exe from the project folder or directly from `target\release` (for example by double-clicking it). The app finds the project folder by itself and uses `assets/`, `lib/` and `data/` from there.

## Controls

The window is drawn by the app, not by Windows controls.

- Arrow keys: move
- Enter: open / confirm / save
- Backspace or Escape: back
- Type letters and numbers in search boxes, forms, and the Mii name
- R: refresh (Weather screen), refresh downloads, or retry the Internet test in the setup wizard
- Page Down / Page Up: next or previous music track (the app speaks the track name)
- Ctrl+Q: quit the app

Controllers:

- Xbox-style controllers use XInput. Other gamepads (for example a Logitech Dual Action, a DirectInput pad) use the Windows joystick API. Both work at the same time.
- D-pad or left stick: move
- A (button 2 on a DirectInput pad) or Start (button 10): open / confirm / save
- B (button 3) or Select/Back (button 9): back
- X (button 1): refresh or retry the Internet test
- Y (button 4): Escape
- LB / RB (buttons 5 and 6; LT/RT are buttons 7 and 8): previous or next music track

Run `cargo run -- --padtest 20` to print which buttons and sticks your controller reports. Press buttons during those 20 seconds to see their numbers.

The app speaks through the NVDA controller client. It loads `lib/nvdaControllerClient64.dll` from the project folder first, then looks near the exe and in the NVDA program folder. You can also set the DLL path in Settings. If speech or sound cannot start, the app shows a warning at the bottom of the window and prints it in the console.

## Mode chooser

At start you choose a mode: Nintendo 3DS, Nintendo Wii, Nintendo Wii U, or Sony PlayStation. The chooser also has "Reset data" to reset one mode or all data.

## What each mode has

All four modes keep the full set of functions, with their own look and sounds. The look follows the real console menus:

- Nintendo 3DS HOME Menu: light grey patterned background, two screens. Top screen has the status bar (blue Internet pill, profile, date and time, battery) and small app icons. Bottom screen has the applet strip, big software tiles with corner brackets on the selected tile, and L / R page corners.
- Nintendo Wii Menu: pale grey-blue background, round Wii logo, 4 by 3 channel grid, left and right page arrows, page dots, and the bottom bar with the round Wii button and the Message Board envelope. Clock and date are at top right.
- Wii U Menu: dark blue background with diagonal lines, current user icon and cwinsole ID top left, clock and date top right, 5 by 3 tile grid with a light frame on the selected tile, and an information panel at the bottom.
- PlayStation Menu: dark grey-blue background, profile and clock at top, 4 by 2 tile grid with a blue frame on the selected tile, and the selected app description at the bottom. Its setup is like the 3DS setup (language, country, date and time, Internet, profile, cwinsole ID, cwinsole Account with the same sign in / create account form, PIN). Apps are named for PlayStation: PlayStation Store, Character Maker, Profiles, Console Settings.

Apps on the home menu:

- eShop / Wii Shop Channel
- Weather / Forecast Channel
- Mii Maker / Mii Channel
- User Profiles / Users: local account system (see below)
- Activity Log / Today: launch counts and last play time per game
- Notifications / Messages: message list with "Clear messages"
- Downloads
- System Settings / Wii Options
- Your games

### Setup wizards

The first time you enter a mode, the console setup wizard starts. It looks and sounds like the real setup for that console:

- 3DS: Welcome, Language, Country or region, Date and time, Internet connection test, Profile name, cwinsole ID, cwinsole Account (local or email sign in), Email, Password, PIN, Confirm PIN, Complete.
- Wii: Welcome, Health and Safety, Wrist Strap, Language, TV aspect ratio, Date and time, Internet connection test, Profile name, cwinsole ID, cwinsole Account, Email, Password, PIN, Confirm PIN, Complete.
- Wii U: Welcome, Language, Country, Date and time, TV aspect ratio, Internet connection test, Profile name, cwinsole ID, cwinsole Account, Email, Password, PIN, Confirm PIN, Complete.

The cwinsole Account step is "Local profile only" by default. Choose "Create or sign in to cwinsole Network" with Left and Right to make a cwinsole Network account during setup. That step shows the same sign in / create account form as the account screen: Email, Password and User name fields, then two buttons, "Sign in" and "Create account". Up and Down move between the fields and the buttons. Enter on a field moves to the next one; Enter on a button sends it. You can type in the fields at once. When you stay local, the account form is skipped.

During the profile steps you type a name, a cwinsole ID, and a 4 digit PIN. To skip the PIN, leave it empty and press Enter twice. The PIN is saved with your profile; NVDA never reads the digits aloud.

During the Internet step, press Enter to test the connection. If the test fails, press R to try again or Enter to continue without Internet. You can run the console setup again from Settings > Run console setup again.

### Local account system (cwinsole ID)

There is no Nintendo account or Nintendo Network ID. Each mode has its own local profiles in `data/<mode>/data.json`:

- A profile has a name, a cwinsole ID (local handle, letters and numbers), avatar color, and Mii face settings.
- Create, switch, edit, and delete profiles in the User Profiles / Users app, or in Settings > Current profile.
- Setup creates the first profile. More profiles can be added later.
- When more than one profile exists and "Ask for a profile at start" is on, the console asks "Who is using this console?" when you enter the mode.
- The current profile shows on the home menu (top bar on 3DS, top left on Wii U, header of every app screen).

### eShop

The eShop has its own first-run setup. It asks four questions.
  1. Do you have Steam installed?
  2. Do you want to use Epic Games through Legendary?
  3. Do you want to search itch.io games?
  4. Do you want to add games manually?
- Weather: Open-Meteo works with no key. To use OpenWeatherMap, set the provider to `openweathermap` and type your own API key in Settings.
- Mii Maker: make a character with name, skin, hair, eye color, and shirt color. Enter on "Save picture" writes a PNG to `data/<mode>/miis/`. "Send picture to a friend" exports it to `data/<mode>/exports/` and opens the folder.
- Settings: music, sound effects, volume, theme accent, player name, weather city and key, itch.io API key, eShop sources, game banners, setup, reset, mode change, advanced paths, plugins, exit.
- Downloads: shows progress for each download in the window.

## Games and downloads

- Steam: search uses the public Steam store search. Install asks Steam to install the game (`steam://install/<appid>`). Progress is read from `appmanifest_<appid>.acf` in the Steam library folders.
- Epic Games: search uses the public Epic Games store search. Install runs `legendary install <name> --yes`. You need Legendary installed and logged in (`legendary auth`).
- itch.io: search reads the itch.io search page. Games are added to your library with their cover as banner. With an itch.io API key in Settings, the app can download free game uploads and show progress. Without a key it opens the game page in your browser.
- Manual add: type a title, a program path, and an optional banner image path.
- Popular free games: a short list of common free Steam games (Counter-Strike 2, Dota 2, Apex Legends, and others).
- cwinsole Games: free games made for cwinsole, listed at the top of the eShop. Enter downloads the game from GitHub (`https://github.com/cwinsole/cwinsole/releases/latest/download/<exe>`) into `data/<mode>/downloads/`, adds it to the library, and shows it on the home menu. If GitHub cannot be reached (for example before the release is published), the app uses the local copy in `games/`. Enter on an installed game launches it.

### cwinsole games

- **Turbo Kart: Mushroom Rally** (`games/cwinsole-kart.exe`): a 3 lap kart race against three rivals. Left/Right steer, Space or Enter uses the item (mushroom boost, banana, green shell), R restarts, Escape quits. NVDA reads laps, item boxes, position changes, sharp turns and results; sounds play for items, boosts, hits, off-road and the finish.
- **Mushroom Quest** (`games/cwinsole-mushroom.exe`): a side-scrolling platform game. Left/Right run, Space, Up or W jump, R restarts, Escape quits. Collect 12 golden mushrooms, stomp on Grumps, avoid pits; you have 3 hearts. NVDA reads each mushroom, stomp, hurt, pit warnings and the level clear; sounds play for jumps, collects, hits and fanfares.

Both games need no install; they are single exe files with the sounds built in.

## Wii channel screen

On the Wii, Enter on a channel or game does not open it at once. It shows a channel screen with the channel name, description, and Start and Cancel buttons, like the real Wii. While that screen is shown, the channel banner music plays (for example the Mii Channel banner music for Users, the Forecast Channel banner music for Forecast Channel, and so on from `assets/wii/software-music`). Left and Right choose Start or Cancel, Enter confirms, Backspace cancels and returns to the grid.

## Developer SDK

The `sdk/` folder has a guide and templates for making your own accessible games and channels: `sdk/README.md`, a minimal minifb + rodio + NVDA game template in `sdk/template/`, a channel guide in `sdk/channel/`, and `sdk/achievements.md`. Plugin games and channels show up in the eShop and on the Wii channel grid after install.

Change a game's banner in Settings > Change game banners, or let the app download the cover image.

## Settings categories

Settings (System Settings / Wii Options) is a list of categories. Enter opens a category, Backspace goes back.

1. Console and sound: music, sound effects, volume, theme accent, language, country or region, screen aspect, date and time (Windows time).
2. Profile and Network ID: current profile, ask for a profile at start, cwinsole Network account (sign in or sign out), cloud server URL, friends.
3. Internet and Weather: Internet Settings (Windows adapters on or off), Test Internet connection, weather city, provider, API key.
4. eShop and downloads: itch.io key, eShop sources, game banners, run eShop setup again.
5. System: run console setup again, reset mode, reset all, change mode, exit.
6. Advanced: Steam folder, Legendary path, NVDA DLL, plugins.

The home screen starts with the console's own menu music: the 3DS "Home Menu - Main Theme", the Wii Menu music, or the Wii U Menu music. The other tracks stay in the playlist (PgUp and PgDn change track).

The PlayStation mode uses real PlayStation BIOS sounds from the SCPH-1001 BIOS (the first retail NTSC-U PlayStation BIOS). They live in `assets/ps1/sfx` and are also built into the exe. The start sound is a recording of the full PlayStation 1 boot from QuickSounds.com: the Sony Computer Entertainment sound, the PlayStation whoosh and the chime tune. The short chimes, the whoosh and the low BIOS rumble play for moving, choosing, going back and opening apps. The PlayStation BIOS has no menu music, so the music playlists stay empty for now. Music files can be added later in `assets/ps1/soundtrack` (names with "store" or "shop" are used for PlayStation Store, "boot" or "startup" for setup, "setting" for Console Settings).

While a settings screen is open, the console's own settings music plays: the 3DS System Settings tracks (starting with System Settings - Main Theme, then Banner, DS Profile Settings, Internet Settings), the Wii settings music, or the Wii U settings tracks.

Internet Settings lists your real Windows network adapters (Wi-Fi, Ethernet and others). Enter turns the selected adapter on or off. Windows asks for administrator rights for this change, so start cwinsole as administrator if Windows refuses it. You can also test the Internet connection and open Windows network settings from this screen. Backspace goes back to the settings category.

The 3DS setup uses the real "System - Initial Setup" music for the first steps. The music then changes as you go through the steps: the cwinsole ID and account type steps play Nintendo Network ID Settings - Setup Phase 1, the email step plays Setup Phase 2, the password step plays Setup Phase 3, and the Complete step plays Jingle Account Created when you signed in with email. Pressing Back goes back to the earlier music.

## Network ID settings

Settings > Profile and Network ID > cwinsole Network account opens the Network ID settings screen. On the 3DS it plays the Nintendo Network ID Settings music (Account Settings first). From there you can see your account details, change your user name, change your password (type the current password, a comma, then the new password), sign out, or delete your account. Deleting your account removes your cloud profile, achievements, friend code and friends from the cloud server. Backspace goes back to Settings.

## Cloud server (Cloudflare Workers)

The `worker/` folder has a Cloudflare Worker that gives cwinsole a small online service: cwinsole Network accounts (email and password), achievements on profiles, friends with friend codes, and a global chat with a profanity filter. It is deployed at `https://cwinsole-api.wasilewsk.workers.dev`, and the app uses that URL by default (it is the value of `DEFAULT_CLOUD_URL` in `src/config.rs`).

If the server URL in your `data/config.json` is empty, cwinsole fills in the default URL. Settings > Profile and Network ID > Cloud server URL still lets you change it for testing; leaving it empty puts the default URL back.

The Worker uses Workers KV (namespace id in `worker/wrangler.toml`). To deploy your own copy:

1. `npm install -g wrangler`
2. `wrangler login`
3. `wrangler kv namespace create KV` and paste the id into `worker/wrangler.toml`
4. `cd worker` then `wrangler deploy`
5. To use your own copy in the app, open Settings > Profile and Network ID > Cloud server URL and type your Worker URL.

See `worker/README.md` for the API. For local tests run `node worker/test.mjs`. `wrangler dev` runs the Worker locally.

In the app: Settings > Profile and Network ID > cwinsole Network account signs in (or creates an account). When signed in, achievements unlock on your profile and go to your cloud profile, friends work, and you can send messages in the chat channel. Reading the chat works without an account.

## Online games and voice calls

Friends need a cwinsole Network account and must add each other by friend code.

- Online Games: open Friends, choose a friend, press O. Pick Tic Tac Toe or Connect Four with Left and Right, then press Enter to make a room and invite that friend. Press Enter on a friend to make the room. The room code shows on screen; your friend sees the invitation at the top of Online Games and presses Enter to join. Arrow keys move your mark, Enter places it. You are X (host) or O (guest). Press Enter after the game ends, or Escape, to close the room. Press R in Online Games to refresh invitations.
- Voice calls: in Friends, choose a friend and press V. The friend hears the call and presses Y to answer or N to decline. Talk near your microphone; press Escape to hang up. Audio goes through the cwinsole Network server in short 8 kHz chunks (it is a simple voice stream, not a phone line). The server API has `/rooms`, `/rooms/join`, `/rooms/move`, `/rooms/leave`, `/online/invites` and `/voice/call`, `/voice/incoming`, `/voice/answer`, `/voice/audio`, `/voice/poll`, `/voice/hangup`.

## Friends, chat and achievements

- Friends: the Friends app on the home menu, or Profiles > Friends, or Settings > Profile and Network ID > Friends. Press A to add a friend with a friend code, Enter to remove, R to refresh. The list shows each friend's achievements.
- Chat channels: "Everyone Chat" (3DS, Wii U) or "Wii Chat" (Wii). Messages are filtered on the server: bad words are masked and keep their first and last letter, for example "fuck" becomes "f**k". Type a message and press Enter to send, R refreshes, Backspace deletes or goes home, Escape goes home.
- Achievements: shown in the profile list and spoken when unlocked, for example "Console ready" (finish setup), "First launch", "Five launches", "Three games", "First download".

## YouTube

The home menu has a YouTube app (red play button) in all three modes. It uses `yt-dlp` to search YouTube and get videos, and `ffplay` from FFmpeg to show the video in its own window. Both are found automatically on the PATH (this PC has them from Scoop). You can set another `yt-dlp` path in Settings > Advanced > yt-dlp path.

The download uses a temporary file named `<id>.part.mp4`, so the finished MP4 is renamed to `data/videos/<id>.mp4` and plays at once. (Before 0.3.0 the temporary name did not match the file that yt-dlp made, so every video failed to save.)

- Search YouTube: type words, press Enter, then press Down to the results.
- Enter on a video downloads it to `data/videos/<id>.mp4` (up to 720p, MP4) and plays it in an ffplay window. The console music pauses while the video plays and comes back when you close the video window. Press Enter on the same video again to play it at once from `data/videos`.
- F adds or removes the selected video from Favorites. R searches again.
- Favorites and History (last 50 videos) are saved in `data/youtube.json` and shared by all modes. In History, F adds or removes a favorite and Delete removes the entry. In Favorites, F removes it.
- Backspace or Escape goes back.

If `yt-dlp` or FFmpeg is missing, install them for example with `scoop install yt-dlp ffmpeg`.

## Sound and speech when the exe runs on its own

`cwinsole.exe` has the NVDA controller DLL and real console sound effects built in for each mode. So the GitHub release exe, or `target\release\cwinsole.exe`, still speaks through NVDA and plays the 3DS, Wii, Wii U or PlayStation menu sounds when it runs without the project folder. The built-in sounds are copied from `assets/fallback/` (the 3DS HOME Menu sounds, Wii Menu sounds, Wii U system sounds and PlayStation BIOS sounds). They are no longer taken from the kart or mushroom games.

The music and all other console sound effects live in the `assets/` folder next to the exe. Put `cwinsole.exe` inside the cwinsole project folder (or keep the `assets` folder next to the exe) to get console music and all sounds. Without the folder, the app shows a message and uses the built-in console sounds.

To see what the app found, run:

```
.\target\release\cwinsole.exe --checkenv
```

It prints the project folder, the audio state, the NVDA DLL path, if NVDA is running, and how many music tracks were found.

## Updates

cwinsole has a software update system built on GitHub Releases (`https://github.com/Wasilewsk/cwinsole`).

- At start, the app asks GitHub for the latest release in the background. If a newer version exists, it shows a prompt to download and install it. If you are offline, the check does nothing.
- You can also check at any time: Settings > System > Check for updates (it shows the current version). When a new version exists, choose Yes to download it. cwinsole then closes, replaces its exe with the new one, and starts again.
- The update tool in `src/update.rs` reads `tag_name` and the `cwinsole.exe` asset from the latest release. The version comes from `Cargo.toml` and must match the tag (for example tag `v0.2.0` for version `0.2.0`).
- Pushing a tag like `v0.1.0` runs `.github/workflows/release.yml`. It builds `cwinsole.exe`, `cwinsole-kart.exe` and `cwinsole-mushroom.exe` and attaches them to the GitHub release. The eShop downloads the games from those release assets.

The `assets/` folder holds 3.9 GB of console soundtracks and is not in the Git repository. Keep your local `assets/` folder next to the exe. The sound files are copied from the game consoles and are not part of the source code.

## Plugins and the Plugin Store

Plugins are off by default. Turn them on in Settings > Advanced > Plugins. The app shows a warning first: enabling plugins may allow malicious code to execute on your device, so you must choose OK (Enter on OK) to continue. Press Backspace or Cancel to keep plugins off. When on, the app reads every `plugins/*.json` file and adds its games to the eShop under cwinsole Games.

The eShop now has a Plugin Store. It reads the plugin list from the cloud server (`GET /plugins`). Signed-in players can publish more with `POST /plugins`. The store starts with:

- DS Book, made by Sega: a story book reader (Left and Right turn the page, Enter reads the page).
- Dice and Coin, made by cwinsole: roll a die or flip a coin.
- Note Pad, made by cwinsole: type and save talking notes.

To install a plugin: turn plugins on first (Settings > Advanced > Plugins), open eShop > Plugin Store, choose a plugin and press Enter. The manifest goes into the `plugins` folder, then the plugin appears in eShop > cwinsole Games. Press Enter there to download its exe from the release. Source files: `src/bin/cwinsole-dsbook.rs`, `src/bin/cwinsole-dice.rs`, `src/bin/cwinsole-notepad.rs`. Plugin games then download and launch like the built-in games. Bad files are skipped.

Example `plugins/mypack.json`:

```json
{
  "name": "My Pack",
  "games": [
    {
      "id": "my-game",
      "title": "My Game",
      "description": "A short description.",
      "exe": "my-game.exe",
      "url": "https://github.com/you/my-game/releases/latest/download/my-game.exe",
      "banner": "my-game.png"
    }
  ]
}
```

`exe` and `banner` are paths relative to the JSON file. `url` is the download link; if it fails, the eShop copies the local `exe`.

## Data folders

```
data/config.json        global keys, volume, tool paths
data/3ds/               3DS settings, library, miis, banners, exports, downloads
data/wii/               Wii settings, library, miis, banners, exports, downloads
data/wiiu/              Wii U settings, library, miis, banners, exports, downloads
```

Every mode folder holds `data.json` with its settings, library, profiles, activity log, and notifications.

## Check without the window

```
.\target\release\cwinsole.exe --selftest
```

This checks config saving, Steam manifest parsing, the three store searches, the weather request, mode sounds, music playlists (home, eShop, setup), setup PIN steps, Mii PNG output, the NVDA DLL, the plugin loader, the game files, and the YouTube JSON parser, lists and tools. It does not open a window and does not speak.

```
.\target\release\cwinsole.exe --flowtest
```

This runs the app logic without a window, sound, or speech, and sends key presses like a user. It walks each mode through the setup wizard, creates and deletes a profile, toggles the profile prompt, clears messages, and checks profile selection at start.

```
.\target\release\cwinsole.exe --preview
```

This renders sample screens for all four modes to PNG files in the Windows temp folder (`cwinsole_preview`) so you can look at the layouts without opening the window.

## Music and sounds

Every music track in `assets/` plays in the app. The app does not loop one song:

- 3DS: all 637 tracks from `assets/3ds/soundtrack-v6` play as the home menu playlist.
- Wii: all 26 tracks from `assets/wii/soundtrack` and all 61 tracks from `assets/wii/software-music` play as the Wii Menu playlist.
- Wii U: all 33 tracks from `assets/wiiu/soundtrack` play as the Wii U Menu playlist.
- PlayStation: no music yet. The PlayStation BIOS has no menu music, so the home, shop and settings playlists are empty. Add tracks to `assets/ps1/soundtrack` to get home music.
- Shop screens use each console's own shop music: the 12 tracks from `assets/eshop/soundtrack` on the 3DS, the Wii Shop Channel tracks from the Wii folders on the Wii, and `BGM_WAGONU_MENU` from the Wii U soundtrack on the Wii U.

Tracks play in order, one after another, and wrap to the start after the last track. Press Page Down or Page Up to change track. The current track shows in Settings (System Settings / Wii Options) and the app speaks its name when you change it.

Each screen has its own music. The first-time setup uses the console's setup or boot music: the 3DS setup tracks (Nintendo Network ID Settings Setup Phase 1-3, Miiverse Setup), the Wii Menu startup tune, and the Wii U boot music. When setup ends, the home menu playlist starts, so the music changes. The shop screens use their own console's shop music, then the home playlist returns when you leave the shop.

Sound effects:

- 3DS: HOME Menu sounds (`SE_CTR_HOME_ICON_SCROLL` for moving, `SE_CTR_COMMON_OK` / `CANCEL` for confirm and back, `SE_CTR_HOME_BANNER_SHOW` and app banner sounds for opening apps, `SE_CTR_COMMON_NOTICE` / `ERROR`), plus Mii Maker, eShop, Activity Log and System Settings sound sets.
- Wii: Wii Menu sounds in `assets/wii/menu` (hover tick for moving, select, cancel, channel open, page next/previous, alert, warning). The old Message Board and Shop sounds are no longer used for navigation.
- PlayStation: sounds from the SCPH-1001 PlayStation BIOS in `assets/ps1/sfx` (also built into the exe from `assets/fallback/ps1`): the startup sequence, the chimes, the whoosh, and the low BIOS rumble. The start sound is the full PlayStation 1 boot recording from QuickSounds.com. The short menu sounds are made from the same BIOS chimes and rumble.

## Assets

Soundtracks and sound effects are in `assets/`. All Nintendo audio and names belong to Nintendo. Use them only in your personal fan project.
