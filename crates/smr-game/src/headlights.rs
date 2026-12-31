//! The headlights of the trains at night. They stand at the front coupling of whatever engine it
//! is, so engines of mods have them too.

use macroquad::prelude::*;
use smr_game::direct::Paint;
use smr_game::world::World;

/// The lamps of an engine: the middle of its front, which way they shine, and how long the engine is.
pub struct Lamp {
    pub at: Vec3,
    pub kind: crate::period::Lamps,
    /// Where each of them is, and its size.
    pub each: Vec<(Vec3, f32)>,
    pub ahead: Vec3,
    pub long: f32,
    /// The height of the rails below it.
    pub rails: f32,
    /// 0 to 1: it is lit and goes out by and by.
    pub lit: f32,
}

/// Engines on which the lamps look too high or too low, by a part of their name, and by how much.
const OTHERS: &[(&str, f32)] = &[];

pub fn raised(name: &str) -> f32 {
    let name = name.to_lowercase();
    OTHERS.iter().find(|(part, _)| name.contains(part)).map_or(1.0, |o| o.1)
}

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

/// `uv`: from the middle to the edge of a glow; or across the light on the ground (-1 to 1) and along it.
const FS: &str = r#"#version 150
precision highp float;
in vec2 uv;
in vec4 col;
out vec4 frag;
uniform float ground;
void main() {
    float k;
    if (ground > 0.5) {
        float side = 1.0 - smoothstep(0.1, 1.0, abs(uv.x));
        k = side * smoothstep(0.0, 0.14, uv.y) * pow(1.0 - uv.y, 1.4);
    } else {
        float r = min(length(uv), 1.0);
        k = 0.6 * pow(1.0 - r, 3.0) + smoothstep(0.2, 0.03, r);
    }
    frag = vec4(col.rgb * col.a * k, 1.0);
}
"#;

/// The lens of a signal that is lit: where, which way it shines, and whether it says go.
pub struct Lens {
    pub at: Vec3,
    pub ahead: Vec3,
    pub go: bool,
}

impl Lens {
    /// Those of a signal that stands so, with a letter for each of its lights (`r` or `g`): the first
    /// looks one way, one or two the other.
    pub fn of(stands: Mat4, lights: &str) -> impl Iterator<Item = Self> + '_ {
        let fork = lights.len() > 2;
        lights.chars().enumerate().map(move |(k, c)| {
            let (x, y) = match k {
                0 => (0.0, -1.0),
                1 if fork => (-33.7, 1.0),
                1 => (0.0, 1.0),
                _ => (34.2, 1.0),
            };
            Self { at: stands.transform_point3(vec3(x, y * 56.5, 191.7)), ahead: stands.transform_vector3(vec3(0.0, y, 0.0)), go: c == 'g' }
        })
    }
}

pub struct Headlights {
    /// Added to the picture, and multiplying what is there.
    glow: Paint,
    ground: Paint,
}

impl Headlights {
    pub fn new() -> anyhow::Result<Self> {
        use miniquad::*;
        let paint = |from: BlendFactor| {
            Paint::new(
                VS,
                FS,
                MaterialParams {
                    pipeline_params: PipelineParams {
                        depth_test: Comparison::LessOrEqual,
                        // (see `behind`)
                        depth_write: true,
                        color_blend: Some(BlendState::new(Equation::Add, from, BlendFactor::One)),
                        ..Default::default()
                    },
                    uniforms: vec![UniformDesc::new("ground", UniformType::Float1)],
                    textures: vec![],
                },
            )
        };
        Ok(Self { glow: paint(BlendFactor::One)?, ground: paint(BlendFactor::Value(BlendValue::DestinationColor))? })
    }

    /// A faint glow around the lenses of signals, for those they look at.
    pub fn draw_signals(&self, all: &[Lens], camera: &Camera3D, strength: f32) {
        let frustum = smr_game::frustum::Frustum::new(camera.matrix());
        self.glow.set_uniform("ground", 0.0f32);
        gl_use_material(&self.glow);
        for l in all.iter().filter(|l| frustum.sees_sphere(l.at, 80.0)) {
            let to = camera.position - l.at;
            // from far away it is still a point of light
            let size = (to.length() * 0.011).clamp(30.0, 75.0);
            let to = to.normalize_or_zero();
            let facing = to.dot(l.ahead).max(0.0).sqrt();
            let c = if l.go { [0.16, 0.85, 0.42] } else { [1.0, 0.15, 0.07] };
            let color = Color::new(c[0], c[1], c[2], 0.55 * strength * facing);
            let right = to.cross(Vec3::Z).normalize_or_zero();
            let up = right.cross(to);
            let corner = |x: f32, y: f32| Vertex::new2(l.at + to * 3.0 + (right * x + up * y) * size, vec2(x, y), color);
            draw_mesh(&Mesh {
                vertices: vec![corner(-1., -1.), corner(1., -1.), corner(1., 1.), corner(-1., 1.)],
                indices: vec![0, 1, 2, 0, 2, 3],
                texture: None,
            });
        }
        gl_use_default_material();
    }

