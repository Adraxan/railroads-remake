//! What is drawn more simply when the camera is farther out than the original lets it go (an option
//! of this branch): from there most of the ground's and the trees' triangles are smaller than a few
//! pixels, and each costs the card as much as a large one.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

/// The distance from which it is done.
const FROM: f32 = 20_000.0;
/// Samples of the ground along a side of its larger squares.
pub const STEP: usize = 2;
/// Cells across a model in which all corners become one.
const CELLS: f32 = 3.0;

static OUT: AtomicBool = AtomicBool::new(false);

/// The camera is `dist` away from what it looks at.
pub fn look(dist: f32) {
    OUT.store(dist > FROM, Relaxed);
}

pub fn out() -> bool {
    OUT.load(Relaxed)
}

/// The triangles left of a model when its corners that are close together become one of them.
pub fn fewer(corners: &[[f32; 3]], triangles: &[u32]) -> Vec<u32> {
    let ends = |k: usize| corners.iter().fold((f32::MAX, f32::MIN), |(lo, hi), p| (lo.min(p[k]), hi.max(p[k])));
    let ends = [0, 1, 2].map(ends);
    let cell = |p: &[f32; 3]| [0, 1, 2].map(|k| ((p[k] - ends[k].0) / (ends[k].1 - ends[k].0).max(1e-3) * CELLS).min(CELLS - 1.0) as i32);
    let mut first = HashMap::new();
    let one: Vec<u32> = corners.iter().zip(0..).map(|(p, i)| *first.entry(cell(p)).or_insert(i)).collect();
    let mut left = std::collections::HashSet::new();
    let whole = |t: &[u32; 3]| t[0] != t[1] && t[1] != t[2] && t[2] != t[0];
    let all = triangles.chunks_exact(3).map(|t| [t[0], t[1], t[2]].map(|i| one[i as usize]));
    all.filter(|t| whole(t) && left.insert(*t)).flatten().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn close_corners_become_one() {
        // a long strip of small squares: what is left still goes from end to end
        let corners: Vec<[f32; 3]> = (0..=100).flat_map(|i| [[i as f32, 0.0, 0.0], [i as f32, 40.0, 0.0]]).collect();
        let triangles: Vec<u32> = (0..100).flat_map(|i| [0, 1, 2, 1, 3, 2].map(|k| 2 * i + k)).collect();
        let left = fewer(&corners, &triangles);
        assert!(!left.is_empty() && left.len() * 8 < triangles.len(), "{}", left.len());
        let reach = left.iter().map(|&i| corners[i as usize][0]).fold(0.0, f32::max);
        assert!(reach >= 66.0, "{reach}");
    }

    #[test]
    fn only_from_far_out() {
        for (dist, simple) in [(8250.0, false), (16_500.0, false), (33_000.0, true)] {
            look(dist);
            assert_eq!(out(), simple);
        }
        look(0.0);
    }
}
