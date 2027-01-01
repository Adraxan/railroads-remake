# Visual overhaul Mod for [gluchy1](https://github.com/gluchy1/railroads-remake)'s railroads-remake.

```text
   .        *                 o O  o                .
        .            .     o                 *
    *         .          O          .                    .
  ____________   ____________   ______  _||___n_
 | [] [] [] []| | [] [] [] []| | [] __||        |o  . : ' "
 |____________|_|____________|_|___|___|________|o  : . ' . '
   (o)    (o)     (o)    (o)     (O)(O)(O) (o)(o) \   ' . : .
=================================================================
```

![Berlin in the evening](docs/images/mod/berlin-evening.jpg)

## Credits

- [**gluchy1**](https://github.com/gluchy1/railroads-remake): the remake itself
- [**Kevin Hallmark**](https://github.com/gluchy1/railroads-remake/pull/123): dynamic lighting, weather and optics, interface scale, macOS
  display modes, camera controls
- **Adraxan**: direction, artistic choices and play testing of the mod
- **Claude**, an AI by Anthropic: code of the mod
- **Gemini**, an AI by Google: reviews of the mod

## What the mod changes

- Day/night cycle (by Kevin Hallmark)
- Warm evenings, pale mornings
- Street lamps and glowing signals
- Headlights on every engine (lamp positions by Kevin Hallmark)
- Lights on train cars and windows
- Smoke from chimneys
- Streets, pavements and trees in towns
- Bigger city centers
- Looks change with the year and the region

| Berlin by day | The same street at night |
|---|---|
| ![Berlin by day](docs/images/mod/berlin-day.jpg) | ![Berlin at night](docs/images/mod/berlin-night.jpg) |

| A town at night | A station at night |
|---|---|
| ![Erfurt at night](docs/images/mod/erfurt-night.jpg) | ![A station at night](docs/images/mod/station-night.jpg) |

![An engine with its headlights on](docs/images/mod/engine-night.jpg)

[Each change on its own, with the bug fixes](docs/pieces.md) · [How the lights and towns work](docs/night.md)

## Install

You need the original game, from Steam, GOG or the disc.

1. Download the zip for Windows or macOS from [Releases](../../releases) and unpack it
2. Start **Railroads-RE-Visual-Overhaul**
3. The first time, the system blocks it because it is not signed:
   - Windows: **More info → Run anyway**
   - macOS: **System Settings → Privacy & Security → Open Anyway**

It finds the original game by itself. Saves and options are in `Documents/railroads-re-ours`, those of your railroads-re stay as they
are.

On Linux, or to build it yourself:

```
cargo run --release -p smr-game
```

Everything the mod adds is under **Options → Style** and can be switched off there. The day/night cycle is **Atmosphere → Time of
Day**.

This is a modified version of [railroads-re](https://github.com/gluchy1/railroads-remake). The first changes are from 31 December 2026,
the full list is in the commits. If something is broken here, please don't report it to the original project.

## Copyright

Sid Meier's Railroads! © 2006 Take-Two Interactive Software and its subsidiaries. All rights reserved. Developed by Firaxis Games
and published by 2K. Sid Meier's Railroads!, 2K, Firaxis Games and Take-Two Interactive Software are trademarks of Take-Two
Interactive Software, Inc.

railroads-re is a non-commercial fan project. It is not developed, supported or endorsed by Take-Two Interactive, 2K or Firaxis
Games.

This repository and the releases do not contain any files of the original game. All rights to its artwork, music, sounds and other
resources belong to their owners. We do not support any form of illegal use of the original game. You must own a legal copy to
play, which you can buy on [**Steam**](https://store.steampowered.com/app/7600/) or
[**GOG**](https://www.gog.com/en/game/sid_meiers_railroads).

## License

The source code is licensed under the [**GNU General Public License v3.0**](LICENSE). Third-party code is listed in
[**THIRD-PARTY-NOTICES**](THIRD-PARTY-NOTICES.txt).
