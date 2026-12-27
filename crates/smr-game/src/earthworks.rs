//! Terrain shaped by track: the
//! ground under a piece is cut or filled to 10 units below the rails within 120 units
//! of a track sample, blended out to 180, gravelled and cleared of trees and rocks.

use crate::network::Curve;
use crate::structures::{BRIDGE, CUT, FILL, GROUND, Sample};
use crate::world::{VERTICAL_SCALE, World};

const R1: f32 = 120.0;
const R2: f32 = 180.0;
const DROP: f32 = 10.0;
/// Half the width of the rail model, which the piece's box is made of (turned track a little less).
const RAILS: f32 = 45.0;
const WINDOW: i32 = 8;
const CELL: f32 = 64.0;
/// `gravel.dds` (material 15).
pub const GRAVEL: [u8; 3] = [128, 128, 128];

/// Mode 0 (build, load): bridge, fill and cut samples, heights and gravel. Mode 1
/// (split halves): fill and cut only, and core cells are only lowered.
///
/// Mode 0 of version 1.0 left out samples that lie exactly on the ground, all around them too:
/// without a bed the rails, whose top is their height 0, were hidden in dead level land. Version 1.1
/// makes cuts of them.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Build,
    Split,
}

/// Grid rectangle (columns c0..c1, rows r0..r1) a change touched.
pub type Rect = (usize, usize, usize, usize);

pub fn union(a: Option<Rect>, b: Option<Rect>) -> Option<Rect> {
    match (a, b) {
        (Some(a), Some(b)) => Some((a.0.min(b.0), a.1.max(b.1), a.2.min(b.2), a.3.max(b.3))),
        (a, None) => a,
        (None, b) => b,
    }
}

/// Conform the terrain to one track piece. Returns the rectangle written, if any.
pub fn conform(world: &mut World, curve: &Curve, samples: &[Sample], mode: Mode) -> Option<Rect> {
    let grid = world.grid;
    // grid origin: column 0 / row 0 in world units
    let [ox, oy] = world.grid_to_world([0.0, 0.0]);
    if world.track_core.len() != grid * grid {
        world.track_core = vec![false; grid * grid];
    }
    let pts: Vec<([f32; 3], u8)> = samples
        .iter()
        .filter(|s| match mode {
            Mode::Build => matches!(s.class, GROUND | BRIDGE | FILL | CUT),
            Mode::Split => matches!(s.class, FILL | CUT),
        })
        .map(|s| (curve.point(s.t), s.class))
        .collect();
    if pts.is_empty() {
        return None;
    }
    // limits from the piece's box: only the +x and −y sides are clipped (exclusive)
    let n = curve.polyline(32);
    let max_x = n.iter().map(|p| p[0]).fold(f32::MIN, f32::max) + RAILS;
    let min_y = n.iter().map(|p| p[1]).fold(f32::MAX, f32::min) - RAILS;
    let mut col_max = ((max_x + R1 - ox) / CELL) as i32;
    if col_max < grid as i32 - 1 {
        col_max += 1;
    }
    let mut row_max = ((oy - (min_y - R1)) / CELL) as i32;
    if row_max < grid as i32 - 1 {
        row_max += 1;
    }
    let (col_max, row_max) = (col_max.min(grid as i32), row_max.min(grid as i32));
    let max0 = |v: i32| if v < 1 { 0 } else { v };
    let window = |p: [f32; 3]| {
        let cc = ((p[0] - ox) / CELL + 0.5) as i32;
        let rc = (0.5 - (p[1] - oy) / CELL) as i32;
        (max0(cc - WINDOW)..(cc + WINDOW).min(col_max), max0(rc - WINDOW)..(rc + WINDOW).min(row_max))
    };
    let d2 = |p: [f32; 3], col: i32, row: i32| {
        let (gx, gy) = (ox + col as f32 * CELL, oy - row as f32 * CELL);
        (p[1] - gy).powi(2) + (p[0] - gx).powi(2)
    };
    // pass 0: the nearest sample per cell, and how many samples take the cell in
    let all = pts.iter().map(|p| window(p.0)).filter(|(cols, rows)| !cols.is_empty() && !rows.is_empty());
    let (cols, rows) = all.reduce(|(c, r), (d, s)| (c.start.min(d.start)..c.end.max(d.end), r.start.min(s.start)..r.end.max(s.end)))?;
    let (left, top, wide) = (cols.start, rows.start, cols.len());
    let mut cells = vec![(R2 * R2, usize::MAX, 0u32); wide * rows.len()];
    for (k, &(p, _)) in pts.iter().enumerate() {
        let (cols, rows) = window(p);
        for row in rows {
            for col in cols.clone() {
                let e = &mut cells[(row - top) as usize * wide + (col - left) as usize];
                let d = d2(p, col, row);
                if d < e.0 {
                    (e.0, e.1) = (d, k);
                }
                e.2 += 1;
            }
        }
    }
    // pass 1: writes, once per covering sample
    let mut rect: Option<Rect> = None;
    for (at, (d, k, times)) in cells.into_iter().enumerate() {
        let Some(&(np, class)) = pts.get(k) else { continue };
        let (col, row) = (left as usize + at % wide, top as usize + at / wide);
        let i = world.index(col, row);
        let fresh = world.reshaped.insert(i);
        if let Some(j) = world.terrain_journal.as_mut() {
            j.push(Saved {
                i,
                fresh,
                source: world.source[i],
                material: world.material[i],
                tint: world.tint[i],
                tree: world.clutter_tree[i],
                rock: world.clutter_rock[i],
                core: world.track_core[i],
            });
        }
        rect = union(rect, Some((col, col + 1, row, row + 1)));
        let w = if d <= R1 * R1 {
            world.clutter_tree[i] = 0;
            world.clutter_rock[i] = 0;
            world.tint[i] = [255; 3];
            1.0
        } else {
            1.0 - (d - R1 * R1) / (R2 * R2 - R1 * R1)
        };
        for _ in 0..times {
            let before = world.source[i];
            let h = before as f32;
            let t = ((h * VERTICAL_SCALE * (1.0 - w) + (np[2] - DROP) * w) / VERTICAL_SCALE).trunc().clamp(0.0, 255.0);
            if mode == Mode::Build || w < 1.0 {
                if class == BRIDGE || w == 0.0 {
                    break;
                }
                if !world.track_core[i] || t < h {
                    world.source[i] = t as u8;
                }
                if w >= 1.0 {
                    world.track_core[i] = true;
                    world.material[i] = GRAVEL;
                }
            } else if t < h {
                world.track_core[i] = true;
                world.source[i] = t as u8;
            }
            // once it does not change the height it never will
            if world.source[i] == before {
                break;
            }
        }
    }
    if let Some(r) = rect {
        world.refilter(r);
    }
    rect
}

