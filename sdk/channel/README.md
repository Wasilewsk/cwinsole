# Build a channel for cwinsole

A channel is a small program that works like a console channel: a menu with a few pages that
the player reads and uses fast. Weather and News are good channel ideas. You ship a channel the
same way as a game: one `.exe` plus a plugin JSON file.

## Rules for channels

- **Speech first.** Say the channel name and what the player can do on start. Read every item the
  player moves to.
- **Simple controls.** Up and Down choose. Enter opens or acts. Backspace or Escape goes back.
  Escape closes the channel and returns to the home menu.
- **Sound cues.** Play a short sound when the player moves, opens and closes items. Use sound for
  new items and alerts.
- **No long text walls.** Read two or three short sentences per item. Let the player move on.
- **No account or sign-in inside a channel** unless the player asks for it.
- **Draw something useful.** Show the channel name, page, and items on screen so a sighted player
  can follow.

## How a channel appears

1. The player turns on plugins in Settings and confirms the safety warning.
2. The channel shows in **eShop > cwinsole Games** with its title, description and banner.
3. After the player installs it, a tile shows on the home menu in all three modes.
4. On Wii, cwinsole shows a channel screen first: banner, banner music, **Start** and **Cancel**.
   The player chooses Start with Left/Right and Enter. Cancel goes back to the home menu.

The channel screen and banner music are made by cwinsole. Your exe only needs to run after Start.

## Example channel JSON

See `news-channel.json.example` in this folder. Put it in `plugins/` together with the exe and
the banner picture:

```
plugins/news/
  news-channel.json
  news-channel.exe
  news-channel.png
```

The JSON format is the same as for games. `description` is read by NVDA in the eShop, so write
two simple sentences about what the channel shows.

## Banner picture

- Size: 520 x 300 pixels.
- Format: PNG or JPG.
- Text on the banner: the channel name, large and clear.
- Do not show fake logos of real companies.

## Starter menu for a channel

```
News Channel. Three stories. Up and Down to read them. Escape to go back.
Story 1 of 3: ...
```

Use the game template in `sdk/template/src/main.rs` as a base. Replace the game logic with a list
of items, a selection number, Up/Down/Enter/Backspace handling, and speech for each item.
