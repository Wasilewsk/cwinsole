# Achievements in your game

cwinsole has achievements on the player's profile. Profile menus show them, and when the player
is signed in to a cwinsole Network account, achievements sync to the Cloudflare Worker server so
they can be shown on the profile online.

## What your game should do

Your game is a separate exe. It cannot change cwinsole achievements by itself. Do these two things:

1. **Speak it.** When the player earns something, say it in one short sentence.
   Example: "Achievement: First Win!" or "Achievement: All 12 mushrooms!"
2. **Show it on screen.** Draw a small banner or text for a few seconds.
   Example: a box with "Achievement: First Win!".

Use a short, clear name. Do not use vague names like "Done" or "Nice".
Good names: "First Win", "Speed Run", "No Damage", "Collector", "Mushroom Master".

## Built-in cwinsole achievements

cwinsole adds these itself when you use its features:

- "First Setup" - finish the console setup.
- "First Game" - launch a game for the first time.
- "Frequent Player" - launch games 5 times.
- "Collector" - have 3 games in your library.
- "eShop Shopper" - install your first game from the eShop.

## If you want your game's achievements on the profile

Tell cwinsole what to add by putting the achievement ids in your game description or plugin
manifest notes. A future SDK helper can call the cwinsole Network API. For now, speaking and
showing the achievement in your game is the rule. Only add achievements the player really earned:
never unlock them on start.
