//! Pictures laid on the ground: the track tool's cursor, the disk that turns an end and the reach
//! of the depots near planned track.

use crate::ui::UiTex;
use macroquad::prelude::*;
use smr_game::network::{Curve, Serves};
use smr_game::world::World;

/// Quads along a side, as in the original's `brush_heightmap.nif`.
const SIDE: usize = 25;
/// Above the ground: the original's 12, as high as the top of the rails, and a bit
/// more so that it shows over them.
const LIFT: f32 = 13.0;

/// The track tool's cursor: what is under the mouse.
#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    /// An end of your track.
    End,
    /// The middle of your track.
    Middle,
    /// Nothing to start from.
    None,
    /// Track to be doubled.
    Double,
}

/// The cursor picture of now, one of eight that change every 100 ms; size 3.0.
pub fn cursor(world: &World, tex: &mut UiTex, kind: Kind, at: [f32; 3], ahead: f32) {
    let name = match kind {
        Kind::End => "Green",
        Kind::Middle => "Yellow",
        Kind::None => "Red",
        Kind::Double => "DBL",
    };
    let k = (get_time() * 10.0) as usize % 8 + 1;
    if let Some(t) = tex.get(&format!("Track_{name}{k:03}.dds")) {
        lay(world, &t, at, 75.0, ahead, 1.0);
    }
}

/// The disk that turns a free end, its green dot towards `ahead`; size 7.0.
pub fn disk(world: &World, tex: &mut UiTex, at: [f32; 3], ahead: f32) {
    if let Some(t) = tex.get("TrackDirectionIndicator.dds") {
        lay(world, &t, at, 175.0, ahead, 1.0);
    }
}

/// The reach of the depots a planned track passes: around every city and rural
/// industry nearer to it than half its size and 625 more. `city` is half the size of each city.
pub fn depots(world: &World, tex: &mut UiTex, plan: &mut dyn Iterator<Item = &Curve>, city: &[f32]) {
    let places: Vec<([f32; 3], f32, f32)> = (0..world.cities.len())
        .map(|c| {
            let level = world.cities[c].level as f32;
            (Serves::City(c), city.get(c).copied().unwrap_or(0.0), (100.0 * level + 900.0) / 41.0 * 25.0)
        })
        .chain((0..world.industries.len()).filter(|&i| world.industries[i].city.is_none()).map(|i| {
            let half = world.industry_types[world.industries[i].ty].half_diag;
            (Serves::Industry(i), half, (half + 500.0) * 0.625)
        }))
        .map(|(s, half, r)| {
            let p = match s {
                Serves::City(c) => world.cities[c].pos,
                Serves::Industry(i) => world.industries[i].pos,
            };
            ([p[0], p[1], f32::MIN], half + 625.0, r)
        })
        .collect();
    let mut near = vec![false; places.len()];
    for c in plan {
        let n = (30.0 * c.length * 0.001 + 1.0) as usize;
        for k in 0..n {
            let p = c.point(k as f32 / n as f32);
            for (seen, (at, reach, _)) in near.iter_mut().zip(&places) {
                *seen |= (at[0] - p[0]).hypot(at[1] - p[1]) < *reach;
            }
        }
    }
    if !near.contains(&true) {
        return;
    }
    let Some(t) = tex.get("DepotRadius.tga") else { return };
    for (_, (at, _, r)) in near.iter().zip(&places).filter(|x| *x.0) {
        lay(world, &t, *at, *r, 0.0, 0.5);
    }
}

/// Picture `t` around `at`, `half` its half side, its top towards `ahead`; bent over the ground, all of it raised as far as `at` is over it (track on a bridge).
fn lay(world: &World, t: &Texture2D, at: [f32; 3], half: f32, ahead: f32, alpha: f32) {
    let (s, c) = ahead.sin_cos();
    let lift = LIFT + (at[2] - smr_game::structures::surface(world, [at[0], at[1]]).0).max(0.0);
    let mut vertices = Vec::with_capacity((SIDE + 1) * (SIDE + 1));
    let mut indices = Vec::with_capacity(SIDE * SIDE * 6);
    for j in 0..=SIDE {
        for i in 0..=SIDE {
            let (u, v) = (i as f32 / SIDE as f32, j as f32 / SIDE as f32);
            let (right, up) = ((u * 2.0 - 1.0) * half, (1.0 - v * 2.0) * half);
            let p = [at[0] + c * up + s * right, at[1] + s * up - c * right];
            let z = smr_game::structures::surface(world, p).0 + lift;
            vertices.push(Vertex::new(p[0], p[1], z, u, v, Color::new(1.0, 1.0, 1.0, alpha)));
            if i < SIDE && j < SIDE {
                let k = (j * (SIDE + 1) + i) as u16;
                let below = k + SIDE as u16 + 1;
                indices.extend([k, k + 1, below, k + 1, below + 1, below]);
            }
        }
    }
    draw_mesh(&Mesh { vertices, indices, texture: Some(t.clone()) });
}
