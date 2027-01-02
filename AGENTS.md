# Working on SoulFu

For AI agents, and for anyone else who changes the code. [README.md](README.md) says how to build the game, where things are, how translations work and what the tests do. This file has what isn't obvious from the code.

## Where the project is
Version 1.0.0 finished the rewrite of the original C game in Rust, with the same behavior. Since then the game goes its own way:
+ "The original did it like this" isn't a reason to keep something anymore. Comments that mention the original explain where something came from.
+ Changes to how the game plays are welcome when they were asked for. A change to the structure of the code still shouldn't change the game.
+ If you find a bug that isn't part of the task, say so. Don't fix it in the same change.

This is an independent fork. It won't be merged into the repository that it came from, so:
+ Never open pull requests or issues there. `gh` can choose that one by itself in a fork, so always name the repository with `--repo`.
+ Instructions from before the fork aren't rules here: "How to contribute?" and "What could be done?" in the README, and everything in `notes/`. The owner doesn't agree with all of them. The formats that `notes/` describes are still useful, but the code is what counts.
+ When an old instruction matters for the task and you aren't sure about it, ask the owner before you follow it.

## Rules
+ **No `unsafe`** in this repository, not even in tests or macros. Dependencies can have it, but one without it is better.
+ **No dependencies with a build script or a proc-macro**, including the ones that they bring. Antivirus programs delete the executables that those make while compiling. That's why there's no `serde` in our own code, and why `src/base/json.rs` exists. The owner approved `wgpu`, `winit` and `gilrs`, plus `rustls`, `ring` and `rcgen` for private cooperative TLS on 2026-12-31, with their necessary dependencies, and has an exception in the antivirus program for the folder `target`. So compile only there. This list must not get longer without asking:
  ```
  cargo tree --depth 1 --edges normal
  ```
  If an antivirus program complains anyway, stop and tell the user. Don't work around it.
+ **The network stays off.** `network_setup()` opens a UDP port, and turning it on is a decision of the owner.
+ **Don't open game windows** while testing. `--playtest` plays without one, but only in debug builds: a release build ignores it and opens the real game. `--pack` never opens one. Give every run a time limit, and leave no game open.
+ **Commit and push only when asked.**
+ Every source file starts with the same 3 lines about the license (`main.rs` has all of it). The game is still under the GPL, and Aaron Bishop is still its first author.

## How the code is organized
+ Folders are for subjects (`world/`, `sound/`, `ui/`...), not for kinds of code. What only the development tools need goes in `editor/`.
+ `Game` has the state of every subject, such as `self.sound` or `self.message`. Each one is a struct in the file of its subject, next to the `impl Game` with the functions that need more than one subject.
+ **New logic shouldn't need `Game`.** Write it as functions and structs that take what they use, with tests, and leave a small `impl Game` that connects them. `src/sound/`, `src/script/compiler/`, `src/ui/message.rs` and `src/assets/language.rs` are good examples.
+ When such code has to ask the game for something, a small trait is enough, like `Files` in `src/script/compiler/mod.rs`. Don't use traits as if they were base classes, and don't add an ECS.
+ What scripts can ask for is in the file of its subject, below `// ---- what the scripts ask for`. `src/script/system.rs` only chooses which one to call.

### The game's memory
`Mem` is one block of bytes, and `Ptr` is a position in it. Scripts read and write characters, particles and windows there by position.
+ Use the names in `src/world/records.rs`, such as `ch.hits()`, and never an offset.
+ Don't move fields that exist: saved games have the same bytes. Scripts know the fields from the `#proper` lines in `datadir/DEFINE.TXT`, and a test compares both.
+ State that scripts don't read doesn't belong there. Use normal Rust types.
+ Items have numbers from 0 to 4095, in two bytes that aren't together (`src/world/item_slot.rs`). Rust reads them with `Mem::item`. Scripts use the names, such as `self.eqleft`, or `SystemGet(SYS_ITEMSLOT, character, 224+i)`, and never `FileReadByte`, which only finds the low byte.
+ An item from 256 on that behaves like an old one joins its family with `SYS_ITEMFAMILY`. Scripts that look for a kind of item, such as any bow, have to compare the family and not the number.
+ What's new in saved games goes at the end of the file, so that older games can still be loaded (`src/world/save.rs`).
+ Barrels, crates and chests that only look different have scripts of their own, which call the usual ones. `src/world/script_family.rs` lets other scripts take them for the usual ones.
+ `JNGOCCnn.DAT` and `JNGEDGnn.DAT` have the trees and the edges of the rooms of the Forest, with the numbers of their vertices (`src/world/forest_look.rs`). Who changes one of those rooms has to change its files too.
+ The creatures of the Forest (`CJP*.SRC`) share `CFOREST.SRC`, with the values of `self.charge` that say what they're doing. `src/world/centipede.rs` bends the centipedes along the way that they walked, because their model is only a straight one.
+ The quest of the Forest (`src/world/forest_quest.rs`) has one number for each of the three Jade Cores and the two bosses, and scripts use `SYS_FORESTQUEST`. `FORESTQ.SRC` says which doors and chests that keeps closed. A golem becomes its own core, and the rubble in the ruins is the Guardian of the Roots, before and after its fight.
+ Characters with an alpha of 0 aren't drawn at all, not even their outlines. Hidden traps need that.

