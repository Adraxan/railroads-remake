# Animals

Herds of cattle and sheep graze around the towns. Wolves and bears live at the edges of the woods.

- **Switch:** Options, tab "Style", "Animals". On in a new installation, off in one that already has settings.
- **Code:** `animals.rs` (places, movement, drawing), `period.rs` (`animals`: how many in which year and region), `main.rs` (`live`, `draw_animals`), `render_model.rs` (`repaint`), `options.rs`.
- **Saves:** nothing is added. The places follow from the map, so they are the same after loading.

## What they do

| | Where | How many together | Movement |
|---|---|---|---|
| Cattle | meadows near towns | 4 to 8 | graze and look around, rest now and then, each at its own time |
| Sheep | meadows near towns | 6 to 12 | the same |
| Wolves | edges of woods, far from towns, works and herds | 2 to 4 | run from moving trains, later go home |
| Bears | the same | 1 | the same |

Animals in the way of a new track disappear.

They are drawn up to 14,000 units from the camera, so they are there at every normal zoom. Until 2027-01-01 it was 5,200, and they
appeared only when zoomed in.

## Sounds

- Cattle and sheep call now and then, with the game's own quiet sounds from its farms. Nothing new was recorded.
- A call comes from a real animal of the herd: left, right, near or far. From high up it is quieter, from 1,700 units on it is silent.
- A whole herd calls every 7 to 19 seconds. Few animals call up to three times less often, at night all call four times less often.
- **Switch:** the same as the animals. **Loudness:** the slider for sound effects.
- **Code:** `animalsound.rs`. `SMR_ANIMALS=1` prints each call.

## The models

All four are the game's own models. The game has cattle and sheep only in groups of three at its farms; here each of the three stands by
itself. Copies of the game's pictures are recoloured while the game runs: lighter and dark sheep, red and brown cattle
with more spots on some, a greyer wolf. No file
of the game is changed.

## The year and the region decide

Researched:

- Britain: no wolves or bears, gone long before the railway.
- Germany: last bear shot in 1835, last wolf in 1904.
- France: wolves common in the 19th century, gone as a breeding animal in the 1930s.
- United States: wolves gone in the Northeast by the late 1800s, in the Northwest by about 1935, nearly everywhere else by about 1950.
- California: last grizzly bear in the early 1920s.

Estimated: all numbers in between, the Balkans and the rest of Europe, the bears of each American region, and how many herds are sheep.

Sources: [USGS on wolves](https://www.usgs.gov/publications/extermination-and-recovery-red-wolf-and-grey-wolf-contiguous-united-states),
[Yellowstone](https://www.nps.gov/yell/learn/historyculture/wolf-management.htm),
[International Wolf Center](https://wolf.org/?p=39755),
[French report on wolves](https://www.vie-publique.fr/sites/default/files/rapport/pdf/994000391.pdf),
[USGS on grizzly bears](https://www.usgs.gov/publications/extirpations-grizzly-bears-contiguous-united-states-america-1850-2000),
[California's grizzlies](https://www.outdoorlife.com/conservation/last-grizzly-bears-california/).

## Known limits

- Wolves and bears are silent: the game has no sounds of them.
- Far from the camera (14,000 units and more) the animals stand still. Still farther out they shrink away one by one, where they are about a dot large.
- Cattle and sheep do not walk: the game has no such movement for them.
- There are no birds, deer, horses or bison yet: the game has no models for them.
- Start the game with `SMR_ANIMALS=1` to print the place of every animal to the log.
