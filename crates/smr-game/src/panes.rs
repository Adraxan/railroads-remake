//! Windows lit at night. The masks of what mirrors on a town's buildings are black but for the
//! panes, so they tell where light can come from. Every window gets a number of its own there, by
//! which some are lit and others dark.

use crate::dds::Rgba;

/// How bright a pane is in the mask at least, how far apart the panes of one window are at most,
/// how large a window is at most (the rest are gates), and how far around it its number goes.
const PANE: u8 = 45;
const BARS: i32 = 4;
const LARGEST: usize = 1100;
const AROUND: usize = 10;
/// The size of the largest masks of the game.
const USUAL: i32 = 512;

/// Add the smaller versions that are missing, down to one dot, so that the shader finds each it asks for.
fn whole(levels: &mut Vec<Rgba>) {
    while let Some(l) = levels.last().filter(|l| l.width.max(l.height) > 1) {
        let (width, height) = ((l.width / 2).max(1), (l.height / 2).max(1));
        let mut pixels = Vec::with_capacity(width * height * 4);
        for i in 0..width * height {
            let (x, y) = (i % width * 2, i / width * 2);
            let four = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(a, b)| ((y + b).min(l.height - 1) * l.width + (x + a).min(l.width - 1)) * 4);
            pixels.extend((0..4).map(|c| (four.iter().map(|at| l.pixels[at + c] as u32).sum::<u32>() / 4) as u8));
        }
        levels.push(Rgba { width, height, pixels });
    }
}

/// A mask that knows its windows as well, but hardly brighter than the stone and the dirt around them.
struct Faint {
    name: &'static str,
    /// It is as wide and high as this; another one of that name is a mod's.
    size: usize,
    /// How bright glass is in it, and how many times too dark.
    glass: std::ops::RangeInclusive<u8>,
    times: u8,
    /// Where the windows are: left, top, right, bottom.
    windows: &'static [[usize; 4]],
}

/// Those of the stations.
#[rustfmt::skip]
const FAINT: [Faint; 6] = [
    Faint {
        name: "depotus_envmsk.dds",
        size: 512,
        glass: 45..=255,
        times: 1,
        windows: &[[54, 92, 67, 119], [22, 92, 35, 119], [85, 92, 98, 119], [177, 21, 193, 46], [222, 93, 234, 118], [283, 93, 295, 118], [252, 93, 264, 118], [260, 21, 273, 47], [126, 21, 139, 47], [74, 21, 87, 47]],
    },
    Faint {
        name: "stationus_envmsk.dds",
        size: 256,
        glass: 26..=255,
        times: 4,
        windows: &[[68, 54, 80, 62], [68, 70, 80, 78], [68, 87, 80, 95], [22, 41, 33, 45], [22, 54, 33, 62], [22, 70, 33, 78], [22, 86, 33, 94], [22, 102, 33, 110], [22, 168, 33, 172], [228, 9, 236, 21], [198, 9, 205, 21], [167, 178, 173, 188], [182, 178, 188, 188], [197, 178, 203, 188]],
    },
    Faint {
        name: "terminalus_envmsk.dds",
        size: 256,
        glass: 28..=255,
        times: 3,
        windows: &[[14, 212, 19, 219], [28, 212, 33, 219], [53, 212, 58, 219], [67, 212, 72, 219], [101, 212, 106, 219], [114, 212, 119, 219], [143, 212, 148, 219], [157, 212, 162, 219], [186, 212, 191, 219], [199, 212, 204, 219]],
    },
    Faint {
        name: "depoteuro_envmsk.dds",
        size: 256,
        glass: 28..=255,
        times: 3,
        windows: &[[194, 83, 227, 104], [143, 106, 157, 120], [143, 187, 155, 199]],
    },
    Faint {
        name: "stationeuro_envmsk.dds",
        size: 512,
        glass: 26..=255,
        times: 4,
        windows: &[[20, 22, 34, 39], [52, 22, 66, 39], [85, 22, 99, 39], [267, 160, 281, 177], [297, 160, 311, 177], [327, 160, 341, 177], [329, 376, 343, 393], [398, 376, 412, 393], [329, 425, 343, 442], [398, 425, 412, 442], [141, 121, 167, 200]],
    },
    Faint {
        name: "terminaleuro_envmsk.dds",
        size: 1024,
        glass: 20..=33,
        times: 5,
        windows: &[[70, 129, 89, 159], [113, 129, 132, 159], [246, 129, 265, 159], [289, 129, 308, 159], [423, 410, 442, 442], [629, 410, 648, 442], [402, 640, 421, 672], [444, 643, 463, 672], [392, 888, 411, 916], [497, 888, 516, 916], [558, 888, 577, 916], [798, 368, 817, 401], [941, 368, 960, 401], [798, 468, 817, 501], [941, 468, 960, 501], [791, 644, 810, 670], [942, 644, 961, 670], [423, 548, 442, 606]],
    },
];

