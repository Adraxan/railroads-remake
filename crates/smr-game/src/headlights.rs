//! The headlights of the trains at night. They stand at the front coupling of whatever engine it
//! is, so engines of mods have them too.

use macroquad::prelude::*;
use smr_game::direct::Paint;
use smr_game::meshes::Pane;
use smr_game::network::Network;
use smr_game::world::World;

/// The lamps of an engine: the middle of its front, which way they shine, and how long the engine is.
pub struct Lamp {
    pub at: Vec3,
    pub kind: crate::period::Lamps,
    /// Where the glass of each of them is, and its radius.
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
out vec3 at;
uniform mat4 Model;
uniform mat4 Projection;
void main() {
    gl_Position = Projection * Model * vec4(position, 1.0);
    uv = texcoord;
    at = position;
    col = color0 / 255.0;
}
"#;

/// How many times wider than its glass the glow of a lamp is.
const WIDE: f32 = 16.0;

/// `uv`: from the middle to the edge of a glow; or across the light on the ground (-1 to 1) and along it.
const FS: &str = r#"
in vec2 uv;
in vec4 col;
in vec3 at;
out vec4 frag;
uniform float ground;
void main() {
    float k;
    if (ground > 1.5) {
        // what falls out of a window: it spreads and fades, and its edges get softer
        k = (1.0 - smoothstep(0.55 - 0.5 * uv.y, 1.0, abs(uv.x))) * smoothstep(0.0, 0.12, uv.y) * pow(max(1.0 - uv.y, 0.0), 1.2);
    } else if (ground > 0.5) {
        float side = 1.0 - smoothstep(0.1, 1.0, abs(uv.x));
        k = side * smoothstep(0.0, 0.14, uv.y) * pow(max(1.0 - uv.y, 0.0), 1.4);
    } else if (ground < -0.5) {
        // a lamp by itself: the glass, white with light, and its glare (as Kevin Hallmark draws them)
        float r = length(uv) * 16.0;
        float edge = max(1.0 - r / 16.0, 0.0);
        float glass = 1.0 - smoothstep(0.75, 1.15, r);
        k = glass + edge * edge * (0.9 / (1.0 + 0.4 * r * r) + 0.1);
        // (a flame is yellow right to its middle, a strong bulb blinds)
        frag = vec4(mix(col.rgb, vec3(1.0), 0.8 * col.b * glass) * col.a * k, 1.0);
        return;
    } else {
        float r = min(length(uv), 1.0);
        k = 0.6 * pow(1.0 - r, 3.0) + smoothstep(0.2, 0.03, r);
    }
    vec3 light = col.rgb * col.a * k;
    // (it multiplies ground that the moon has made blue, and is to be seen in its own colour)
    if (ground > 1.5) light *= vec3(1.3, 0.94, 0.56);
    else if (ground > 0.5) light *= vec3(1.2, 1.03, 0.6);
    // (the light of windows is laid on twice, that of lamps three times)
    frag = vec4(ground > 0.5 ? through(light, at, ground > 1.5 ? 2.0 : 3.0) : light, 1.0);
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
                &["#version 150\nprecision highp float;\n", crate::streets::GLSL_THROUGH, FS].concat(),
                MaterialParams {
                    pipeline_params: PipelineParams {
                        depth_test: Comparison::LessOrEqual,
                        // (see `behind`)
                        depth_write: true,
                        color_blend: Some(BlendState::new(Equation::Add, from, BlendFactor::One)),
                        ..Default::default()
                    },
                    uniforms: vec![UniformDesc::new("ground", UniformType::Float1), UniformDesc::new("shadow_matrix", UniformType::Mat4)],
                    textures: vec!["Shadow".into()],
                },
            )
        };
        Ok(Self { glow: paint(BlendFactor::One)?, ground: paint(BlendFactor::Value(BlendValue::DestinationColor))? })
    }

    /// The shadows that the light on the ground has to fill.
    pub fn set_shadows(&self, (shadows, view): (&Texture2D, Mat4)) {
        for paint in [&self.glow, &self.ground] {
            paint.set_uniform("shadow_matrix", view);
            paint.set_texture("Shadow", shadows.clone());
        }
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
            let c = if l.go { [0.34, 0.8, 0.27] } else { [1.0, 0.2, 0.07] };
            let color = Color::new(c[0], c[1], c[2], 0.42 * strength * facing);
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

    /// What falls out of the windows of cars onto the ground beside them. `cars`: where each stands, its
    /// windows, how much light is in it and how low its model goes. `burns`: see `meshes::burn`.
    pub fn draw_cars<'a>(
        &self,
        cars: impl Iterator<Item = (Mat4, &'a [Pane], f32, f32)>,
        (world, beds): (&World, &Beds),
        camera: &Camera3D,
        light: [f32; 3],
        burns: [f32; 2],
    ) {
        self.ground.set_uniform("ground", 2.0f32);
        gl_use_material(&self.ground);
        let ([r, g, b], time) = (light, get_time() as f32);
        for (at, panes, lit, low) in cars.filter(|c| camera.position.distance(c.0.w_axis.truncate()) < BESIDE) {
            // (as many as go into one drawing)
            for some in panes.chunks(50) {
                let mut mesh = Mesh { vertices: Vec::new(), indices: Vec::new(), texture: None };
                for p in some {
                    let burn = smr_game::meshes::burn(p.at.y, burns, time);
                    // (how far it is to the next window on this side)
                    let same = panes.iter().filter(|q| q.out.dot(p.out) > 0.5).map(|q| (q.at - p.at).dot(Vec3::Z.cross(p.out)).abs());
                    let next = same.filter(|d| *d > 1.0).fold(f32::MAX, f32::min);
                    beside(&mut mesh, at, (p, next), low, (world, beds), camera.position, Color::new(r, g, b, 0.68 * lit * burn));
                }
                for _ in 0..2 {
                    draw_mesh(&mesh);
                }
            }
        }
        gl_use_default_material();
    }

    /// `strength`: 0 by day, 1 at night.
    pub fn draw(&self, lamps: &[Lamp], (world, beds): (&World, &Beds), camera: &Camera3D, strength: f32) {
        if lamps.is_empty() || strength <= 0.0 {
            return;
        }
        let frustum = smr_game::frustum::Frustum::new(camera.matrix());
        let light = |l: &Lamp, s: f32| {
            let out = 1.0 - under(world, l.at, l.rails);
            Color::new(l.kind.color[0], l.kind.color[1], l.kind.color[2], s * strength * l.lit * out)
        };
        let seen: Vec<&Lamp> = lamps.iter().filter(|l| frustum.sees_sphere(l.at + l.ahead * l.long * 2.0, l.long * 3.0)).collect();
        self.ground.set_uniform("ground", 1.0f32);
        gl_use_material(&self.ground);
        for l in &seen {
            // (what is there is at most doubled by one; the night leaves little of it)
            let pool = pool(l, (world, beds), camera.position, light(l, l.kind.beam));
            for _ in 0..3 {
                draw_mesh(&pool);
            }
        }
        let each = seen.iter().flat_map(|l| l.each.iter().map(move |&(at, r)| (at, r, Some(l.ahead), light(l, l.kind.glow))));
        self.glows(each, camera.position);
    }

    /// The red lamps over the blocks at the ends of tracks.
    pub fn draw_ends(&self, ends: impl Iterator<Item = Vec3>, camera: &Camera3D, strength: f32) {
        let frustum = smr_game::frustum::Frustum::new(camera.matrix());
        let red = Color::new(1.0, 0.1, 0.04, 0.85 * strength);
        self.glows(ends.filter(|&at| frustum.sees_sphere(at, 80.0)).map(|at| (at, 3.4, None, red)), camera.position);
    }

    /// Lamps as the eye sees them: where each is, the radius of its glass, where it shines to (or all around) and
    /// its light. What is before one hides it.
    fn glows(&self, lamps: impl Iterator<Item = (Vec3, f32, Option<Vec3>, Color)>, eye: Vec3) {
        self.glow.set_uniform("ground", -1.0f32);
        gl_use_material(&self.glow);
        for (at, radius, ahead, color) in lamps {
            let far = eye.distance(at).max(1.0);
            let to = (eye - at) / far;
            // from behind nothing is seen of it, from the side little
            let faces = ahead.map_or(0.85, |a| ((a.dot(to) + 0.12) / 1.12).clamp(0.0, 1.0).powf(0.7));
            if faces <= 0.0 {
                continue;
            }
            let right = to.cross(Vec3::Z).normalize_or(Vec3::X);
            let up = right.cross(to);
            // from afar it is a spark still
            let wide = WIDE * radius.max(far * 0.0011);
            // nearer to the eye and as much smaller, or its glare would be cut off where it meets the engine
            let nearer = (wide * 0.6).min(45.0).min(far * 0.5);
            let size = wide * (1.0 - nearer / far);
            let color = Color { a: color.a * faces, ..color };
            let corner = |x: f32, y: f32| Vertex::new2(at + to * nearer + (right * x + up * y) * size, vec2(x, y), color);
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

/// From farther away the light beside a car is not seen.
const BESIDE: f32 = 9000.0;

/// The bed of track is flat so far from its middle, and ends so far from it.
const BED: [f32; 2] = [38.0, 55.0];

/// The beds of all tracks: light that falls beside a train lies on those next to it, not under them.
#[derive(Default)]
pub struct Beds {
    /// The state of the track they were made for.
    of: Option<u64>,
    /// By squares of `CELL`: a point of a track and which way it goes there.
    cells: std::collections::HashMap<[i32; 2], Vec<(Vec3, Vec2)>>,
}

impl Beds {
    const CELL: f32 = 64.0;
    /// How far apart the points are.
    const STEP: f32 = 24.0;

    fn cell(p: Vec2) -> [i32; 2] {
        (p / Self::CELL).floor().as_ivec2().to_array()
    }

    pub fn update(&mut self, of: u64, net: &Network) {
        if self.of.replace(of) == Some(of) {
            return;
        }
        self.cells.clear();
        for c in net.pieces.iter().map(|p| &p.curve) {
            let n = (c.length / Self::STEP).ceil().max(1.0) as usize;
            for t in (0..=n).map(|i| i as f32 / n as f32) {
                let p = Vec3::from(c.point(t));
                self.cells.entry(Self::cell(p.truncate())).or_default().push((p, Vec2::from_angle(c.heading(t))));
            }
        }
    }

    /// The height at a place: of the ground, or of a bed on it that is not far above `rails`, where the light comes from.
    /// Beds count as `wider` by so much to each side.
    fn height(&self, world: &World, p: Vec2, rails: f32, wider: f32) -> f32 {
        let ground = world.height_at(p.to_array());
        let [x, y] = Self::cell(p);
        let near = (-1..=1).flat_map(|i| (-1..=1).map(move |j| [x + i, y + j])).filter_map(|c| self.cells.get(&c)).flatten();
        near.filter(|(q, _)| q.z < rails + 25.0)
            .filter_map(|(q, way)| {
                let d = p - q.truncate();
                let aside = way.perp_dot(d).abs();
                let slope = ((aside - wider - BED[0]) / (BED[1] - BED[0])).clamp(0.0, 1.0);
                (way.dot(d).abs() <= Self::STEP && slope < 1.0).then_some(q.z + (ground - q.z) * slope)
            })
            .fold(ground, f32::max)
    }
}

/// How far something on rails at that height is inside of a tunnel, 0 to 1. In a cutting the ground is as low as
/// the track.
fn under(world: &World, at: Vec3, rails: f32) -> f32 {
    ((world.height_at([at.x, at.y]) - rails - 25.0) / 40.0).clamp(0.0, 1.0)
}

/// The light of one window on the ground beside its car: as wide as the window at first, then wider. Where
/// the light of the `next` window falls too, each gives its share only.
fn beside(mesh: &mut Mesh, at: Mat4, (pane, next): (&Pane, f32), low: f32, (world, beds): (&World, &Beds), eye: Vec3, color: Color) {
    const ALONG: u16 = 2;
    const AWAY: u16 = 7;
    let (middle, out) = (at.transform_point3(pane.at), at.transform_vector3(pane.out).normalize_or_zero());
    let half = pane.half * at.transform_vector3(Vec3::Z.cross(pane.out)).length();
    let along = Vec3::Z.cross(out).normalize_or_zero();
    let (rails, from) = (at.transform_point3(vec3(0.0, 0.0, low)).z, (middle - at.w_axis.truncate()).dot(out));
    let ground_at = |p: Vec3| beds.height(world, p.truncate(), rails, 0.0) + 3.0;
    // the lower the ground lies, the farther it goes, and the less is left of it
    let high = middle.z - ground_at(middle + out * 40.0);
    let left = (1.0 - (high - 80.0).max(0.0) / 70.0).clamp(0.0, 1.0) * (1.0 - under(world, at.w_axis.truncate(), rails));
    if left == 0.0 {
        return;
    }
    let reach = high.clamp(40.0, 100.0) * 1.15;
    let first = mesh.vertices.len() as u16;
    for (j, i) in (0..=AWAY).flat_map(|j| (0..=ALONG).map(move |i| (j, i))) {
        let (t, s) = (j as f32 / AWAY as f32, i as f32 / ALONG as f32 * 2.0 - 1.0);
        let away = 2.0 + t * reach;
        let wide = half * 1.25 + 20.0 * t;
        let share = (next / (2.0 * wide)).min(1.0);
        let p = middle + out * away + along * (s * wide);
        let ground = ground_at(p);
        let slope = ((from + away - BED[0]) / (BED[1] - BED[0])).clamp(0.0, 1.0);
        let on = p.truncate().extend(ground.max(rails + (ground - rails) * slope));
        let on = on + (eye - on).normalize_or_zero() * (2.0 + on.distance(eye) * 0.002);
        mesh.vertices.push(Vertex::new2(on, vec2(s, t), Color { a: color.a * left * share, ..color }));
    }
    let row = ALONG + 1;
    // no curtain of light from a bridge down to the ground
    let steep = |a: u16| (mesh.vertices[a as usize].position.z - mesh.vertices[(a + row) as usize].position.z).abs() > 30.0;
    // (and no sharp edge where it ends there)
    let ends: Vec<u16> = (0..AWAY * row).map(|k| first + k).filter(|&a| steep(a)).collect();
    let quads: Vec<u16> =
        (0..AWAY).flat_map(|j| (0..ALONG).map(move |i| first + j * row + i)).filter(|&a| !steep(a) && !steep(a + 1)).collect();
    for a in ends {
        mesh.vertices[a as usize].color[3] = 0;
    }
    mesh.indices.extend(quads.into_iter().flat_map(|a| [a, a + 1, a + row + 1, a, a + row + 1, a + row]));
}

/// The light on the ground ahead, over hills and embankments. Its cells run along the track and not apart
/// with the light, a fifth of the way to the next track wide: so their edges lie on those of the beds, which
/// would cut wedges out of it otherwise.
fn pool(l: &Lamp, (world, beds): (&World, &Beds), eye: Vec3, color: Color) -> Mesh {
    /// So many go into one drawing.
    const INDICES: usize = 4900;
    const CELL: f32 = smr_game::parallel::SPACING / 5.0;
    let flat = l.ahead.truncate().normalize_or_zero();
    let side = vec2(-flat.y, flat.x);
    let wide = |t: f32| l.long * (0.16 + 0.75 * t);
    let half = (wide(1.0) / CELL).ceil().min(34.0) as i32;
    let row = 2 * half as usize + 1;
    let long = (INDICES / 6 / (row - 1)).min(24);
    let mut vertices = Vec::with_capacity(row * (long + 1));
    for i in 0..=long {
        let t = i as f32 / long as f32;
        for j in -half..=half {
            let aside = j as f32 * CELL;
            let p = l.at.truncate() + flat * (t * l.long * l.kind.reach) + side * aside;
            let track = l.rails + l.ahead.z * t * l.long * l.kind.reach + 3.0;
            // (a bed counts a little wider than it is, for where the track bends)
            let ground = beds.height(world, p, track.max(l.rails), CELL * 0.8) + 3.0;
            // the farther below the lamp, the less gets there, and nothing on the hill over a tunnel
            let over = ((ground - track - 50.0) / 50.0).clamp(0.0, 1.0);
            let left = (1.0 - (l.rails - ground).max(0.0) / l.long).clamp(0.0, 1.0) * (1.0 - over);
            // a little towards the eye, so that it lies on the ground, and not in front of what stands there
            let on = p.extend(ground);
            let on = on + (eye - on).normalize_or_zero() * (2.0 + on.distance(eye) * 0.002);
            vertices.push(Vertex::new2(on, vec2(aside / wide(t), t), Color { a: color.a * left, ..color }));
        }
    }
    let quads = (0..long).flat_map(|i| (0..row - 1).map(move |j| i * row + j)).map(|a| [a, a + 1, a + row + 1, a + row]);
    // no curtain of light from a bridge down to the ground, and no sharp edge where it ends there
    let steep = |q: &[usize; 4]| {
        let z = q.map(|k| vertices[k].position.z);
        z.iter().fold(f32::MIN, |a, &b| a.max(b)) - z.iter().fold(f32::MAX, |a, &b| a.min(b)) >= l.long * 0.2
    };
    let (gone, quads): (Vec<_>, Vec<_>) = quads.partition(steep);
    gone.into_iter().flatten().for_each(|k| vertices[k].color[3] = 0);
    let indices = quads.into_iter().flat_map(|[a, b, c, d]| [a, b, c, a, c, d]).map(|k| k as u16).collect();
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
