//! What gave light in which year: the lamps of the trains and the windows of the towns. The years
//! and what is known of them: `docs/night.md`.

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

pub fn lamps(built: i32, now: i32, europe: bool) -> Lamps {
    const BEAM: &[(f32, f32, f32)] = &[(-0.55, 0.24, 0.5), (0.55, 0.24, 0.5)];
    const THREE: &[(f32, f32, f32)] = &[(-0.55, 0.24, 0.6), (0.55, 0.24, 0.6), (0.0, 0.72, 0.6)];
    const LANTERN: &[(f32, f32, f32)] = &[(0.0, 0.3, 0.4)];
    const ONE: &[(f32, f32, f32)] = &[(0.0, 0.7, 0.9)];
    let (oil, electric, sealed) = ([1.0, 0.62, 0.28], [1.0, 0.84, 0.6], [1.0, 0.93, 0.8]);
    let year = built.max(now - KEPT);
    let (color, glow, beam, reach, at) = match (year, europe) {
        (..1840, _) => (oil, 0.55, 0.14, 1.0, LANTERN),
        // signals to be seen by, that hardly light the track
        (..1920, true) => (oil, 0.8, 0.27, 1.8, BEAM),
        (..1957, true) => (electric, 0.85, 0.4, 2.2, BEAM),
        (_, true) => (sealed, 1.0, 0.75, 3.4, THREE),
        // one large lamp with a mirror, to see by
        (..1905, false) => (oil, 0.85, 0.42, 2.4, ONE),
        (..1935, false) => (electric, 1.0, 0.7, 3.4, ONE),
        (_, false) => (sealed, 1.0, 0.85, 4.2, ONE),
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
        (1850, [0.26, 0.145, 0.055, 0.22, 72.0, 0.15]),
        (1880, [0.33, 0.2, 0.085, 0.36, 85.0, 0.4]),
        (1910, [0.36, 0.23, 0.105, 0.5, 95.0, 0.62]),
        (1935, [0.37, 0.25, 0.122, 0.6, 98.0, 0.82]),
        (1970, [0.38, 0.265, 0.138, 0.7, 100.0, 1.0]),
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

/// Stone and pavements begin in the middle of the large towns. Europe has them early, and keeps the
/// stones of its old towns; America lays granite blocks, from the seventies on much brick, and then
/// more asphalt. That starts with a few streets of the capitals, about 1870 to 1877.
pub fn paving(year: i32, europe: bool) -> Laid {
    let from = |first: i32, last: i32| ((year - first) as f32 / (last - first) as f32).clamp(0.0, 1.0);
    if europe {
        Laid {
            stones: 0.45 + 0.5 * from(1828, 1900),
            walks: 0.15 + 0.75 * from(1828, 1910),
            asphalt: 0.55 * from(1876, 1955),
            color: [0.150, 0.130, 0.098],
        }
    } else {
        let brick = 0.6 * from(1875, 1900);
        let mix = |stone: f32, red: f32| stone + (red - stone) * brick;
        Laid {
            stones: 0.1 + 0.75 * from(1835, 1905),
            walks: 0.05 + 0.85 * from(1835, 1910),
            asphalt: 0.95 * from(1875, 1950),
            color: [mix(0.145, 0.20), mix(0.128, 0.092), mix(0.100, 0.060)],
        }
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
        (1830, [0.72, 0.43, 0.16]),
        (1870, [0.82, 0.52, 0.22]),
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
        for europe in [true, false] {
            let all = [1700, 1828, 1869, 1900, 1930, 1981].map(|y| paving(y, europe));
            assert!(
                all.windows(2).all(|w| [|p: Laid| p.stones, |p: Laid| p.walks, |p: Laid| p.asphalt]
                    .iter()
                    .all(|of| of(w[0]) <= of(w[1]) && of(w[1]) <= 1.0)),
                "{all:?}"
            );
        }
        assert!(paving(1869, true).stones > paving(1869, false).stones);
        // nowhere before the first in the capitals, and old towns keep their stones
        assert_eq!((paving(1869, true).asphalt, paving(1869, false).asphalt), (0.0, 0.0));
        assert!(paving(1981, true).asphalt < 0.6);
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
        for europe in [true, false] {
            let beams: Vec<f32> = [1830, 1869, 1930, 1960].map(|y| lamps(y, y, europe).beam).to_vec();
            assert!(beams.is_sorted(), "{beams:?}");
        }
        // an old engine still running gets new lamps
        assert_eq!(lamps(1852, 1980, true), lamps(1960, 1960, true));
        assert_eq!(lamps(1957, 1957, true).at.len(), 3);
        let share: Vec<f32> = [1700, 1830, 1869, 1885, 1950, 2100].map(|y| windows(y)[0][3]).to_vec();
        assert!(share.is_sorted(), "{share:?}");
    }

    #[test]
    fn chimneys_smoke_most_in_the_years_of_coal() {
        assert_eq!((smoke(1900), smoke(1700), smoke(2100)), (1.0, 0.75, 0.25));
        assert!(smoke(1850) > 0.75 && smoke(1960) < 0.5 && smoke(1945) > smoke(1960));
    }
}
