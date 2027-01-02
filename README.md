# SoulFu: Back From The Dead

> A 3D action role-playing hack and slash dungeon crawler made by Aaron Bishop, the creator of Egoboo.

<div align="center">

![logo](soulfu_bftd.png)

[![Matrix](https://img.shields.io/matrix/soulfu%3Amatrix.org?label=Matrix)](https://matrix.to/#/#soulfu:matrix.org)

</div>

---

## SoulFu: Kenzorn 1.1

Kenzorn is a new campaign built on SoulFu's Rust engine. It offers nine playable classes, expanded regions and towns, new bosses, revised combat and progression, and local cooperative play for up to four players.

**1.0.1 hotfix:** tamed animals resume dormant AI and follow their own Elf in co-op. Druid attacks break native destructible statues and cause zero-damage friendly hit reactions. The Elf can tame more fauna, and the Gravekeeper now fights with six zombies.

New campaigns culminate in the Devourer and the Hollow King. Compatible older campaigns retain their original dragon arena. Test Game remains a non-saving practice mode. Version 1.1 adds Brazilian Portuguese, illustrated class tutorials, inventory tooltips, and an optional mouse and keyboard control profile. Enable Mouse + Keyboard in settings to use mouse buttons for attacks, WASD to move, Space and Left Shift for the special slots, Q/E to rotate the camera, and the mouse wheel to zoom. Legacy keyboard and gamepad controls remain available. The R71 update introduces an experimental two-player private online co-op mode. It is off until explicitly selected in the Online menu. Local co-op remains available.

**R71 private online pilot.** Configure Player 1 first. Both players must run the same build and matching data file. Select P2P/Internet in Online, create a room, then copy the invitation from the pause menu. The guest pastes it, customizes a character and copies the answer; the host pastes that answer. Keep these temporary codes private. The pilot uses encrypted peer-to-peer QUIC and STUN; it does not require a paid relay, separate networking software or manual router configuration to attempt a direct connection. Restrictive NAT may prevent the connection. Local transport and native lobby tests passed; a real session between separate home networks is still unverified.

Windows 10 or newer with DirectX 12 is recommended. See the existing graphics, building and testing instructions below. A portable Windows release contains the executable and its matching datafile.sdf; keep them together. Personal saves and settings are not part of the release.

**Aaron Bishop | Kenzo | Rytix**. Thanks to Vulpes Corsac and onlynyuu. See [CREDITS.md](CREDITS.md) for acknowledgments, [license.txt](license.txt) for GPL-3.0-or-later, and [Eczar-OFL.txt](Eczar-OFL.txt) for the font license.

## Why is the subtitle so gloomy?
Well, the game seems to be forgotten among developers. I decided to make some effort to change status quo and wanted to show it by adding the unofficial "Back From The Dead" subtitle. I hope my work will be a seed of further development of the game.

## How to contribute?
1. Fork the repository.
2. Implement your idea. If you implement more than one feature, it is a good practice to create a separate branch for each feature.
3. Create a new pull request.
4. If I like the changes, I will merge them. If not... well, don't worry. You can develop your fork of SoulFu on your own :)

Having said that, I need to say that any help is really appreciated. Programmers, level designers, 2D/3D artists, translators, testers, etc. If you do not know where to start, just ask...

> [!IMPORTANT]
> If you REALLY want to contribute, create a pull request related to a **SINGLE feature** with **NO side effects**. Do not work on the branch requested to be pulled before resolving the pull request! Preferably, just create a separate feature branch for your implementation. Please read [the manual](https://git-scm.com/book/en/v2/Git-Branching-Basic-Branching-and-Merging) if in doubt.

> [!CAUTION]
> **Non-compliance** to the rule above may lead to **REJECTION of the pull request**!

## Graphics
The graphics card draws the game, directly in its window, through DirectX 12. That needs Windows 10 or newer. If there is more than one card, the game takes the fastest one, and `LOGFILE.TXT` has its name (`Graphics == ...`). Windows itself can draw if there is none, but slowly.

## Building the game
The game is written in Rust and runs on Windows. The original C version, with the ports to Linux and Android, is in the history of this repository, up to commit `ac68403`.

Install [Rust](https://rustup.rs) with the Visual Studio C++ build tools it asks for, and run this in the project directory:
```
cargo run --release
```
There are no DLLs or submodules to get. The first start also makes `datafile.sdf` from the `datadir` and `language` folders. After changing something in those, make it again with:
```
cargo run --release -- --pack
```

+ To play it somewhere else, copy `target/release/soulfu.exe` and `datafile.sdf` to the same folder.
+ The settings are kept in `.soulfu/CONFIG.DAT`, in your user folder. By default, player 1 uses a gamepad: without one, choose the keyboard in the Controls menu.
+ Add `--features devtool` to have the development tools (hold down the C key in the main menu to see the button).

### Campaign additions

- [Arcane Knowledge](ARCANE.md) explains the Wizard grimoire, staff controls and journal-compatible saves.
- The Castle Arena is practice: entering creates an in-memory campaign checkpoint; ending, leaving or loading returns the original campaign and does not keep temporary rewards.
- The Dwarven fortress shelters its residents and closes four shops until the five siege waves are defeated. Save files retain the completed waves and the sentry warning phase.

### How it's made
+ [AGENTS.md](AGENTS.md) has the rules for changing the code, for AI agents and for people.
+ The game doesn't have any `unsafe` code, and the compiler doesn't accept it (`unsafe_code = "forbid"` in `Cargo.toml`). Please keep it that way.
+ Because of that, it doesn't call Windows or the graphics card by itself. `src/graphics/gl.rs` has the functions of OpenGL that the original game used, but it only writes down what has to be drawn. `src/graphics/gpu.rs` gives that to the card once per frame. `src/graphics/raster.rs` can draw the same thing on the processor. That is slow, but it's the same on every computer, and the tests need that.
+ Libraries talk to Windows: [wgpu](https://crates.io/crates/wgpu) (the graphics card), [winit](https://crates.io/crates/winit) (window, keyboard and mouse), [gilrs](https://crates.io/crates/gilrs) (gamepads), [nadir-platform](https://crates.io/crates/nadir-platform) (sound) and [winsafe](https://crates.io/crates/winsafe) (small questions). They are only used in `src/graphics/gpu.rs` and `src/platform/`. They do have `unsafe` code inside.
+ While compiling, some of these libraries make small programs and run them. Antivirus programs may take those for something bad and delete them, and then `cargo` stops with "Access is denied". An exception for the folder `target` helps.

### Where things are
| In `src` | What's there |
| --- | --- |
| `main.rs`, `game.rs`, `engine.rs` | starting the game, its whole state and the main loop |
| `base/` | the game's memory, files, the log and random numbers |
| `assets/` | `datafile.sdf`, and loading the pictures, models and sounds that are in it |
| `script/` | the compiler and the interpreter of the scripts in `datadir`. `system.rs` has everything that they ask for with `SystemSet()` and `SystemGet()` |
| `world/` | characters, particles, items, damage, finding targets, the map and its rooms, saved games. `records.rs` has the names of everything that characters, particles and windows are made of, as in `datadir/DEFINE.TXT` |
| `graphics/` | drawing: triangles, models, shadows, water and the sky |
| `ui/` | text, messages and windows: `window.rs` and `window3d.rs` have what the scripts put in them, and `menu.rs` lets keyboards and gamepads use it, and `hints.rs` shows the buttons in the corner |
| `sound/` | mixing the sounds and playing the music |
| `platform/` | the window, keyboard, mouse, gamepads and the sound card |
| `network/` | private cooperative networking, encrypted lobby and P2P transport |
| `editor/` | the development tools: the model, room, text, music and kanji editors |
| `playtest/` | lets the tests play the game |

### Testing the game
```
cargo test
```
This checks the parts of the engine and what some of the creatures do, how players get on, and then plays whole games by itself, without opening a window: menus, one and four players, a split screen, only a gamepad, fighting, companions and mounts, merchants, weapons and inventions, dying, saving and loading. Every frame has to be the same as in the recorded games: what's drawn, where everybody is, the dice and the sound. Some of the finished pictures are checked too. In the end there's a list of what passed, which also goes to `target/playtest/relatorio.md` (both are in Portuguese).

+ `cargo test -- --include-ignored` also opens the real game for a moment, to see if the window, the sound card and closing it work.
+ `cargo test --features devtool` tests the development tools instead.
+ `cargo test --test playtest -- four_players` only plays the games with that in their name.
+ `cargo test --release gpu_scenes -- --ignored --nocapture --test-threads=1` draws towns and other rooms with the graphics card. It compares some of them with the processor, measures the time of a frame, and leaves pictures in `target/gpu-*`.
+ If you change how the game works on purpose, or something in `datadir`, the recorded games won't match anymore. Check that the differences are what you wanted, and then `cargo test --test playtest -- --record` makes them the right ones (do it with `--features devtool` too).
+ To add a game, put its keys and clicks in a new `.txt` file in `tests/playtest`, and use `--record`. The format is explained in `src/playtest/mod.rs`.
+ To try things yourself, click five times on the title of the settings. That shows a button for a test game, where F3 goes on to the next place and F2 goes back, each time with a new character of the last level. Nothing of it is saved.

They don't test real gamepads, how it sounds, or somebody playing in the real window.


### Translations
Brazilian Portuguese is stored in `language/PTBR.json` and uses saved language ID 6; the original six IDs remain unchanged. The Brazilian flag is displayed first, English second, followed by the remaining five languages. Its additional uppercase glyphs are shared by the native menu atlas and high-resolution grimoire atlas. Legacy books have separate Portuguese page data and accent masks generated from `resources/ptbr-books/` by `generate.py`; the original artwork and English book files remain unchanged. The Rogue book minigame uses translated messages without changing its rules. Text painted directly into environment textures is not covered by the JSON catalog and requires separate art localization.
The texts are in `language`, with one JSON file for each language, saved as UTF-8. Every text has a name, in a section for the place where it is shown:
```
"settings": {
  "sound": "Sound  :",
```
+ Scripts use the name: `StringLanguage(TEXT_SETTINGS_SOUND)`. There are no numbers to keep in order.
+ Lists in `[ ]` are for texts that scripts choose with a number, like `StringLanguage(TEXT_CHARACTERS_CLASSES + class)`. They need to have the same length in every language.
+ To add a text, put it in `ENGLISH.json`. The languages that don't have it show the one in English, and `LOGFILE.TXT` says which ones are missing after `--pack`.
+ Names that start with `_` are notes, and don't go in the game. `_unused` has old texts that no script shows.
+ The letters are pictures in `datadir/=ASCII.PCX`, and `src/assets/language.rs` says where each one is. `--pack` stops at a letter that isn't there.

## What has been done till now?
+ Tools for handling **datafile.sdf** (the archive where all game data is stored) have been implemented. Maybe they are not of the highest quality, but they get work done. To be precise:
  + data packer/unpacker,
  + 3D model converter,
  + language file converter *[note: it is now part of `--pack`, and reads JSON]*,
  + music converter,
  + bytecode analyser,
  + script compiler.
+ A few mods have been merged:
  + Squire AI by Poobah *[note: AI has been largely modified since the original release of Poobah's AI]*,
  + Mana Regeneration by Xuln *[note: it has been extended to Apprentices]*,
  + Saving System by Xuln *[note: some issues leading to loss of game progress have been fixed]*,
  + Sky Box by MiR,
  + Arena by bravebebe.
+ 64 bit platform support by xmeadow.
+ As noted above, AI has been improved significantly. Your helpers can now fight a bit better against bumpy enemies (like rats or slimes). Apprentices can cast spells in an intelligent manner. Some TALK commands are implemented, e.g. hold your ground, charge, follow, go to the nearest door. The work is in progress, so expect even more changes.
+ Background music has been enabled. It was already there, composed by Aaron.
+ Support for resolutions up to 1920x1080. No stretching, no black stripes.
+ Rough translation to French, German, Italian and Spanish made with DeepL. Polish translation is much better as I speak Polish natively. Polish language-specific font characters have been added. Not all text has been translated, though.
+ Elf has been rebalanced. The initial HP, strength and intelligence have been lowered. Taming, especially mountable monsters, is easier. The bow equipped initially by Elf is magical.
+ Some bug fixing has been done around G'nome Copter. Now it can be built by G'nome at intelligence of 30.
+ Port to SDL2.
+ Much better joystick support thanks to MiyanoOsu.
+ Syntax definition for Sublime to add syntax highlighting for SoulFu scripting language (by Sky).

## What could be done?
I do not promise anything as the project is done in my free time. I have some ideas, though:
+ avoid recompilation of unchanged scripts by the script compiler,
+ a standalone room editor *(in progress by xmeadow)*,
+ conversion of 3D models along with skeletal animation data *(in progress by xmeadow)*,
+ proper translation - add language-specific font characters, translate books and monster names, etc.
+ network game - Aaron wrote a bunch of code for this feature, so I guess it could be made usable with relatively little effort,
+ port to platforms other than PC *(xmeadow confirms that build is possible for RG351 handheld console)*,
+ a new spell Drain - Aaron left some notes and an image (=ODRAIN.PCX), so maybe it could be finished,
+ new areas - judging from music files Aaron left, he had in mind designing Airship, Desert and Mountain areas (there is a Forest now),
+ even better AI - Apprentices could use a Gonne (G'nome's gun) and open chests or doors on demand, Kittens/Puppies could stop drowning so easily, heart collection AI could be refactored and extended to other characters, etc.
+ new weapons - maybe a spear, a trident?

But it's easier said than done.

Take a look at **notes/Master To Do List.txt** for even more ideas by Aaron himself.

## Trivia
+ Build with `--features devtool` to enable development tools inside the game. Hold down the C key to make a relevant button appear.
+ Luck gives you bonus to money and damage. You can find better stuff in chests, too.
+ Fortune cookies bring you luck.
+ Soldier can have one extra companion.
+ Mystic can turn undead by praying.
+ D'warf is immune to poison and petrification,
+ Successful taming requires three things - Tripe, high max HP of tamer and low HP of monster. Hit the monster a few times to soften it.
+ Unholy weapons make you hungry faster.
+ The spell Levitate can be used to create flying weapons.
