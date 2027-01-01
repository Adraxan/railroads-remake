# How the lights and towns work

This page explains what the mod adds and where the code for it is. To take over a single change, see
[Each change on its own](pieces.md).

The mod is built on railroads-re Extended and on the day/night cycle by Kevin Hallmark
([pull request 123](https://github.com/gluchy1/railroads-remake/pull/123)).

**Everything described here only changes the picture.** The rules, the simulation and the saves stay the same.

## Switches

| What you see | Where to switch it | Field in `options.rs` |
|---|---|---|
| Lit windows, street lamps, headlights, lights in cars, glowing signals, evening and morning colours | **Options → Style → Lights at Night** | `lamps` |
| Streets, pavements, trees, chimney smoke, larger city centres, longer station footbridges | **Options → Style → Detailed Towns** | `grand` |
| Dark report pages that show the map behind them | **Options → Style → Dark Report Pages** | `glass` |
| Time of day: fixed, or a day that lasts 3, 10 or 30 minutes | **Options → Atmosphere → Time of Day** | `daylight` |

Lights at Night needs a Time of Day other than noon to be seen.

## The year and the region decide

Lights and streets depend on the year in the game and on the region of the map. All of these rules are in one file,
[`period.rs`](../crates/smr-game/src/period.rs). They work on every map, and with engines and maps from mods.

### Lights

| Years | Towns | Trains |
|---|---|---|
| until 1850 | Few dim windows with candles and oil lamps. Hardly any street lamps. | A lantern on the engine, oil lamps in the cars. |
| 1850 to 1890 | More windows, warm gas light in the streets. Villages are some years behind. | Europe: small oil lamps. America: one large oil lamp with a mirror. Gas light in the cars from the 1870s. |
| 1890 to 1930 | Brighter gas light and the first electric light. | America: arc lamps on new engines from about 1900, electric bulbs from 1917. Europe: still oil. Electric light in the cars after 1900. |
| from 1930 | Almost everything is electric, whiter and reaches farther. | Europe: bulbs from the 1920s. Britain: small oil lamps until the end of steam. Sealed beam headlights from the 1950s. |

An old engine that is still running gets newer lamps after about 20 years.

### Streets

- Streets start as earth. Then come broken stone, and later paving stones with pavements and kerbs. The centres of large towns are first.
- Europe gets paved streets earlier and keeps the stones in its old towns.
- America gets brick streets from the 1870s.
- Asphalt starts in the 1870s in the largest cities.
- The stone fits the region: for example grey granite in Britain, yellowish sandstone in France, wooden planks in the Northwest of the
  U.S. Maps that are not a real place use the rules of their continent.

### What is researched and what is estimated

The dates come from historical sources and are rounded. Where no reliable source was found, the weaker light was chosen. The colours of the
stones, the width of the pavements and the share of paved streets in each year are estimates.

## How each part works

All files are in `crates/smr-game/src`.

| Part | How it works | File |
|---|---|---|
| Lit windows | The game has a mask for each building that shows which parts reflect. Only the window panes do, so the mask tells where the windows are. Each window gets its own number, which decides whether it is lit. Many houses use the same part of their texture on every floor, so each piece of wall has a number too. Otherwise the same windows would be lit on all floors. | `panes.rs` |
| Light on the streets | Each town has one small image of its light, seen from above. It is drawn onto the ground and recalculated when the town changes. Walls block the light. | `streets.rs` |
| Street lamps | Their number depends on the year and the size of the town. From far away each lamp is drawn as a small point. | `lanterns.rs` |
| Headlights | A table says where the lamps are on each engine. The table and the look of a lamp are by Kevin Hallmark. The light follows the track. | `engine_lamps.rs`, `headlights.rs` |
| Signals | Red when a train is in the block, green when it is free, as in the original. After dark they glow. | `headlights.rs` |
| Red lamps at track ends | Only where a track ends at a station. | `headlights.rs` |
| Lights in cars | The position of each window is read from the model, so the light falls on the ground in front of it. Empty cars are dark. Oil and gas light flickers by about 5 %, electric light does not. | `wagons.rs`, `meshes.rs`, `headlights.rs` |
| Evening and morning colours | The low sun only colours what it reaches. Evenings are golden, mornings pale, and shadows are cooler. | `optics.glsl`, `atmosphere.rs` |
| Streets and pavements | One image of the whole map stores the distance from each point to the next house. The ground shader uses it to draw pavement, kerb and street. Only towns that changed are recalculated. | `paving.rs` |
| Trees | Number, height and colour depend on the landscape around the town. The models are the trees of the map. | `avenues.rs` |
| Chimney smoke | Chimneys are found in the shape of each model. There is more smoke in the evening and in cold weather, and all smoke follows the same wind. | `chimneys.rs`, `fx.rs` |
| Larger city centres | Houses get a little taller towards the centre, and landmarks are larger. No house is added. | `towns.rs`, `cities.rs` |
| Longer station footbridges | The footbridge is made longer, by up to six tracks, when more tracks run beside the station. If a track runs through a station building, the building is drawn beside it. Up to three houses are then left out of the picture. | `stands.rs` |
| Dark report pages | Light areas are drawn dark and dark text is drawn light. Portraits and the colours of the railroads stay. | `glass.rs` |

The mod contains no files of the original game and no new textures. Everything is calculated while the game runs.

## How this was made

The remake is by gluchy1 and its contributors. Dynamic lighting, weather and optics are by Kevin Hallmark.

For the additions described here, the direction, the artistic choices and the play testing are by Adraxan. The code was written by Claude,
an AI by Anthropic. Gemini, an AI by Google, reviewed the code, pictures and films and found many of the bugs, but wrote none of the code.
No picture was made by an AI.