/// One reshaped cell as a save keeps it: index, height, source, material, tint, tree, rock,
/// track core.
pub type Cell = (usize, f32, u8, [u8; 3], [u8; 3], u8, u8, bool);

/// The ground as earthworks have left it. It depends on the order of building (splits,
/// removed track, taken back builds), so laying the track again would not give it back.
pub fn export(world: &World) -> Vec<Cell> {
    let core = |i: usize| world.track_core.get(i).copied().unwrap_or(false);
    let plane = |p: &[u8], i: usize| p.get(i).copied().unwrap_or(0);
    world
        .reshaped
        .iter()
        .map(|&i| {
            (
                i,
                world.heights[i],
                world.source[i],
                world.material[i],
                world.tint[i],
                plane(&world.clutter_tree, i),
                plane(&world.clutter_rock, i),
                core(i),
            )
        })
        .collect()
}

/// Put exported cells onto a freshly loaded map; returns the rectangle written.
pub fn import(world: &mut World, cells: &[Cell]) -> Option<Rect> {
    let n = world.grid * world.grid;
    if world.track_core.len() != n {
        world.track_core = vec![false; n];
    }
    let mut rect = None;
    for &(i, height, source, material, tint, tree, rock, core) in cells {
        if i >= n {
            continue;
        }
        (world.heights[i], world.source[i], world.material[i], world.tint[i], world.track_core[i]) = (height, source, material, tint, core);
        if let Some(t) = world.clutter_tree.get_mut(i) {
            *t = tree;
        }
        if let Some(r) = world.clutter_rock.get_mut(i) {
            *r = rock;
        }
        world.reshaped.insert(i);
        let (col, row) = (i % world.grid, i / world.grid);
        rect = union(rect, Some((col, col + 1, row, row + 1)));
    }
    if let Some(r) = rect {
        world.refilter(r);
    }
    rect
}

/// Old values of one terrain cell (for undoing a failed AI build).
#[derive(Clone, Debug)]
pub struct Saved {
    i: usize,
    /// First touched now.
    fresh: bool,
    source: u8,
    material: [u8; 3],
    tint: [u8; 3],
    tree: u8,
    rock: u8,
    core: bool,
}

