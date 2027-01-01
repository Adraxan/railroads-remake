# Nights, signals and smoked glass

What this version adds to Extended. All of it is only for the eye: the rules, the saves and the simulation are untouched, and with the
options off the game looks as before.

| What | Where to turn it on |
|---|---|
| Moonlit nights | **Options → Atmosphere**: choose night, or a day of 3, 10 or 30 minutes; **Dynamic Lighting** |
| Lit windows, light in the streets, headlights, lamps in the cars, shining signals | **Options → Style → Lights at Night** |
| Report pages of dark glass that show the map | **Options → Style → Dark Report Pages** |
| Streets, trees, smoke and grander cities | **Options → Style → Detailed Towns** |

## Light follows the year

Everything that shines is looked up by the year of the game and the continent of the map, in
[`period.rs`](../crates/smr-game/src/period.rs). It works on every map and with engines and maps of mods.

| Years | Towns | Trains |
|---|---|---|
| to 1850 | few dim windows, candles and oil; hardly a lamp in the streets | a lantern; oil lamps in the cars |
| 1850 to 1890 | more windows, warm gas light in front of the houses, villages some years behind | Europe: small oil lamps to be seen by. America: one large oil lamp with a mirror. Gas in the cars from the seventies |
| 1890 to 1930 | brighter gas and the first electric light | America: arc light on new engines from about 1900, bulbs from 1917, strong enough to see a man at 800 feet. Europe: still oil. Electric light in the cars after 1900 |
| from 1930 | nearly all electric, whiter and farther | Europe: bulbs from the twenties. Britain: small oil lamps that tell the kind of train, to the end of steam. Sealed beams from the fifties |

An old engine that still runs is given newer lamps after some twenty years. The dates are rounded, and where nothing certain was found the
gentler light was chosen.

## Streets and cities by the year and the region
The option "Detailed Towns" gives the towns streets, trees, lanterns and smoking chimneys, and lets the large ones show their rank: the
houses rise a little towards the middle, the landmark is larger and has a wider pavement of its own. Where the houses stand and all of the game
stays as it was.

Each region has the stone it had near by (`period::Region`, told by the game's own names of the towns): grey granite and York stone in
Britain, yellowish sandstone in France, granite and bluestone in the Northeast of the U.S., blocks of wood and then brick in the Midwest,
planks in the Northwest, dust in the Southwest. Sources say which stone it was; the colours are estimates. Invented maps follow their
continent.

Streets begin as earth. Broken stone comes first, then set stones and pavements with a kerb, from the middle of the large towns outwards.
Europe has them earlier and keeps the stones of its old towns; America gets brick from the 1870s on. Asphalt starts in the 1870s with the
first streets of the largest cities. The shares by year are in `period::paving`; how wide a pavement is (about a fifth of the way between
two houses) is an estimate.

## How it is drawn
- **Pavements.** One picture of the whole map knows how far it is from each spot to the next house (`paving.rs`), and the shader of the
  ground draws pavement, kerb, gutter and street from it. Only towns that change are drawn anew.

- **Windows.** The masks of what mirrors on a building are black but for its panes, so they tell where light can come from. Every window
  gets a number of its own there, by which some are lit and others dark ([`panes.rs`](../crates/smr-game/src/panes.rs)).
- **Streets.** Every town has one small picture of the light in front of its houses, seen from above, that is laid on the ground
  ([`streets.rs`](../crates/smr-game/src/streets.rs)). Nothing gets through a wall, and a slope beyond the houses stays dark.
- **Signals.** Red while a train is in the block, green when it is free, as before. Their lenses shine after dark, with a faint glow
  ([`headlights.rs`](../crates/smr-game/src/headlights.rs)).
- **Headlights.** Each engine has its lamps where its model has them; the table and the look of a lamp are Kevin Hallmark's
  ([`engine_lamps.rs`](../crates/smr-game/src/engine_lamps.rs)). Oil is yellow, a bulb warm, arc light nearly white.
- **Ends of tracks.** A red lamp burns over the block where a track ends at a station; a siding in the fields has none.
- **Cars.** The lit windows of the cars shine over the moonlight, and empty ones are dark. The place and width of each window
  is read from the model, so its light falls on the ground right in front of it. Oil and gas flicker by about a twentieth, each window in
  its own time; electric light does not.
- **Evening and morning.** The low sun colours only what it reaches, the shadows turn cool; an evening is golden, a morning pale
  ([`optics.glsl`](../crates/smr-game/src/optics.glsl)). Part of "Lights at Night".
- **Lanterns.** They stand along the streets by the year and the size of the town ([`lanterns.rs`](../crates/smr-game/src/lanterns.rs));
  from afar each is only a small point, and from above its roof hides the light. They light the walls beside them and shine into the shadows of the moon.
- **Trees.** How many, how tall and in what green follows the country around the town ([`avenues.rs`](../crates/smr-game/src/avenues.rs)).
- **Smoke.** Chimneys smoke more in the evening and in the cold, and the wind turns and calms down in the course of the day
  ([`chimneys.rs`](../crates/smr-game/src/chimneys.rs)).
- **Glass.** As much of the map is seen through the pages at night as by day; they only get a little darker
  ([`glass.rs`](../crates/smr-game/src/glass.rs)).

No file of the original game is changed or included, and no picture was added: all of it is worked out while the game runs.

## How this was made

The remake itself is by gluchy1 and its contributors. Dynamic lighting, weather and optics are by Kevin Hallmark
([pull request 123](https://github.com/gluchy1/railroads-remake/pull/123)).

For the additions described here, the direction, the artistic choices and the play testing are by Adraxan. The code was written by Claude,
an AI by Anthropic. Gemini, an AI by Google, reviewed the code, pictures and films, and found a good part of the bugs; it wrote none of the
code. No picture was made by an AI.