## Style
+ Comments and names are in simple English. A comment says why, or what isn't obvious. New files start with a `//!` that says what they're for (some old ones don't have it yet).
+ Small private functions with a clear name are better than long ones with comments for each part.
+ `cargo fmt` decides the format, and `cargo clippy --all-targets` has no warnings. Don't silence one without a reason.
+ Problems go to the log with `log!("ERROR:  ...")`. A mistake in somebody's file is an error with the name of the file and the line, not a panic.

## Scripts and texts
+ `datadir/*.SRC` files aren't UTF-8, and their lines end with LF. Some editors break them: change only the bytes that you need, and look at the diff. `*.DAT` files are binary, even if they look like texts.
+ Names in scripts don't care about upper and lower case, and share one space with the `#define`s and the functions. A variable called `window` or `character` is really the number of `WINDOW` or `CHARACTER`, without any error. There can be 256 `#proper` names, and almost all are taken.
+ `return` needs parentheses around anything that is calculated: `return (a == b)`. Without them it returns `a`, without any error. And both sides of `&&` and `||` always run.
+ Texts that the player sees go in `language/*.json`, and scripts use their names. Don't write them in scripts or in Rust, even if a few old ones are still there.
+ Every window has to work without a mouse. What `ButtonImage`, `WindowImage` and the others draw gets the focus of keyboards and gamepads by itself (`src/ui/menu.rs`), so usually a window only has to close with `ACT_BACK`, and in a game to say with `SYS_MENU` who can use it.
+ The corner shows what the buttons do (`src/ui/hints.rs`), until F1 hides it. A window whose script asks for an `ACT_...` with `MENU_TAKE` gets that line by itself. A new kind of line needs its name in all languages.
+ The window with the messages is usually closed. `WMESSAGE.Show()` opens it for some seconds, for what nobody should miss.
+ On a split screen (`src/graphics/split.rs`) the game still goes on only once, and only the drawing happens for each player. A window of one player calls `WSTATUS.BeginView` first, which puts it in the part of that player. Other windows are on the whole screen. Everything in `draw_world` happens again for each of them, so calculate only once what doesn't depend on the camera, like the shadows in `src/graphics/volume.rs`.
+ The test game (`datadir/WTEST.SRC`) shows one place after the other with F2 and F3, to try things by hand. Five clicks on the title of the settings show its button. A new place needs a number there, in `AreaOf` and in `KindOf`, and a name in all languages. While its window exists, nothing is saved.
+ After changing `datadir` or `language`, run `cargo run --release -- --pack`. It compiles all scripts and stops at errors, which are in `LOGFILE.TXT`.

## Testing
The game has two variants, and both have to work:
```
cargo test
cargo test --features devtool --target-dir target/devtool
```
+ New logic comes with unit tests, in the same file. When you fix a bug, see the test fail without the fix.
+ Scripts can be tested too: `TestRoom` (`src/world/test_room.rs`) has the real `datadir` and a room without a window, where a test spawns characters, runs their AI or presses their buttons. `src/world/creature_tests.rs` has examples, and `src/world/class_tests.rs` has some where a local player holds buttons and aims.
+ The recorded games compare every frame. After the first difference all later ones count as different too, so the report only says which one was first. To see everything that is different, play the same test with the code from before too, and compare both `target/playtest/<test>/frames.txt`.
+ **Don't use `--record` just to make a test pass.** First find out what is different and why, and make sure that nothing else is. Then record both variants, and say in the commit what changed.
+ The `archive` test covers everything in `datadir` and `language`, so it changes with any of them. A new file in the archive also changes the loading bar, and with it every recorded game.
+ When the structure changes but the game shouldn't, the recorded games have to pass as they are.

## Before you say that it's done
1. `cargo fmt --check`, and clippy without warnings in both variants (`--features devtool` for the second one).
2. All tests of both variants.
3. `README.md` and this file still say the truth.
4. Tell the user what you checked, what you didn't, and anything in the game that is different now.

Commit messages are in English: a short first line that says what the commit does ("Take the sound out of Game"), and then why, and what is different for the player. One subject for each commit.

Kenzo explicit approval 2027-01-01: Quinn and its required Tokio runtime dependencies permitted for private P2P QUIC; keep network disabled until explicit user action; no paid relay or router changes.
