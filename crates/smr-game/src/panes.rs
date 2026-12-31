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

/// Write the numbers of the windows into the alpha of the mask, 40 to 255, and 0 far from any.
/// Whether there are any.
pub fn number(levels: &mut [Rgba]) -> bool {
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
        if window.len() <= LARGEST * (finer * finer) as usize {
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
        let mut levels = [Rgba { width: w, height: h, pixels: p }];
        number(&mut levels);
        let at = |x: usize, y: usize| levels[0].pixels[(y * w + x) * 4 + 3];
        assert!(at(10, 10) >= 40);
        assert_eq!((at(10, 10), at(12, 11)), (at(14, 13), at(10, 10)));
        assert_ne!(at(10, 10), at(40, 10));
        assert_eq!((at(8, 10), at(28, 30)), (at(10, 10), 0));
    }
}
