# cwinsole SDK

This kit helps you build accessible games and channels for cwinsole.
A cwinsole game or channel is one Windows `.exe` file. cwinsole starts it from the home menu.
cwinsole does not load your code into its own process. Your exe runs on its own.

## 1. How cwinsole starts a game or channel

1. A player opens the eShop and goes to **cwinsole Games**.
2. Your game is listed there if you ship it in a plugin JSON file (see section 4) or in the built-in list.
3. On Enter, cwinsole downloads your exe from your `url` (for example a GitHub release link).
   If the download fails, cwinsole copies the local `exe` file from your plugin folder.
4. The exe goes to `data/<mode>/downloads/<file>.exe`.
   cwinsole adds the game to the library and shows a tile on the home menu.
5. On Enter on the home tile, cwinsole starts your exe with the system `open` call.
   On Wii, cwinsole first shows a channel screen with banner music, **Start** and **Cancel**.

Your exe must be a normal console Windows program (`.exe`). Keep it to one file if you can.
If you need data files, put them next to the exe or build them into the exe with `include_bytes!`.

## 2. Accessibility rules (required)

cwinsole players use a screen reader (NVDA) and the keyboard only.

- **Speak at start.** Say the game name and the controls. Example: "My Game. Left and Right to move. Enter to start. Escape to quit."
- **Speak every event.** Say what happens: pickup, hit, score, lap, win, lose. Keep it short. Do not spam speech.
- **Use NVDA.** Call `nvdaControllerClient64.dll` with `nvdaController_speakText`. Do not use a dialog box or a console window for messages.
- **Find the DLL.** Look for `nvdaControllerClient64.dll` in the exe folder, then in parent folders (`lib\nvdaControllerClient64.dll` is in the cwinsole project folder), then in the NVDA program folder. The project folder has the DLL in `lib`. If no DLL is found, print the message to the console.
- **Keyboard only.** Arrow keys move. Enter or Space confirms and acts. Backspace backs out.
  **Escape quits** the game at any time. **R restarts** or plays again.
- **No mouse-only actions.** Do not use native Windows controls or dialogs. Draw your own window.
- **Give sound cues too.** A sound tells the player about things that need fast action: jump, hit, item, danger, finish.

## 3. Sound and music

Use `rodio` (the same audio library as cwinsole).
Make short WAV effects with a small script or tool, then build them into the exe:

```rust
const JUMP: &[u8] = include_bytes!("../../assets/jump.wav");
let dec = rodio::Decoder::new(std::io::Cursor::new(JUMP))?;
sink.append(dec);
```

Do not play loud music over your speech. Keep speech clear.

## 4. Publish your game through a plugin JSON

Plugins are off by default. The player turns them on in **Settings > Plugins** and must confirm a
safety warning ("Enabling plugins may allow malicious code to execute on your device...").
When plugins are on, cwinsole reads every `plugins/*.json` file in the project folder.

Put your manifest and your files in the project `plugins` folder, for example `plugins/mypack/`:

```
plugins/mypack/plugin.json
plugins/mypack/my-game.exe
plugins/mypack/my-game.png
```

`plugin.json`:

```json
{
  "name": "My Pack",
  "games": [
    {
      "id": "my-game",
      "title": "My Game",
      "description": "A short description that NVDA reads in the eShop.",
      "exe": "my-game.exe",
      "url": "https://github.com/you/my-game/releases/latest/download/my-game.exe",
      "banner": "my-game.png"
    }
  ]
}
```

- `name`: the pack name. It is shown in the eShop description.
- `id`: short unique name, letters, digits and `-`.
- `title`: shown in the eShop and on the home menu.
- `description`: one or two simple sentences. Say what the player does.
- `exe`: file name relative to the JSON file. This local file is used when `url` fails.
- `url`: direct download link to the exe. Use a GitHub **release** asset link.
- `banner`: optional PNG or JPG picture, 520 x 300, relative to the JSON file.

When plugins are on, your game shows in **eShop > cwinsole Games**. When the player installs it,
the tile shows on the home menu in all three modes. Bad JSON files are skipped.

## 5. Channels and banner music

A channel is a game with a guide-like name, for example "Weather Channel" or "News Channel".
cwinsole puts installed plugin games on the Wii channel grid like channels.

On Wii, cwinsole shows a channel screen before it starts a channel: the banner, banner music,
**Start** and **Cancel**. The player chooses Start with Left/Right and Enter. Cancel goes back
to the home menu without starting the exe.

- Give your channel a clear title and a 520 x 300 banner picture.
- Make your channel start with a short spoken summary, then a menu. Example: "News Channel. Three stories. Up and Down to read."
- Channel controls: Up/Down choose, Enter open, Backspace or Escape back to the channel screen.
  Escape quits the exe.

See `sdk/channel/README.md` for a channel example.

## 6. Suggested project layout

```
my-game/
  Cargo.toml
  src/main.rs
  assets/jump.wav
  assets/beep.wav
  release/
    my-game.exe
    my-game.png
    plugin.json
```

## 7. Checklist before you publish

- [ ] The game says its name and controls on start.
- [ ] Every event gives speech or a sound cue.
- [ ] Arrow keys, Enter/Space, Backspace and Escape work as described.
- [ ] Escape quits at any time and R restarts.
- [ ] Speech goes through NVDA, not a console window or a dialog.
- [ ] WAV files are built into the exe or shipped next to it.
- [ ] The banner is a PNG or JPG, 520 x 300.
- [ ] `plugin.json` points to the right `exe`, `url` and `banner`.
- [ ] You tried the game with NVDA running and with the sound on.

## Files in this SDK

- `sdk/README.md`: this guide.
- `sdk/template/Cargo.toml.example`: starter `Cargo.toml`.
- `sdk/template/src/main.rs`: starter accessible game (minifb + rodio + NVDA).
- `sdk/template/plugin.json.example`: starter plugin manifest.
- `sdk/channel/README.md`: how to make a channel.
- `sdk/channel/news-channel.json.example`: channel manifest example.
- `sdk/achievements.md`: how to speak and show achievements.
