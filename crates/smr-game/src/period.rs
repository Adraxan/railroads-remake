//! What gave light in which year: the lamps of the trains and the windows of the towns. The years
//! and what is known of them: `docs/night.md`.

use smr_game::animals::Fauna;
use smr_game::paving::Laid;

/// The lamps an engine has in front.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Lamps {
    pub color: [f32; 3],
    /// How bright the lamps are to look at, and the light they throw on the track.
    pub glow: f32,
    pub beam: f32,
    /// How far that goes, in lengths of the engine.
    pub reach: f32,
    /// Where they are: aside, in halves of its width, and up, in heights; and their size.
    pub at: &'static [(f32, f32, f32)],
}

/// An engine is given better lamps in time: it has those that were new so many years ago at least.
const KEPT: i32 = 20;

///
/// Colours as the eye that is used to the night sees them: oil burns at about 2000 kelvin, the first bulbs
/// at 2400, arc light between its coals at 3800, sealed beams at 3000 and very bright.
pub fn lamps(built: i32, now: i32, region: Region) -> Lamps {
    const BEAM: &[(f32, f32, f32)] = &[(-0.55, 0.24, 0.5), (0.55, 0.24, 0.5)];
    const THREE: &[(f32, f32, f32)] = &[(-0.55, 0.24, 0.6), (0.55, 0.24, 0.6), (0.0, 0.72, 0.6)];
    const LANTERN: &[(f32, f32, f32)] = &[(0.0, 0.3, 0.4)];
    const ONE: &[(f32, f32, f32)] = &[(0.0, 0.7, 0.9)];
    let (oil, bulb, arc, sealed) = ([1.0, 0.66, 0.3], [1.0, 0.79, 0.48], [1.0, 0.9, 0.74], [1.0, 0.9, 0.7]);
    let europe = !region.american();
    let year = built.max(now - KEPT);
    let (color, glow, beam, reach, at) = match (year, europe) {
        // in Britain lamps told what kind of train it was, as long as there was steam, and lit nothing
        (1840..1968, true) if region == Region::Britain => (oil, 0.9, 0.24, 1.3, BEAM),
        (..1840, _) => (oil, 0.75, 0.24, 1.2, LANTERN),
        // signals to be seen by, that hardly light the track
        (..1920, true) => (oil, 1.0, 0.54, 2.2, BEAM),
        (..1957, true) => (bulb, 1.0, 0.8, 3.0, BEAM),
        (_, true) => (sealed, 1.0, 0.95, 3.8, THREE),
        // one large lamp with a mirror, to see by
        (..1900, false) => (oil, 1.0, 0.66, 2.6, ONE),
        (..1917, false) => (arc, 1.0, 0.85, 3.6, ONE),
        // the law: a man has to be seen from 800 feet
        (..1940, false) => (bulb, 1.0, 0.88, 3.8, ONE),
        (_, false) => (sealed, 1.0, 1.0, 4.4, ONE),
    };
    Lamps { color, glow, beam, reach, at }
}

/// The windows of a year: the darkest and the lightest colour with the part of them that is lit
/// late in the evening, and how bright they are.
pub fn windows(year: i32) -> [[f32; 4]; 2] {
    const YEARS: [(i32, [[f32; 4]; 2]); 5] = [
        // candles and oil
        (1830, [[1.0, 0.46, 0.14, 0.22], [1.0, 0.58, 0.24, 0.6]]),
        // kerosene and gas
        (1870, [[1.0, 0.5, 0.17, 0.36], [1.0, 0.67, 0.33, 0.78]]),
        // brighter gas, the first bulbs
        (1900, [[1.0, 0.57, 0.23, 0.44], [1.0, 0.78, 0.46, 0.9]]),
        // electric
        (1930, [[1.0, 0.65, 0.33, 0.52], [1.0, 0.86, 0.6, 1.0]]),
        (1970, [[1.0, 0.73, 0.43, 0.6], [1.0, 0.95, 0.84, 1.0]]),
    ];
    let k = YEARS.iter().position(|y| y.0 > year).unwrap_or(YEARS.len());
    let (Some(a), Some(b)) = (k.checked_sub(1).map(|k| YEARS[k]), YEARS.get(k)) else {
        return YEARS[k.min(YEARS.len() - 1)].1;
    };
    let t = (year - a.0) as f32 / (b.0 - a.0) as f32;
    std::array::from_fn(|i| std::array::from_fn(|j| a.1[i][j] + (b.1[i][j] - a.1[i][j]) * t))
}

