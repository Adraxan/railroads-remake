<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/logo-dark.svg">
  <img src="docs/images/logo.svg" width="460" alt="railroads-re: two railway cars, a dark one with the word railroads and a red one with re">
</picture>

**An open-source remake of *Sid Meier's Railroads!* (2006) for Windows and macOS, written in Rust.**

[![CI](../../actions/workflows/ci.yml/badge.svg?branch=main)](../../actions/workflows/ci.yml)
[![Licence: GPL-3.0](https://img.shields.io/badge/licence-GPL--3.0-blue)](LICENSE)
![Platforms: Windows and macOS](https://img.shields.io/badge/platforms-Windows%20%7C%20macOS-lightgrey)

[Download](#which-version-should-i-download) · [Getting started](#getting-started) · [Controls](docs/controls.md) ·
[Report a bug](../../issues/new/choose) · [Contributing](#contributing)

</div>

> [!NOTE]
> This is the `next` branch (Extended). Classic is on [`main`](../../tree/main).

![A blue steam engine with a coal tender leaves the station of Edirne in 1860](docs/images/train.jpg)

<p align="center">
  <img src="docs/images/bridge.webp" width="32%" alt="Two trains near a stone and steel bridge">
  <img src="docs/images/station.jpg" width="32%" alt="A large terminal station">
  <img src="docs/images/desert.jpg" width="32%" alt="A diesel engine in the desert">
</p>

<p align="center"><sub>Screenshots from railroads-re. The artwork is from the original game and belongs to its owners.</sub></p>

## Which version should I download?

Get **Extended** if you want mods, custom maps and more rivals. Get **Classic** if you want the game you remember.

| | Extended | Classic |
|---|---|---|
| Rivals | Up to 10 | Up to 3 |
| Maps | All 16 original maps, two larger map sizes, custom maps | All 16 original maps |
| Mods | Yes, you can turn them on and off in the game | Simple file replacements only |
| Rules | Can be changed before and during a game | Same as patch 1.1 |
| Status | Experimental | More tested |
| Download | [**Extended**](../../releases?q=prerelease%3Atrue) | [**Classic**](../../releases/latest) |

You can install both. They use separate save folders.

## About

railroads-re is a rewrite of *Sid Meier's Railroads!* for modern computers. The goal is a game that plays like the
original with patch 1.1, without the crashes. Models, maps, sounds and videos are loaded from your copy of the game.

> [!IMPORTANT]
> **You need the Windows version of the original game**, from [Steam](https://store.steampowered.com/app/7600/),
> [GOG](https://www.gog.com/en/game/sid_meiers_railroads) or disc. No game files are included.

## Status

Work in progress. You can play a scenario from start to finish.

| Feature | Status |
|---|---|
| All 16 maps with up to 3 computer rivals | Working |
| Track, bridges, tunnels, stations, signals, trains and routes | Working |
| Cities, industries, passengers and freight | Working |
| Stock market, auctions, patents, goals, reports | Working |
| Videos, music, sounds, news, tooltips | Working |
| Multiplayer, guided tutorial | Not implemented |
| Languages other than English | Not implemented |
| Saves from the original game | Not supported |

**Known issues**

- Tested on Windows with the disc and Steam versions. GOG is untested. If you try it, please [open an
  issue](../../issues) and say how it went.
- In Extended, the largest map with 10 rivals is slow on weak computers.

## Getting started

1. Install the original game.
2. Download [Extended or Classic](#which-version-should-i-download) for your system and unpack it.
3. Run it. If it can't find the original game, it asks you for the folder.

The downloads are not signed, so Windows and macOS show a warning the first time. [Here is what to
click](docs/getting-the-game-data.md#first-start). On a Mac you also need the files from the Windows version: [how to
get them](docs/getting-the-game-data.md#macos).

Your original game files are never changed. Saves and options are in `Documents/railroads-re-experimental` in your user folder, even
if OneDrive has moved your *Documents*.

| Key | Action | Key | Action |
|---|---|---|---|
| `T` | Lay track | `P` | Pause |
| `D` | Double track | `G` | Game speed |
| `R` | Buy a train | `F1`-`F7` | Reports |

Press `Ctrl`+`/` in the game to see all keys. On a Mac, use `Cmd` instead of `Ctrl`. Full list:
[Controls](docs/controls.md).

## Mods and custom maps

1. Click *Mods & Maps* in the main menu, then *Open Mods Folder*.
2. Put mods in the folder as unpacked folders and custom maps as `.7z` files, then go back to the game.
3. Turn mods on or off in the list before you start a game. To play a custom map, start a new game and click
   *Player Maps*.

No mods or custom maps are included.

## Building from source

You need [Rust](https://rustup.rs) 1.95 or later and the C build tools for your system.

```sh
git clone https://github.com/gluchy1/railroads-remake.git
cd railroads-remake
cargo run --release -p smr-game
```

Classic is on [`main`](../../tree/main), Extended on [`next`](../../tree/next).

`cargo test --workspace --lib --bins` runs the tests that don't need game files. Add `-- --include-ignored` to run the
rest, which need the original game with patch 1.1.

## Reporting bugs

Press `Ctrl`+`B` in the game, click the problem and describe it. This saves a folder with a screenshot, your comment, a
log and a save in `Documents/railroads-re-experimental/reports`. Nothing is sent automatically. Attach what is useful to a [new
issue](../../issues/new/choose), but please don't upload files from the original game.

## Contributing

Pull requests are welcome. Send fixes to `main` and new features to `next`. Please don't include original game files,
decompiled code or other people's work without permission.

## Licence

[GPL-3.0](LICENSE), copyright © 2026 gluchy1 and contributors. Third-party code is listed in
[THIRD-PARTY-NOTICES.txt](THIRD-PARTY-NOTICES.txt).

railroads-re is an unofficial, non-commercial fan project. It is not affiliated with or endorsed by Firaxis Games, 2K or
Take-Two Interactive. *Sid Meier's Railroads!* and related names are trademarks of their owners.