/// Leave only the windows in a mask like that, as bright as in the others. How large one can be then, if it is one.
fn clear_up(name: &str, levels: &mut Vec<Rgba>) -> Option<usize> {
    let first = levels.first_mut()?;
    let known = FAINT.iter().find(|f| f.name.eq_ignore_ascii_case(name) && [first.width, first.height] == [f.size; 2])?;
    for (k, p) in first.pixels.chunks_exact_mut(4).enumerate() {
        let (x, y) = (k % known.size, k / known.size);
        let bright = p[0].max(p[1]).max(p[2]);
        let within = known.windows.iter().any(|w| (w[0]..=w[2]).contains(&x) && (w[1]..=w[3]).contains(&y));
        // (the bars belong to the window too)
        p[..3].fill(match within {
            true if known.glass.contains(&bright) => bright.saturating_mul(known.times),
            true => PANE,
            false => 0,
        });
    }
    levels.truncate(1);
    Some(usize::MAX / 64)
}

/// Write the numbers of the windows into the alpha of the mask, 40 to 255, and 0 far from any.
/// Whether there are any.
pub fn number(name: &str, levels: &mut Vec<Rgba>) -> bool {
    let largest = clear_up(name, levels).unwrap_or(LARGEST);
    whole(levels);
    let Some(first) = levels.first_mut() else { return false };
    let (w, h) = (first.width as i32, first.height as i32);
    // finer pictures than the game's own, as mods have them, have larger windows
    let finer = (w.max(h) / USUAL).max(1);
    let (bars, around) = (BARS * finer, AROUND * finer as usize);
    let pane: Vec<bool> = first.pixels.chunks_exact(4).map(|p| p[0].max(p[1]).max(p[2]) >= PANE).collect();
    let mut of = vec![0u8; pane.len()];
    let mut done = vec![false; pane.len()];
    let mut edge = Vec::new();
    for start in 0..pane.len() {
        if !pane[start] || done[start] {
            continue;
        }
        done[start] = true;
        let mut window = vec![start];
        let mut k = 0;
        while let Some(&at) = window.get(k) {
            k += 1;
            let (x, y) = (at as i32 % w, at as i32 / w);
            for ny in (y - bars).max(0)..=(y + bars).min(h - 1) {
                for nx in (x - bars).max(0)..=(x + bars).min(w - 1) {
                    let n = (ny * w + nx) as usize;
                    if pane[n] && !std::mem::replace(&mut done[n], true) {
                        window.push(n);
                    }
                }
            }
        }
        if window.len() <= largest * (finer * finer) as usize {
            let number = 40 + ((start as u32).wrapping_mul(2654435761) >> 16) % 216;
            window.iter().for_each(|&n| of[n] = number as u8);
            edge.extend(window);
        }
    }
    let any = !edge.is_empty();
    // the wall around a window takes its number, for the light that falls on it
    for _ in 0..around {
        let mut next = Vec::new();
        for &at in &edge {
            let (x, y) = (at as i32 % w, at as i32 / w);
            for (nx, ny) in [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)] {
                if (0..w).contains(&nx) && (0..h).contains(&ny) {
                    let n = (ny * w + nx) as usize;
                    if of[n] == 0 {
                        of[n] = of[at];
                        next.push(n);
                    }
                }
            }
        }
        edge = next;
    }
    // smaller pictures take the number of one of their four, not a mixture, which is nobody's
    let (mut wide, mut high) = (w as usize, h as usize);
    for level in levels {
        if (level.width, level.height) != (wide, high) {
            let (nw, nh) = (level.width, level.height);
            of = (0..nw * nh)
                .map(|i| {
                    let (x, y) = ((i % nw) * wide / nw, (i / nw) * high / nh);
                    let four = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(a, b)| of[(y + b).min(high - 1) * wide + (x + a).min(wide - 1)]);
                    four.into_iter().max().unwrap_or(0)
                })
                .collect();
            (wide, high) = (nw, nh);
        }
        level.pixels.chunks_exact_mut(4).zip(&of).for_each(|(p, &n)| p[3] = n);
    }
    any
}