/// How many of the chimneys smoke, as a part of the most there ever were: wood and coal from the
/// start, most from about 1870 to 1930, then central heating, gas and oil.
pub fn smoke(year: i32) -> f32 {
    const YEARS: [(i32, f32); 5] = [(1830, 0.75), (1870, 1.0), (1930, 1.0), (1960, 0.45), (1990, 0.25)];
    let k = YEARS.iter().position(|y| y.0 > year).unwrap_or(YEARS.len());
    match (k.checked_sub(1).map(|k| YEARS[k]), YEARS.get(k)) {
        (Some(a), Some(b)) => a.1 + (b.1 - a.1) * (year - a.0) as f32 / (b.0 - a.0) as f32,
        _ => YEARS[k.min(YEARS.len() - 1)].1,
    }
}

/// The light in the streets of a town: that of its lamps and what falls out of the windows.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Streets {
    pub color: [f32; 3],
    /// The part of the places in front of the houses that have light.
    pub share: f32,
    /// How far it goes.
    pub reach: f32,
    /// How much the lamps melt into one glow over the town, and how little single ones stand out.
    pub aura: f32,
}

/// Oil and a few gas lamps at first (Berlin has gas since 1826), gas in every town by and by,
/// electric light from the eighties on, first where many live. Bulbs are warm as well; the more lamps
/// there are, the more the town glows as a whole.
pub fn streets(year: i32, houses: usize) -> Streets {
    const YEARS: [(i32, [f32; 6]); 6] = [
        (1828, [0.2, 0.1, 0.035, 0.1, 60.0, 0.05]),
        (1850, [0.23, 0.125, 0.044, 0.22, 66.0, 0.15]),
        (1880, [0.26, 0.15, 0.058, 0.36, 72.0, 0.4]),
        (1910, [0.29, 0.178, 0.076, 0.5, 82.0, 0.62]),
        (1935, [0.33, 0.206, 0.088, 0.6, 92.0, 0.82]),
        (1970, [0.36, 0.24, 0.115, 0.7, 100.0, 1.0]),
    ];
    // a village is some years behind a city
    let year = year - (20.0 * (1.0 - houses as f32 / 40.0).clamp(0.0, 1.0)) as i32;
    let k = YEARS.iter().position(|y| y.0 > year).unwrap_or(YEARS.len());
    let [r, g, b, share, reach, aura] = match (k.checked_sub(1).map(|k| YEARS[k]), YEARS.get(k)) {
        (Some(a), Some(b)) => {
            let t = (year - a.0) as f32 / (b.0 - a.0) as f32;
            std::array::from_fn(|i| a.1[i] + (b.1[i] - a.1[i]) * t)
        }
        _ => YEARS[k.min(YEARS.len() - 1)].1,
    };
    Streets { color: [r, g, b], share, reach, aura }
}

/// The part of the world a map shows, as far as its streets differ. Sources in HISTORY.md.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Region {
    Britain,
    France,
    Germany,
    Balkans,
    Northeast,
    Midwest,
    Northwest,
    Southwest,
    /// Invented land and maps of mods, by the engines sold there.
    Europe,
    America,
}

impl Region {
    pub fn american(self) -> bool {
        use Region::*;
        matches!(self, Northeast | Midwest | Northwest | Southwest | America)
    }

    /// By what the game calls most of the towns, so other maps with them are right too.
    pub fn of(world: &smr_game::world::World) -> Self {
        Self::by(world.cities.iter().map(|c| c.tag.as_str()), world.europe)
    }

    fn by<'a>(towns: impl Iterator<Item = &'a str> + Clone, europe: bool) -> Self {
        const TOWNS: [(&str, Region); 9] = [
            ("TAG_UK_", Region::Britain),
            ("TAG_FRANCE_", Region::France),
            ("TAG_GERMANY_", Region::Germany),
            ("TAG_MP_03_", Region::Balkans),
            ("TAG_US_NORTHEAST_", Region::Northeast),
            ("TAG_US_MIDWEST_", Region::Midwest),
            ("TAG_US_NORTHWEST_", Region::Northwest),
            ("TAG_US_SOUTHWEST_", Region::Southwest),
            ("TAG_US_EAST_", Region::Northeast),
        ];
        let all = towns.clone().count();
        let most = TOWNS.iter().find(|t| 2 * towns.clone().filter(|n| n.starts_with(t.0)).count() > all);
        most.map_or(if europe { Self::Europe } else { Self::America }, |t| t.1)
    }
}

