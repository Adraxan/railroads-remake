# Each change on its own

Every change of the mod has its own section here. It says what the change does, where its switch is, which files it touches and how to take
it over. In the pictures, before is on the left and after is on the right. All source files are in `crates/smr-game/src`.

| Change | Kind | How to take it | Needs |
|---|---|---|---|
| [Main menu buttons](#main-menu-buttons) | fix | branch `propose-menu` | `next` |
| [Picking a track at a merge](#picking-a-track-at-a-merge) | fix | branch `propose-track-picking` | `main` |
| [Bridges that run into each other](#bridges-that-run-into-each-other) | fix | branch `propose-bridges` | `main` |
| [Smooth shadows](#smooth-shadows) | fix | branch `propose-shadows` | pull request 123 |
| [Dark report pages](#dark-report-pages) | addition | branch `dark-report-pages` | `next` |
| [Lights at night](#lights-at-night) | addition | list of commits | pull request 123 |
| [Evening and morning light](#evening-and-morning-light) | addition | list of commits | pull request 123, Lights at night |
| [Detailed towns](#detailed-towns) | addition | list of commits | pull request 123 |
| [Station footbridges](#station-footbridges) | addition | list of commits | Detailed towns |
| [Animals](#animals) | addition | list of commits | Detailed towns |

`main` and `next` are the branches of [railroads-re](https://github.com/gluchy1/railroads-remake).
[Pull request 123](https://github.com/gluchy1/railroads-remake/pull/123) is the day/night cycle by Kevin Hallmark.

**Changes with a branch:** each branch contains exactly one commit for the change. To take it over:

```
git remote add overhaul https://github.com/Adraxan/railroads-remake.git
git fetch overhaul
git cherry-pick overhaul/propose-menu
```

**Changes with a list of commits:** they build on pull request 123 and share files with each other, so picking single commits leads to
conflicts. They will get their own branches once pull request 123 is merged. Until then the lists are for reading the code.

# Fixes

## Main menu buttons

**Before:** Mods & Maps opened the Hall of Fame, Hall of Fame opened the Credits, and Credits did nothing.

**After:** each button opens its own page.

- **Code:** `menu.rs`

![Mods & Maps before and after](images/fixes/menu.jpg)

## Picking a track at a merge

**Before:** where tracks merge, a click often selected the wrong track.

**After:** the track whose centre line is closest to the mouse is selected.

- **Code:** `network.rs`, with tests

![A click on the same spot before and after](images/fixes/track-picking.jpg)

## Bridges that run into each other

**Before:** when small bridges stood close together, their walls overlapped in visible steps.

**After:** they are drawn as one bridge. Only the drawing changes, not the track.

Not fixed: the wide end piece of a bridge, and bridges of parallel tracks that overlap.

- **Code:** `structures.rs`, called from `main.rs`, with a test

![Bridges before and after](images/fixes/bridges.jpg)

## Smooth shadows

**Before:** with a day of 3 minutes, the shadows jumped once per second.

**After:** they move smoothly, because the sun takes 7200 steps per day instead of 180.

- **Code:** `atmosphere.rs`

# Additions

## Dark report pages

The report pages are dark and transparent instead of light grey, so the map can be seen behind them.

On the branch, the switch is under **Options → Game** and is off by default.

- **Switch in the mod:** Options → Style → Dark Report Pages
- **New file:** `glass.rs`
- **Also changes:** `reports.rs`, `ui.rs`, a row in `options.rs`, three lines in `main.rs`

![A report page before and after](images/fixes/report-pages.jpg)

## Lights at night

Light from windows, street lamps, headlights, train cars and signals, and red lamps where tracks end at a station. How bright it is and which
colour it has depends on the year and the region.

- **Switch:** Options → Style → Lights at Night
- **New files:** `period.rs` (what gave light in which year), `headlights.rs`, `engine_lamps.rs` (table by Kevin Hallmark), `lanterns.rs`,
  `streets.rs`
- **Also changes:** `panes.rs`, `render_model.rs`, `meshes.rs`, `scene3d.rs`, `stands.rs`, `main.rs`
- **Commits:** `8adf78c`, `3d943ca`, `f390490`, `651a3d0`, `0363e8b`, `e74b734`, `d4ae49e`, `083bb87`, `004cce5`, `cf0476d`, `dbf23d9`,
  `331b4ef`, `9754af8`, `cb319cb`, `3ae28d0`, `9a7aa21`, `51b14be`, `577e880`, `666b75f`, `eb4bffe`, `4c88f1b`, `ce0fc11`

### Light from the car windows on the track

**In short:** each lit window of a passenger or mail car throws its own patch of light onto the ground and the rails beside the train.

- **Where the windows are:** `meshes.rs`, `Pane`. The places are read from the model of each car.
- **Which cars are lit:** `main.rs`, `lit_cars`. An empty car stays dark.
- **The light on the ground:** `headlights.rs`, `draw_cars`. It lies on the beds of the tracks beside the train, not under them (`Beds`).
- **Color by year:** `period.rs`, `cars` (oil, gas, electric) and `burns` (how much a lamp flickers).
- **Commits:** `3d2fb39` (the patches), `e74b734`, `dbf23d9`, `577e880`
- **With the lights in gluchy1's `next`:** not tried yet. Those draw one soft light along both sides of a car (`Lit::Car` in `lamps.rs`). The patches
  would take its place.

**Credit:** the positions of the headlights and the look of a lamp are by Kevin Hallmark. If you take over commit `eb4bffe`, please add this
line at the end of the commit message, so that GitHub lists Kevin as co-author:

```
Co-authored-by: Kevin Hallmark <khallmark@users.noreply.github.com>
```

## Evening and morning light

In the evening and morning, only surfaces that the low sun reaches get its colour. Shadows are cooler. Moonlight is almost colourless.

- **Switch:** Options → Style → Lights at Night. The time is set under Options → Atmosphere → Time of Day.
- **Changes:** `optics.glsl`, `optics.rs`, `atmosphere.rs`, `clouds.rs`
- **Commits:** `abcbd7b`, `65c60ba`, `3d507e9`, `eb4bffe`

## Detailed towns

Towns get streets, pavements, squares, trees and chimney smoke. Large cities get taller centres. The look depends on the year and the region.

- **Switch:** Options → Style → Detailed Towns
- **New files:** `paving.rs` (streets and pavements), `avenues.rs` (trees), `chimneys.rs` (smoke)
- **Also changes:** `towns.rs`, `cities.rs`, `scene3d.rs`, `fx.rs`, `main.rs`
- **Commits:** `004cce5`, `97a42b3`, `96142e4`, `3d2fb39`, `669eea0`, `4099435`, `090ada5`, `45ccf7b`, `d1e1298`

## Station footbridges

The footbridge of a station becomes longer, by up to six tracks, when more tracks run beside it. If a track runs through a station building, the
building is drawn beside the track, and up to three houses are left out of the picture. The game itself does not change.

- **Switch:** Options → Style → Detailed Towns
- **Changes:** `stands.rs`, `actors.rs`, `model.rs`, `main.rs`
- **Commits:** `e7a86d3`, `2575cb8`, `e487bf9`

## Animals

**Before:** no animals except at the farms and in the tutorial.

**After:** cattle and sheep graze around the towns. Wolves and bears live at the edges of the woods, as far as they did in that year and region,
and run from trains. Cattle and sheep call now and then. All models and sounds are the game's own.

- **Switch:** Options, tab "Style", "Animals"
- **Code:** `animals.rs`, `animalsound.rs`, `period.rs`, `main.rs`, `render_model.rs`, `options.rs`
- **Commits:** `5b1b0af`, `d7406a4`
- **More:** [animals.md](animals.md)

More about the code: [How the lights and towns work](night.md)