/// Start recording terrain changes.
pub fn begin(world: &mut World) {
    world.terrain_journal = Some(Vec::new());
}

/// Stop recording; with `undo`, put every recorded cell back.
pub fn end(world: &mut World, undo: bool) {
    let Some(j) = world.terrain_journal.take() else { return };
    if undo {
        let mut rect = None;
        for s in j.into_iter().rev() {
            let (col, row) = (s.i % world.grid, s.i / world.grid);
            rect = union(rect, Some((col, col + 1, row, row + 1)));
            world.source[s.i] = s.source;
            world.material[s.i] = s.material;
            world.tint[s.i] = s.tint;
            world.clutter_tree[s.i] = s.tree;
            world.clutter_rock[s.i] = s.rock;
            world.track_core[s.i] = s.core;
            if s.fresh {
                world.reshaped.remove(&s.i);
            }
        }
        if let Some(r) = rect {
            world.refilter(r);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::Game;
    use crate::world::{World, install_dir};

    #[test]
    #[ignore = "needs the original game"]
    fn track_on_dead_level_land_gets_a_bed_too() {
        let install = install_dir();
        if !install.exists() {
            return;
        }
        let mut world = World::load_us_east(&install).unwrap();
        world.source.fill(100);
        world.water.fill(0);
        world.rebuild_heights().unwrap();
        let mut g = Game::new(world);
        let city = g.world.cities.iter().position(|c| c.name == "Wilmington").unwrap();
        g.start_cities(Some(city));
        let mut seen = 0;
        for p in &g.net.pieces {
            for k in 0..=20 {
                let q = p.curve.point(k as f32 / 20.0);
                let ground = g.world.surface_at([q[0], q[1]]).0;
                assert!(ground <= q[2] - 9.0, "ground {ground} at rails {}", q[2]);
                seen += 1;
            }
        }
        assert!(seen > 0);
    }

    #[test]
    #[ignore = "needs the original game"]
    fn track_core_is_cut_or_filled_below_the_rails_and_survives_reload() {
        let install = install_dir();
        if !install.exists() {
            return;
        }
        let world = World::load_us_east(&install).unwrap();
        let before = world.heights.clone();
        let mut g = Game::new(world);
        g.demo("Wilmington", "Dover").unwrap();
        let changed = g.world.heights.iter().zip(&before).filter(|(a, b)| a != b).count();
        let core = g.world.track_core.iter().filter(|&&c| c).count();
        eprintln!("cells changed {changed}, core {core}");
        assert!(core > 50, "core cells {core}");
        // every core cell lies just under the rails of the piece over it
        let mut checked = 0;
        for p in &g.net.pieces {
            for k in 0..=20 {
                let q = p.curve.point(k as f32 / 20.0);
                let gp = g.world.to_grid([q[0], q[1]]);
                let i = g.world.index(gp[0].round() as usize, gp[1].round() as usize);
                if g.world.track_core[i] {
                    let h = g.world.heights[i];
                    // (the height comes from the nearest sample, up to 120 units along a sloping track)
                    assert!(h <= q[2] - 4.0 && h >= q[2] - 40.0, "ground {h} under rail {}", q[2]);
                    assert_eq!(g.world.material[i], GRAVEL);
                    assert_eq!(g.world.clutter_tree[i], 0);
                    checked += 1;
                }
            }
        }
        assert!(checked > 10);
        // terrain is derived: a reload reapplies the track to fresh ground
        let path = std::env::temp_dir().join(format!("smr-earthworks-{}.json", std::process::id()));
        g.save_game(&path).unwrap();
        let h = Game::load_game(World::load_us_east(&install).unwrap(), &path).unwrap();
        // (as in the original the reapplied pieces sample the fresh ground in index order, so
        // cells can differ slightly from the incremental build)
        let diff: Vec<f32> = h.world.heights.iter().zip(&g.world.heights).map(|(a, b)| (a - b).abs()).filter(|d| *d > 0.0).collect();
        let reloaded = h.world.track_core.iter().filter(|&&c| c).count();
        eprintln!("reload: core {reloaded}, cells differing {} (max {:?})", diff.len(), diff.iter().cloned().fold(0.0, f32::max));
        assert!(reloaded.abs_diff(core) <= core / 10, "core {core} vs reloaded {reloaded}");
        assert!(diff.len() <= changed / 4);
        let _ = std::fs::remove_file(path);
    }
}