/// How many animals there are, as parts of the most there ever were, and how many of the herds are sheep.
/// Wolves and bears went as the land was settled; what is known of it is in `docs/animals.md`.
pub fn animals(year: i32, region: Region) -> Fauna {
    use Region::*;
    let between = |all: &[(i32, f32)]| {
        let k = all.iter().position(|y| y.0 > year).unwrap_or(all.len());
        match (k.checked_sub(1).map(|k| all[k]), all.get(k)) {
            (Some(a), Some(b)) => a.1 + (b.1 - a.1) * (year - a.0) as f32 / (b.0 - a.0) as f32,
            _ => all[k.min(all.len() - 1)].1,
        }
    };
    const NONE: &[(i32, f32)] = &[(0, 0.0)];
    let (wolves, bears, sheep): (&[_], &[_], f32) = match region {
        // none since long before
        Britain => (NONE, NONE, 0.65),
        France => (&[(1830, 0.6), (1880, 0.25), (1930, 0.0)], NONE, 0.4),
        // the last bear 1835, the last wolf 1904
        Germany => (&[(1830, 0.35), (1850, 0.1), (1904, 0.0)], NONE, 0.35),
        Europe => (&[(1830, 0.5), (1900, 0.1), (1930, 0.0)], &[(1830, 0.1), (1870, 0.0)], 0.4),
        Balkans => (&[(1830, 0.9), (1950, 0.5)], &[(1830, 0.7), (1950, 0.4)], 0.7),
        Northeast => (&[(1830, 0.5), (1890, 0.0)], &[(1830, 0.7), (1900, 0.3)], 0.3),
        Midwest => (&[(1830, 1.0), (1900, 0.3), (1950, 0.0)], &[(1830, 0.5), (1880, 0.15)], 0.15),
        Northwest => (&[(1830, 1.0), (1900, 0.5), (1935, 0.0)], &[(1830, 1.0), (1920, 0.6)], 0.25),
        Southwest => (&[(1830, 0.8), (1900, 0.3), (1950, 0.0)], &[(1830, 0.6), (1925, 0.3)], 0.25),
        America => (&[(1830, 0.9), (1900, 0.3), (1940, 0.0)], &[(1830, 0.8), (1920, 0.4)], 0.25),
    };
    Fauna { wolves: between(wolves), bears: between(bears), sheep }
}

