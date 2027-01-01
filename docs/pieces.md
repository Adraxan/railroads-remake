# Each change on its own

Every change of the mod has its own section here: what it does, where it is switched, where its code is and how to take it. Pictures:
before on the left, after on the right.

| Change | Take it from |
|---|---|
| [Main menu buttons](#main-menu-buttons) | branch `propose-menu`, on `next` |
| [Picking a track at a merge](#picking-a-track-at-a-merge) | branch `propose-track-picking`, on `main` |
| [Bridges that run into each other](#bridges-that-run-into-each-other) | branch `propose-bridges`, on `main` |
| [Shadows that glide](#shadows-that-glide) | branch `propose-shadows`, on pull request 123 |
| [Dark report pages](#dark-report-pages) | branch `dark-report-pages`, on `next` |
| [Lights at night](#lights-at-night) | its commits, after pull request 123 |
| [Evening and morning light](#evening-and-morning-light) | its commits, after pull request 123 |
| [Detailed towns](#detailed-towns) | its commits, after pull request 123 |
| [Station footbridges](#station-footbridges) | its commits, after Detailed towns |

A branch holds one commit and nothing else:

```
git remote add overhaul https://github.com/Adraxan/railroads-remake.git
git fetch overhaul
git cherry-pick overhaul/propose-menu
```

The others stand on the lighting of pull request 123 by Kevin Hallmark and share files with each other. Once it is merged they can get
branches of their own too.

# Fixes

## Main menu buttons

Mods & Maps opened the Hall of Fame, Hall of Fame the Credits, and Credits did nothing. Each button now carries its own action.

- **Code:** `menu.rs`

![Mods & Maps before and after](images/fixes/menu.jpg)

## Picking a track at a merge

Where tracks merge, a click often chose another one. Now it is the one whose middle the mouse is closest to.

- **Code:** `network.rs`, with tests

![A click on the same spot before and after](images/fixes/track-picking.jpg)

## Bridges that run into each other

Bridges over dips close together stuck out of each other in steps. Now they are drawn as one. Only the drawing changes. The wide end where a
bridge stops is still there, and so are overlaps between tracks side by side.

- **Code:** `structures.rs`, called from `main.rs`, with a test

![Bridges before and after](images/fixes/bridges.jpg)

## Shadows that glide

With the 3-minute day the shadows jumped once a second. The sun now moves in 7200 steps a day instead of 180.

- **Code:** `atmosphere.rs`

# Additions

## Dark report pages

Reports are dark glass instead of light paper, and the map can be seen behind them. On its branch the switch is under **Options → Game** and
off at first.

- **Switch:** Options → Style → Dark Report Pages
- **Own file:** `glass.rs`
- **Also changes:** `reports.rs`, `ui.rs`, a row in `options.rs`, three lines in `main.rs`

![A report page before and after](images/fixes/report-pages.jpg)

## Lights at night

Windows, street lamps, headlights, cars, signals and the red lamps at the ends of tracks. Everything follows the year and the region.

- **Switch:** Options → Style → Lights at Night
- **Own files:** `period.rs` (what gave light in which year), `headlights.rs`, `engine_lamps.rs` (table by Kevin Hallmark), `lanterns.rs`,
  `streets.rs`
- **Also changes:** `panes.rs`, `render_model.rs`, `meshes.rs`, `scene3d.rs`, `stands.rs`, `main.rs`
- **Commits:** `8adf78c`, `3d943ca`, `f390490`, `651a3d0`, `0363e8b`, `e74b734`, `d4ae49e`, `083bb87`, `004cce5`, `cf0476d`, `dbf23d9`,
  `331b4ef`, `9754af8`, `cb319cb`, `3ae28d0`, `9a7aa21`, `51b14be`, `577e880`, `666b75f`, `eb4bffe`, `4c88f1b`

The positions of the headlights and the look of a lamp are Kevin Hallmark's work. Whoever takes `eb4bffe`, please add this line at the end of
its message, so that GitHub names Kevin too:

```
Co-authored-by: Kevin Hallmark <khallmark@users.noreply.github.com>
```

## Evening and morning light

The low sun colours only what it reaches, shadows turn cool, and moonlight has little colour.

- **Switch:** Options → Style → Lights at Night, and the time under Options → Atmosphere → Time of Day
- **Changes:** `optics.glsl`, `optics.rs`, `atmosphere.rs`, `clouds.rs`
- **Commits:** `abcbd7b`, `65c60ba`, `3d507e9`, `eb4bffe`

## Detailed towns

Streets, pavements, squares and trees, smoke from chimneys, and larger centres in large cities. They change with the year and the region.

- **Switch:** Options → Style → Detailed Towns
- **Own files:** `paving.rs` (streets and pavements), `avenues.rs` (trees), `chimneys.rs` (smoke)
- **Also changes:** `towns.rs`, `cities.rs`, `scene3d.rs`, `fx.rs`, `main.rs`
- **Commits:** `004cce5`, `97a42b3`, `96142e4`, `3d2fb39`, `669eea0`, `4099435`, `090ada5`, `45ccf7b`, `d1e1298`

## Station footbridges

A station's footbridge reaches over all tracks beside it, up to seven, and a station moves off tracks that run through it.

- **Switch:** none
- **Changes:** `stands.rs`, `actors.rs`, `model.rs`, `main.rs`
- **Commits:** `e7a86d3`, `2575cb8`

[How the lights and towns work](night.md)