    /// `strength`: 0 by day, 1 at night.
    pub fn draw(&self, lamps: &[Lamp], world: &World, camera: &Camera3D, strength: f32) {
        if lamps.is_empty() || strength <= 0.0 {
            return;
        }
        let frustum = smr_game::frustum::Frustum::new(camera.matrix());
        let light = |l: &Lamp, s: f32| Color::new(l.kind.color[0], l.kind.color[1], l.kind.color[2], s * strength * l.lit);
        let seen: Vec<&Lamp> = lamps.iter().filter(|l| frustum.sees_sphere(l.at + l.ahead * l.long * 2.0, l.long * 3.0)).collect();
        self.ground.set_uniform("ground", 1.0f32);
        gl_use_material(&self.ground);
        for l in &seen {
            // (what is there is at most doubled by one; the night leaves little of it)
            let pool = pool(l, world, camera.position, light(l, l.kind.beam));
            for _ in 0..3 {
                draw_mesh(&pool);
            }
        }
        self.glow.set_uniform("ground", 0.0f32);
        gl_use_material(&self.glow);
        for (l, &(at, size)) in seen.iter().flat_map(|l| l.each.iter().map(move |e| (l, e))) {
            // seen from behind, the engine is in the way
            let to = (camera.position - at).normalize_or_zero();
            let facing = (to.dot(l.ahead) * 0.5 + 0.6).clamp(0.12, 1.0);
            let right = to.cross(Vec3::Z).normalize_or_zero();
            let up = right.cross(to);
            let r = l.long * 0.3 * size;
            let corner = |x: f32, y: f32| {
                Vertex::new2(at + to * l.long * 0.04 + (right * x + up * y) * r, vec2(x, y), light(l, facing * l.kind.glow))
            };
            draw_mesh(&Mesh {
                vertices: vec![corner(-1., -1.), corner(1., -1.), corner(1., 1.), corner(-1., 1.)],
                indices: vec![0, 1, 2, 0, 2, 3],
                texture: None,
            });
        }
        gl_use_default_material();
    }
}

/// Draws lights behind whatever stands before them, and leaves the depth of the picture as it is.
/// miniquad turns the test of depth off for a pipeline that writes none, so those of lights say they do.
pub fn behind(camera: &Camera3D, draw: impl FnOnce()) {
    set_camera(camera);
    unsafe { miniquad::gl::glDepthMask(0) };
    draw();
    // (this draws what is waiting)
    set_default_camera();
    unsafe { miniquad::gl::glDepthMask(1) };
}

/// The light on the ground ahead, over hills and embankments.
fn pool(l: &Lamp, world: &World, eye: Vec3, color: Color) -> Mesh {
    const ALONG: usize = 24;
    const ACROSS: usize = 12;
    let flat = l.ahead.truncate().normalize_or_zero();
    let side = vec2(-flat.y, flat.x);
    let mut vertices = Vec::new();
    for i in 0..=ALONG {
        let t = i as f32 / ALONG as f32;
        let wide = l.long * (0.16 + 0.75 * t);
        for j in 0..=ACROSS {
            let s = j as f32 / ACROSS as f32 * 2.0 - 1.0;
            let p = l.at.truncate() + flat * (t * l.long * l.kind.reach) + side * (s * wide);
            let ground = world.height_at(p.to_array()) + 3.0;
            let track = l.rails + l.ahead.z * t * l.long * l.kind.reach + 3.0;
            let z = if (s * wide).abs() < l.long * 0.2 { ground.max(track) } else { ground };
            // the farther below the lamp, the less gets there
            let left = (1.0 - (l.rails - z).max(0.0) / l.long).clamp(0.0, 1.0);
            // a little towards the eye, so that it lies on the ground, and not in front of what stands there
            let on = p.extend(z);
            let on = on + (eye - on).normalize_or_zero() * (2.0 + on.distance(eye) * 0.002);
            vertices.push(Vertex::new2(on, vec2(s, t), Color { a: color.a * left, ..color }));
        }
    }
    let row = ACROSS as u16 + 1;
    let indices = (0..ALONG as u16)
        .flat_map(|i| (0..ACROSS as u16).map(move |j| i * row + j))
        .map(|a| [a, a + 1, a + row + 1, a + row])
        // no curtain of light from a bridge down to the ground
        .filter(|q| {
            let z = q.map(|k| vertices[k as usize].position.z);
            z.iter().fold(f32::MIN, |a, &b| a.max(b)) - z.iter().fold(f32::MAX, |a, &b| a.min(b)) < l.long * 0.2
        })
        .flat_map(|[a, b, c, d]| [a, b, c, a, c, d])
        .collect();
    Mesh { vertices, indices, texture: None }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fork_has_two_lenses_on_its_far_side() {
        let all: Vec<Lens> = Lens::of(Mat4::IDENTITY, "rgr").collect();
        assert_eq!(all.iter().map(|l| (l.ahead.y > 0.0, l.go)).collect::<Vec<_>>(), [(false, false), (true, true), (true, false)]);
        assert!(all[1].at.x < 0.0 && all[2].at.x > 0.0);
    }

    #[test]
    fn an_engine_nobody_listed_has_its_lamps_where_they_belong() {
        assert_eq!(super::raised("Engine of some mod"), 1.0);
    }
}
