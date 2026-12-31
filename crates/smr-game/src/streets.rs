//! The light that lamps and lit windows throw on the streets of a town at night. Every town has one
//! small picture of it, seen from above, that is laid on the ground: hundreds of lamps for the price
//! of one.

use macroquad::prelude::*;
use smr_game::direct::Paint;
use smr_game::frustum::{Frustum, Solid};
use smr_game::world::World;
use std::rc::Rc;

const VS: &str = r#"#version 150
in vec3 position;
in vec2 texcoord;
in vec4 color0;
out vec2 uv;
out vec4 col;
uniform mat4 Model;
uniform mat4 Projection;
void main() {
    gl_Position = Projection * Model * vec4(position, 1.0);
    uv = texcoord;
    col = color0 / 255.0;
}
"#;

const FS: &str = r#"#version 150
precision highp float;
in vec2 uv;
in vec4 col;
out vec4 frag;
uniform sampler2D Texture;
void main() { frag = vec4(col.rgb * texture(Texture, uv).r, 1.0); }
"#;

/// The size of a dot of the picture, and how many of them a tile of the ground has on a side.
const DOT: f32 = 14.0;
const TILE: usize = 4;
/// How far in front of a wall its lamps hang, and how far apart.
const OUT: f32 = 16.0;
const APART: f32 = 80.0;
/// How strong the light is on the ground and at the foot of the walls, and how far up those it goes.
const GROUND: f32 = 2.7;
pub const WALLS: f32 = 2.5;
pub const UP: f32 = 70.0;

struct Town {
    sheet: Texture2D,
    /// Pieces of ground, small enough for one drawing each.
    ground: Vec<Mesh>,
    middle: Vec3,
    reach: f32,
}

pub struct Streets {
    paint: Paint,
    of: Option<u64>,
    towns: Vec<Town>,
}

/// The ground a house stands on: its corners, one after another.
type Plot = [Vec2; 4];

impl Streets {
    pub fn new() -> anyhow::Result<Self> {
        use miniquad::*;
        let paint = Paint::new(
            VS,
            FS,
            MaterialParams {
                pipeline_params: PipelineParams {
                    depth_test: Comparison::LessOrEqual,
                    // (see `headlights::behind`)
                    depth_write: true,
                    color_blend: Some(BlendState::new(Equation::Add, BlendFactor::Value(BlendValue::DestinationColor), BlendFactor::One)),
                    ..Default::default()
                },
                ..Default::default()
            },
        )?;
        Ok(Self { paint, of: None, towns: Vec::new() })
    }

    /// Light the streets of all towns, if anything changed: `of` stands for all that matters.
    pub fn light(&mut self, of: u64, houses: &[Vec<(Rc<Solid>, Mat4)>], world: &World, year: i32) {
        if self.of.replace(of) == Some(of) {
            return;
        }
        self.towns.clear();
        for all in houses {
            let plots: Vec<Plot> = all.iter().map(|(s, at)| s.plot(*at)).collect();
            let lamps = crate::period::streets(year, plots.len());
            if let Some((low, wide, high, dots)) = picture(&plots, &lamps) {
                let feet: Vec<Vec3> = all.iter().zip(&plots).map(|(h, p)| ((p[0] + p[2]) * 0.5).extend(h.1.w_axis.z)).collect();
                self.towns.push(Town::new(low, wide, high, &dots, &feet, world));
            }
        }
    }

    /// `strength`: 0 by day, 1 at night.
    pub fn draw(&self, camera: &Camera3D, color: [f32; 3], strength: f32) {
        let frustum = Frustum::new(camera.matrix());
        gl_use_material(&self.paint);
        for t in self.towns.iter().filter(|t| frustum.sees_sphere(t.middle, t.reach)) {
            let [r, g, b] = color.map(|c| (GROUND * c).min(1.0) * strength);
            for piece in &t.ground {
                let vertices = piece
                    .vertices
                    .iter()
                    .map(|v| {
                        // a little towards the eye, so that it lies on the ground
                        let to = camera.position - v.position;
                        let position = v.position + to.normalize_or_zero() * (2.0 + to.length() * 0.002);
                        let left = v.color[0] as f32 / 255.0;
                        Vertex { position, color: Color::new(r * left, g * left, b * left, 1.0).into(), ..*v }
                    })
                    .collect();
                let mesh = Mesh { vertices, indices: piece.indices.clone(), texture: Some(t.sheet.clone()) };
                // (what is there is at most doubled by one; the night leaves little of it)
                for _ in 0..3 {
                    draw_mesh(&mesh);
                }
            }
        }
        gl_use_default_material();
    }
}