/// Stone and pavements begin in the middle of the large towns. Europe has them early, and keeps the
/// stones of its old towns; America lays granite blocks, from the seventies on much brick, and then
/// more asphalt. That starts with a few streets of the capitals, about 1870 to 1877. Each region takes
/// the stone it has near by.
pub fn paving(year: i32, region: Region) -> Laid {
    use Region::*;
    let from = |first: i32, last: i32| ((year - first) as f32 / (last - first) as f32).clamp(0.0, 1.0);
    let mix = |a: [f32; 3], b: [f32; 3], t: f32| std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t);
    const GRANITE: [f32; 3] = [0.145, 0.128, 0.100];
    const BRICK: [f32; 3] = [0.20, 0.092, 0.060];
    const PLANKS: [f32; 3] = [0.165, 0.122, 0.076];
    const CONCRETE: [f32; 3] = [0.272, 0.246, 0.196];
    let europe = Laid {
        stones: 0.45 + 0.5 * from(1828, 1900),
        walks: 0.15 + 0.75 * from(1828, 1910),
        asphalt: 0.55 * from(1876, 1955),
        color: [0.150, 0.130, 0.098],
        flags: [0.285, 0.24, 0.17],
        broken: [0.205, 0.178, 0.132],
        earth: [0.17, 0.12, 0.072],
    };
    let america = Laid {
        stones: 0.1 + 0.75 * from(1835, 1905),
        walks: 0.05 + 0.85 * from(1835, 1910),
        asphalt: 0.95 * from(1875, 1950),
        color: mix(GRANITE, BRICK, 0.6 * from(1875, 1900)),
        ..europe
    };
    match region {
        Europe => europe,
        America => america,
        // granite from Scotland in the roads, buff York stone beside them
        Britain => Laid {
            stones: 0.5 + 0.45 * from(1828, 1880),
            walks: 0.25 + 0.68 * from(1828, 1900),
            asphalt: 0.6 * from(1869, 1955),
            color: [0.136, 0.130, 0.116],
            flags: [0.292, 0.244, 0.160],
            ..europe
        },
        // yellowish sandstone from Fontainebleau
        France => Laid { color: [0.176, 0.149, 0.101], flags: [0.262, 0.236, 0.186], ..europe },
        // granite slabs from Silesia and Lusatia in the pavements
        Germany => Laid { flags: [0.272, 0.240, 0.184], ..europe },
        // stones out of the rivers from 1824, set ones from 1864 and only in the main streets
        Balkans => Laid {
            stones: 0.1 + 0.15 * from(1824, 1860) + 0.45 * from(1864, 1930),
            walks: 0.05 + 0.6 * from(1864, 1930),
            asphalt: 0.45 * from(1895, 1955),
            color: [0.158, 0.138, 0.108],
            flags: [0.268, 0.234, 0.176],
            earth: [0.182, 0.132, 0.082],
            ..europe
        },
        // granite blocks, bluestone beside them, less brick
        Northeast => Laid {
            stones: 0.2 + 0.68 * from(1835, 1900),
            walks: 0.12 + 0.8 * from(1835, 1905),
            color: mix([0.140, 0.130, 0.112], BRICK, 0.25 * from(1880, 1900)),
            flags: mix([0.205, 0.206, 0.190], CONCRETE, 0.6 * from(1900, 1940)),
            ..america
        },
        // blocks of wood from 1857 until brick came, planks to walk on
        Midwest => Laid {
            color: mix(PLANKS, BRICK, 0.85 * from(1880, 1900)),
            flags: mix([0.225, 0.175, 0.112], CONCRETE, from(1880, 1910)),
            ..america
        },
        // planks, from about 1890 on brick, basalt and sandstone
        Northwest => Laid {
            stones: 0.05 + 0.7 * from(1850, 1910),
            walks: 0.05 + 0.8 * from(1850, 1915),
            color: mix(PLANKS, [0.152, 0.104, 0.080], from(1885, 1905)),
            flags: mix([0.225, 0.175, 0.112], CONCRETE, from(1890, 1915)),
            earth: [0.150, 0.110, 0.070],
            ..america
        },
        // dust until 1887, then a little granite and soon asphalt
        Southwest => Laid {
            stones: -0.3 + 0.55 * from(1884, 1925),
            walks: 0.02 + 0.8 * from(1870, 1930),
            asphalt: 0.9 * from(1887, 1950),
            color: GRANITE,
            flags: mix([0.240, 0.190, 0.124], CONCRETE, from(1890, 1915)),
            broken: [0.226, 0.188, 0.132],
            earth: [0.212, 0.160, 0.100],
        },
    }
}

/// How bright the lenses of signals are at night: an oil lamp behind coloured glass, electric from
/// about 1905 on.
pub fn signals(year: i32) -> f32 {
    0.6 + 0.4 * ((year - 1890) as f32 / 30.0).clamp(0.0, 1.0)
}

/// How uneven the lamps in the cars burn, from window to window, and how much each flickers: oil and
/// gas a little, electric light not at all.
pub fn burns(year: i32) -> [f32; 2] {
    let electric = ((year - 1895) as f32 / 30.0).clamp(0.0, 1.0);
    [0.16 - 0.1 * electric, 0.05 * (1.0 - electric)]
}