/// A number for each corner of a model, the same all over one piece of wall. Many a house has one strip of
/// its picture on every floor: by these numbers the shader tells the windows of one floor from those of
/// the next. Triangles belong together where they meet in a place and in the picture as well.
pub fn walls(places: &[[f32; 3]], uvs: &[[f32; 2]], triangles: &[[u32; 3]]) -> Vec<u8> {
    fn root(up: &mut [u32], mut k: u32) -> u32 {
        while up[k as usize] != k {
            up[k as usize] = up[up[k as usize] as usize];
            k = up[k as usize];
        }
        k
    }
    let mut first = std::collections::HashMap::new();
    let mut up: Vec<u32> = (0..places.len() as u32)
        .map(|k| {
            let (p, uv) = (places[k as usize], uvs[k as usize]);
            *first.entry((p.map(|v| (v * 20.0).round() as i32), uv.map(|v| (v * 2048.0).round() as i32))).or_insert(k)
        })
        .collect();
    for t in triangles {
        let [a, b, c] = t.map(|k| root(&mut up, k));
        let least = a.min(b).min(c);
        [a, b, c].into_iter().for_each(|k| up[k as usize] = least);
    }
    let mut numbers = std::collections::HashMap::new();
    (0..places.len() as u32)
        .map(|k| {
            let n = numbers.len();
            (*numbers.entry(root(&mut up, k)).or_insert(n) % 256) as u8
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_panes_of_a_window_share_a_number() {
        let (w, h) = (64, 32);
        let mut p = vec![0u8; w * h * 4];
        // two windows of two panes each, a bar of one pixel between them
        for x in [10, 11, 13, 14, 40, 41, 43, 44] {
            for y in 10..14 {
                p[(y * w + x) * 4] = 130;
            }
        }
        let mut levels = vec![Rgba { width: w, height: h, pixels: p }];
        number("", &mut levels);
        // down to one dot
        assert!(levels.windows(2).all(|l| l[1].width == (l[0].width / 2).max(1) && l[1].pixels.len() == l[1].width * l[1].height * 4));
        assert_eq!(levels.last().map(|l| (l.width, l.height)), Some((1, 1)));
        let at = |x: usize, y: usize| levels[0].pixels[(y * w + x) * 4 + 3];
        assert!(at(10, 10) >= 40);
        assert_eq!((at(10, 10), at(12, 11)), (at(14, 13), at(10, 10)));
        assert_ne!(at(10, 10), at(40, 10));
        assert_eq!((at(8, 10), at(28, 30)), (at(10, 10), 0));
    }

    /// Of a station's faint mask only the glass counts, not the stains beside it.
    #[test]
    fn stations_have_windows_where_they_are() {
        let size = 256;
        let mut p = vec![0u8; size * size * 4];
        let mut put = |x: usize, y: usize, v: u8| p[(y * size + x) * 4..][..3].fill(v);
        (105..120).for_each(|y| (144..157).for_each(|x| put(x, y, 36)));
        (30..60).for_each(|x| put(x, 200, 60));
        let mut levels = vec![Rgba { width: size, height: size, pixels: p }];
        assert!(number("DepotEURO_ENVMSK.dds", &mut levels));
        let at = |x: usize, y: usize| &levels[0].pixels[(y * size + x) * 4..][..4];
        assert!(at(150, 110)[0] == 108 && at(150, 110)[3] >= 40);
        assert_eq!(at(40, 200), [0; 4]);
        assert!(FAINT.iter().all(|f| f.windows.iter().all(|w| w[0] < w[2] && w[1] < w[3] && w[2].max(w[3]) < f.size)));
    }

    /// Two floors with the same strip of the picture, each of two triangles, and a third one that goes on
    /// where the second ends.
    #[test]
    fn floors_with_the_same_picture_are_told_apart() {
        let floor = |z: f32, low: f32| {
            [[0.0, low], [1.0, low], [1.0, low + 0.2], [0.0, low + 0.2]].map(|uv| ([uv[0] * 90.0, 0.0, z + (uv[1] - low) * 100.0], uv))
        };
        let corners: Vec<_> = [floor(0.0, 0.5), floor(20.0, 0.5), floor(40.0, 0.7)].concat();
        let (places, uvs): (Vec<_>, Vec<_>) = corners.into_iter().unzip();
        let triangles: Vec<_> = (0..3u32).flat_map(|k| [[0, 1, 2], [0, 2, 3]].map(|t| t.map(|i| k * 4 + i))).collect();
        let n = walls(&places, &uvs, &triangles);
        assert!(n.chunks(4).all(|f| f.iter().all(|&k| k == f[0])), "{n:?}");
        assert_ne!(n[0], n[4]);
        assert_eq!(n[4], n[8]);
    }

    /// Large houses have few pieces of wall with a picture of their own.
    #[test]
    #[ignore = "needs the original game"]
    fn large_houses_have_many_walls() {
        let install = crate::world::install_dir();
        if !install.exists() {
            return;
        }
        let assets = crate::assets::Assets::open(&install).unwrap();
        let model = crate::model::Model::load(&assets, "BuildingEURO_2x2x8.nif").unwrap();
        let numbers = model.parts.iter().map(|p| walls(&p.positions, &p.uvs, &p.triangles));
        let most = numbers.map(|n| n.into_iter().collect::<std::collections::HashSet<_>>().len()).max();
        assert!(most.is_some_and(|n| n > 100), "{most:?}");
    }
}