impl Town {
    fn new(low: Vec2, wide: usize, high: usize, dots: &[u8], feet: &[Vec3], world: &World) -> Self {
        let rgba: Vec<u8> = dots.iter().flat_map(|&d| [d, d, d, 255]).collect();
        let sheet = Texture2D::from_rgba8(wide as u16, high as u16, &rgba);
        sheet.set_filter(FilterMode::Linear);
        let (tw, th) = (wide / TILE, high / TILE);
        let lit = |tx: usize, ty: usize| {
            // with the dots next to it, that the picture is mixed with
            let xs = (tx * TILE).saturating_sub(1)..((tx + 1) * TILE + 1).min(wide);
            ((ty * TILE).saturating_sub(1)..((ty + 1) * TILE + 1).min(high)).any(|y| xs.clone().any(|x| dots[y * wide + x] > 0))
        };
        let mut ground = Vec::new();
        const PIECE: usize = 24;
        for (py, px) in (0..th).step_by(PIECE).flat_map(|y| (0..tw).step_by(PIECE).map(move |x| (y, x))) {
            let (nx, ny) = (PIECE.min(tw - px), PIECE.min(th - py));
            let mut indices = Vec::new();
            for (y, x) in (0..ny).flat_map(|y| (0..nx).map(move |x| (y, x))) {
                if lit(px + x, py + y) {
                    let (a, row) = ((y * (nx + 1) + x) as u16, nx as u16 + 1);
                    indices.extend([a, a + 1, a + row + 1, a, a + row + 1, a + row]);
                }
            }
            if indices.is_empty() {
                continue;
            }
            let vertices = (0..=ny)
                .flat_map(|y| (0..=nx).map(move |x| (x, y)))
                .map(|(x, y)| {
                    let dot = vec2(((px + x) * TILE) as f32, ((py + y) * TILE) as f32);
                    let p = low + dot * DOT;
                    let z = world.surface_at(p.to_array()).0 + 3.0;
                    // a slope above or below the houses is beyond their lamps
                    let near = feet.iter().min_by(|a, b| a.truncate().distance_squared(p).total_cmp(&b.truncate().distance_squared(p)));
                    let left = near.map_or(0.0, |f| 1.0 - (((f.z - z).abs() - 25.0) / 50.0).clamp(0.0, 1.0));
                    Vertex::new2(p.extend(z), dot / vec2(wide as f32, high as f32), Color::new(left, left, left, 1.0))
                })
                .collect();
            ground.push(Mesh { vertices, indices, texture: None });
        }
        let half = vec2(wide as f32, high as f32) * DOT * 0.5;
        let middle = low + half;
        Self { sheet, ground, middle: middle.extend(world.height_at(middle.to_array())), reach: half.length() + 200.0 }
    }
}

fn inside(plot: &Plot, p: Vec2) -> bool {
    (0..4).all(|k| (plot[(k + 1) % 4] - plot[k]).perp_dot(p - plot[k]) > 0.0)
}

/// How bright the ground of a town is: its low corner, how many dots it has across and up, and those.
fn picture(plots: &[Plot], lamps: &crate::period::Streets) -> Option<(Vec2, usize, usize, Vec<u8>)> {
    let corners = || plots.iter().flatten().copied();
    let edge = OUT + lamps.reach + DOT * 2.0;
    let low = corners().reduce(Vec2::min)? - edge;
    let size = (corners().reduce(Vec2::max)? + edge - low) / DOT;
    let whole = |v: f32| (v.ceil() as usize).div_ceil(TILE) * TILE;
    let (wide, high) = (whole(size.x), whole(size.y));
    if wide.max(high) > 2048 {
        return None;
    }
    let mut sum = vec![0f32; wide * high];
    for (n, plot) in plots.iter().enumerate() {
        for k in 0..4 {
            let (a, b) = (plot[k], plot[(k + 1) % 4]);
            let along = (b - a).normalize_or_zero();
            let out = vec2(along.y, -along.x);
            let count = ((b - a).length() / APART).round().max(1.0) as usize;
            for i in 0..count {
                // the same lamps every time the town is lit
                let seed = ((n * 64 + k * 16 + i) as u32).wrapping_mul(2654435761);
                let [lit, bright] = [seed >> 22, (seed >> 12) & 1023].map(|v| v as f32 / 1023.0);
                let at = a.lerp(b, (i as f32 + 0.5) / count as f32) + out * OUT;
                if lit > lamps.share || plots.iter().any(|p| inside(p, at)) {
                    continue;
                }
                let bright = 0.55 + 0.45 * bright;
                let from = ((at - lamps.reach - low) / DOT).max(Vec2::ZERO);
                let to = ((at + lamps.reach - low) / DOT).ceil();
                for y in from.y as usize..(to.y as usize).min(high) {
                    for x in from.x as usize..(to.x as usize).min(wide) {
                        let p = low + (vec2(x as f32, y as f32) + 0.5) * DOT - at;
                        // nothing gets through the wall behind it
                        let front = ((p.dot(out) + OUT) / DOT + 0.5).clamp(0.0, 1.0);
                        let near = (1.0 - p.length_squared() / (lamps.reach * lamps.reach)).max(0.0);
                        sum[y * wide + x] += bright * front * near * near;
                    }
                }
            }
        }
    }
    // many lamps together are not as many times brighter
    let dots = sum.into_iter().map(|v| (255.0 * (1.0 - (-v).exp())) as u8).collect();
    Some((low, wide, high, dots))
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOUSE: Plot = [vec2(0.0, 0.0), vec2(200.0, 0.0), vec2(200.0, 200.0), vec2(0.0, 200.0)];

    #[test]
    fn light_falls_on_the_street_and_not_into_the_house() {
        let lamps = crate::period::Streets { color: [1.0; 3], share: 1.0, reach: 90.0 };
        let (low, wide, high, dots) = picture(&[HOUSE], &lamps).unwrap();
        assert_eq!((wide % TILE, high % TILE, dots.len()), (0, 0, wide * high));
        let at = |p: Vec2| {
            let d = (p - low) / DOT;
            dots[d.y as usize * wide + d.x as usize]
        };
        assert!(at(vec2(100.0, -20.0)) > 60, "{}", at(vec2(100.0, -20.0)));
        assert_eq!((at(vec2(100.0, 100.0)), at(low + 1.0)), (0, 0));
        assert!(picture(&[], &lamps).is_none());
    }

    #[test]
    fn a_wall_against_another_house_has_no_lamps() {
        let next = HOUSE.map(|p| p + vec2(200.0, 0.0));
        let lamps = crate::period::Streets { color: [1.0; 3], share: 1.0, reach: 40.0 };
        let (low, wide, _, dots) = picture(&[HOUSE, next], &lamps).unwrap();
        let d = (vec2(200.0, 100.0) - low) / DOT;
        assert_eq!(dots[d.y as usize * wide + d.x as usize], 0);
    }
}