/// The lamps in the cars, by which one sees the people in them: oil at first, gas from the seventies
/// on, electric after 1900.
pub fn cars(year: i32) -> [f32; 3] {
    const YEARS: [(i32, [f32; 3]); 6] = [
        (1830, [0.4, 0.23, 0.08]),
        (1870, [0.55, 0.34, 0.14]),
        (1890, [0.9, 0.59, 0.27]),
        (1910, [0.96, 0.67, 0.35]),
        (1935, [1.02, 0.74, 0.48]),
        (1960, [1.05, 0.87, 0.74]),
    ];
    let k = YEARS.iter().position(|y| y.0 > year).unwrap_or(YEARS.len());
    let (Some(a), Some(b)) = (k.checked_sub(1).map(|k| YEARS[k]), YEARS.get(k)) else {
        return YEARS[k.min(YEARS.len() - 1)].1;
    };
    let t = (year - a.0) as f32 / (b.0 - a.0) as f32;
    std::array::from_fn(|i| a.1[i] + (b.1[i] - a.1[i]) * t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn streets_get_more_light_and_cities_first() {
        let all: Vec<Streets> = [1700, 1828, 1869, 1900, 1930, 1981].map(|y| streets(y, 100)).to_vec();
        assert!(all.windows(2).all(|w| w[0].share <= w[1].share && w[0].color[1] <= w[1].color[1] && w[0].reach <= w[1].reach), "{all:?}");
        assert!(streets(1869, 5).share < streets(1869, 100).share);
    }

    #[test]
    fn streets_are_laid_by_and_by() {
        use Region::*;
        for region in [Britain, France, Germany, Balkans, Northeast, Midwest, Northwest, Southwest, Europe, America] {
            let all = [1700, 1828, 1869, 1900, 1930, 1981].map(|y| paving(y, region));
            assert!(
                all.windows(2).all(|w| [|p: Laid| p.stones, |p: Laid| p.walks, |p: Laid| p.asphalt]
                    .iter()
                    .all(|of| of(w[0]) <= of(w[1]) && of(w[1]) <= 1.0)),
                "{region:?} {all:?}"
            );
            // nowhere before the first in the capitals, 1869
            assert_eq!(paving(1869, region).asphalt, 0.0, "{region:?}");
            // stone, earth and gravel: no colour out of place, and a pavement lighter than the road
            for l in all {
                assert!([l.color, l.flags, l.broken, l.earth].iter().flatten().all(|c| (0.05..0.31).contains(c)), "{region:?} {l:?}");
                assert!(l.flags[1] > l.color[1], "{region:?} {l:?}");
            }
        }
        assert!(paving(1869, Europe).stones > paving(1869, America).stones);
        assert!(paving(1869, Northeast).stones > paving(1869, Southwest).stones);
        // old towns keep their stones
        assert!(paving(1981, Germany).asphalt < 0.6);
    }

    #[test]
    fn a_region_is_known_by_its_towns() {
        let of = |names: &[&str], europe| Region::by(names.iter().copied(), europe);
        assert_eq!(of(&["Metropolis", "TAG_UK_NAME_LONDON", "TAG_UK_NAME_POOLE"], true), Region::Britain);
        assert_eq!(of(&["TAG_US_NORTHEAST_NAME_BALTIMORE"], false), Region::Northeast);
        assert_eq!((of(&["TAG_MP01_NAME_ALEXIA"], false), of(&[], true)), (Region::America, Region::Europe));
    }

    #[test]
    fn cars_get_brighter_and_whiter() {
        let c = [1828, 1869, 1900, 1930, 1981].map(cars);
        assert!(
            c.windows(2).all(|w| w[0].iter().sum::<f32>() < w[1].iter().sum::<f32>() && w[0][2] / w[0][0] < w[1][2] / w[1][0]),
            "{c:?}"
        );
    }

    #[test]
    fn light_gets_better_with_the_years() {
        for region in [Region::Germany, Region::Britain, Region::Midwest] {
            let beams: Vec<f32> = [1830, 1869, 1930, 1975].map(|y| lamps(y, y, region).beam).to_vec();
            assert!(beams.is_sorted(), "{beams:?}");
        }
        // an old engine still running gets new lamps
        assert_eq!(lamps(1852, 1980, Region::France), lamps(1960, 1960, Region::France));
        assert_eq!(lamps(1957, 1957, Region::Germany).at.len(), 3);
        let share: Vec<f32> = [1700, 1830, 1869, 1885, 1950, 2100].map(|y| windows(y)[0][3]).to_vec();
        assert!(share.is_sorted(), "{share:?}");
    }

    #[test]
    fn chimneys_smoke_most_in_the_years_of_coal() {
        assert_eq!((smoke(1900), smoke(1700), smoke(2100)), (1.0, 0.75, 0.25));
        assert!(smoke(1850) > 0.75 && smoke(1960) < 0.5 && smoke(1945) > smoke(1960));
    }
}
