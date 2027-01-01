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

/// The light of a lamp on the ground, laid over what is there `times` times. That is dark already where
/// the moon throws a shadow; the lamp knows nothing of the moon and has to be as bright there.
pub const GLSL_THROUGH: &str = r#"
uniform mat4 shadow_matrix;
uniform sampler2D Shadow;
vec3 through(vec3 light, vec3 at, float times) {
    float left = sqrt(texture(Shadow, (shadow_matrix * vec4(at, 1.0)).xy * 0.5 + 0.5).r);
    return pow(1.0 + (pow(1.0 + light, vec3(times)) - 1.0) / max(left, 0.4), vec3(1.0 / times)) - 1.0;
}
"#;

/// How often the light is laid on the ground: what is there is at most doubled by one, and the night
/// leaves little of it.
const TIMES: usize = 3;

const FS: &str = r#"
in vec2 uv;
in vec4 col;
in vec3 at;
out vec4 frag;
uniform sampler2D Texture;
void main() { frag = vec4(through(col.rgb * texture(Texture, uv).r, at, 3.0), 1.0); }
"#;

/// The glow in the air over a town, a soft round of light.
const AIR: &str = r#"#version 150
precision highp float;
in vec2 uv;
in vec4 col;
out vec4 frag;
void main() {
    vec2 p = uv * 2.0 - 1.0;
    float left = max(1.0 - dot(p, p), 0.0);
    // (a little uneven, or its steps would show in the dark)
    float grain = fract(sin(dot(gl_FragCoord.xy, vec2(12.99, 78.23))) * 43758.5) - 0.5;
    frag = vec4(max(col.rgb * left * left + grain / 255.0 * step(0.001, left), 0.0), 1.0);
}
"#;

/// The size of a dot of the picture, and how many of them a tile of the ground has on a side.
const DOT: f32 = 14.0;
const TILE: usize = 4;
/// How far in front of a wall its lamps hang, and how far apart.
const OUT: f32 = 16.0;
const APART: f32 = 80.0;
/// How far the light of a row of windows reaches over the ground before it.
const SILL: f32 = 75.0;
/// The light that the walls see lies on one picture of the whole map with so many dots on a side.
const MAP: usize = 1024;
/// How strong the light is on the ground and at the foot of the walls.
const GROUND: f32 = 2.7;
pub const WALLS: f32 = 2.5;
/// How far the lamps of a town melt together, and how strong its glow is in the air at most.
const MELT: f32 = 170.0;
const GLOW: f32 = 0.2;

/// The light a picture lies on the ground with. It can at most double what is there; a stronger one
/// keeps its colour, where red cut off at the end would leave it green.
fn on_the_ground(color: [f32; 3]) -> [f32; 3] {
    let most = color.iter().fold(1.0f32, |m, c| m.max(GROUND * c));
    color.map(|c| GROUND * c / most)
}

/// How much of the light of a lamp is left from this far away: many small ones close together would be
/// so many fires.
pub fn from_afar(far: f32) -> f32 {
    1.0 - 0.55 * ((far - 2000.0) / 6000.0).clamp(0.0, 1.0)
}

/// How bright something is, dot by dot from a low corner on.
struct Dots {
    low: Vec2,
    wide: usize,
    high: usize,
    bright: Vec<u8>,
}

impl Dots {
    /// At a place, mixed of the four around it.
    fn at(&self, p: Vec2) -> f32 {
        let q = (p - self.low) / DOT - 0.5;
        let (x, y) = (q.x.floor(), q.y.floor());
        let dot = |x: f32, y: f32| {
            let inside = x >= 0.0 && y >= 0.0 && (x as usize) < self.wide && (y as usize) < self.high;
            if inside { self.bright[y as usize * self.wide + x as usize] as f32 } else { 0.0 }
        };
        let (fx, fy) = (q.x - x, q.y - y);
        (dot(x, y) * (1.0 - fx) + dot(x + 1.0, y) * fx) * (1.0 - fy) + (dot(x, y + 1.0) * (1.0 - fx) + dot(x + 1.0, y + 1.0) * fx) * fy
    }

    fn end(&self) -> Vec2 {
        self.low + vec2(self.wide as f32, self.high as f32) * DOT
    }
}

struct Town {
    sheet: Texture2D,
    /// What falls on the walls.
    seen: Dots,
    /// Pieces of ground, small enough for one drawing each.
    ground: Vec<Mesh>,
    middle: Vec3,
    reach: f32,
    /// Where its houses are, how far around that they go, and the part of a large town it is.
    heart: Vec3,
    round: f32,
    size: f32,
    /// The feet of its lanterns, and those themselves.
    lanterns: Vec<Vec3>,
    posts: Vec<Mesh>,
}

/// What `picture` has made.
type Picture = Option<(Vec2, usize, usize, Vec<u8>, Vec<u8>)>;

/// A town whose light is worked out beside the game: a large one takes longer than a frame may.
struct Coming {
    town: usize,
    key: u64,
    /// The ground of a station.
    station: Option<Plot>,
    feet: Vec<Vec3>,
    lanterns: Vec<Vec3>,
    posts: Vec<Mesh>,
    picture: std::sync::mpsc::Receiver<Picture>,
}

pub struct Streets {
    paint: Paint,
    air: Paint,
    lamp: Paint,
    of: Option<u64>,
    /// By city, each with what it was lit for, and those still to look at.
    towns: Vec<Option<(u64, Town)>>,
    todo: std::collections::VecDeque<usize>,
    /// The one that is being worked out beside the game.
    coming: Option<Coming>,
    /// The light before the walls of all towns, and how wide the map is.
    walls: Option<(Texture2D, f32)>,
}

/// The ground a house stands on: its corners, one after another.
type Plot = [Vec2; 4];

impl Streets {
    pub fn new() -> anyhow::Result<Self> {
        use miniquad::*;
        let paint = Paint::new(
            VS,
            &["#version 150\nprecision highp float;\n", GLSL_THROUGH, FS].concat(),
            MaterialParams {
                pipeline_params: PipelineParams {
                    depth_test: Comparison::LessOrEqual,
                    // (see `headlights::behind`)
                    depth_write: true,
                    color_blend: Some(BlendState::new(Equation::Add, BlendFactor::Value(BlendValue::DestinationColor), BlendFactor::One)),
                    ..Default::default()
                },
                uniforms: vec![UniformDesc::new("shadow_matrix", UniformType::Mat4)],
                textures: vec!["Shadow".into()],
            },
        )?;
        let glow = |depth_test| {
            Paint::new(
                VS,
                AIR,
                MaterialParams {
                    pipeline_params: PipelineParams {
                        depth_test,
                        depth_write: true,
                        color_blend: Some(BlendState::new(Equation::Add, BlendFactor::One, BlendFactor::One)),
                        ..Default::default()
                    },
                    ..Default::default()
                },
            )
        };
        let (air, lamp) = (glow(Comparison::Always)?, glow(Comparison::LessOrEqual)?);
        Ok(Self { paint, air, lamp, of: None, towns: Vec::new(), todo: Default::default(), coming: None, walls: None })
    }

    /// Light the streets of the towns, if anything changed: `of` stands for all that matters. A few at a
    /// time, as rivals lay track all the time. `towns`: the ground of the `houses`. `posts`: there are
    /// lanterns in them. `stations`: each is lit like a small town.
    pub fn light(
        &mut self,
        of: u64,
        houses: &[Vec<(Rc<Solid>, Mat4)>],
        towns: &[Vec<Plot>],
        monuments: &[Vec<usize>],
        stations: &[smr_game::stands::Lit],
        world: &World,
        year: i32,
        posts: bool,
    ) {
        const AT_ONCE: std::time::Duration = std::time::Duration::from_millis(2);
        let first = self.towns.len() < towns.len();
        let count = towns.len() + stations.len();
        while self.towns.len() > count {
            let gone = self.towns.pop().flatten().map(|t| (t.1.seen.low, t.1.seen.end()));
            self.onto_walls(self.towns.len(), gone, world);
        }
        self.towns.resize_with(count, || None);
        if self.of.replace(of) != Some(of) {
            for k in 0..count {
                if !self.todo.contains(&k) {
                    self.todo.push_back(k);
                }
            }
        }
        if let Some(c) = &self.coming {
            match c.picture.try_recv() {
                Ok(picture) => {
                    let c = self.coming.take().expect("just seen");
                    // (it may be gone by now)
                    if c.town < count {
                        self.show(c, picture, world);
                    }
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => return,
                // it failed: that town stays as it is
                Err(_) => self.coming = None,
            }
            return;
        }
        if self.todo.is_empty() {
            return;
        }
        let ground: Vec<Vec<Plot>> = towns.iter().cloned().chain(stations.iter().map(|s| vec![s.plot])).collect();
        let start = std::time::Instant::now();
        while first || start.elapsed() < AT_ONCE {
            let Some(k) = self.todo.pop_front() else { return };
            let Some(plots) = ground.get(k) else { continue };
            let others = smr_game::paving::neighbours(&ground, k, OUT + 40.0);
            // (every five years is often enough)
            let year = year - year.rem_euclid(5);
            let station = k.checked_sub(towns.len()).map(|k| &stations[k]);
            let none = Vec::new();
            let monuments = monuments.get(k).filter(|_| station.is_none()).unwrap_or(&none);
            // (a railway has good lamps, in a village as well)
            let lamps = crate::period::streets(year, if station.is_some() { usize::MAX } else { plots.len() });
            let lanterns = match station {
                Some(s) => {
                    let own = s.lamps.iter().map(|&l| l - (smr_game::lanterns::light(l) - l));
                    let taller = Vec3::Z * smr_game::lanterns::TALLER;
                    own.chain(s.posts.iter().filter(|_| posts).map(|&p| p + taller)).collect()
                }
                None if posts => smr_game::lanterns::places(plots, &others, monuments, lamps.share, world),
                None => Vec::new(),
            };
            // most towns are as they were
            let key = key(plots, &others, &lanterns, &lamps, world);
            if self.towns[k].as_ref().is_some_and(|t| t.0 == key) {
                continue;
            }
            // one station more or less, and all after it have another number
            if let Some(other) = self.towns.iter().position(|t| t.as_ref().is_some_and(|t| t.0 == key)) {
                self.towns.swap(k, other);
                continue;
            }
            let middle = |p: &Plot| (p[0] + p[2]) * 0.5;
            let feet: Vec<Vec3> = match station {
                Some(s) => vec![middle(&s.plot).extend(s.root.w_axis.z)],
                None => houses.get(k).into_iter().flatten().zip(plots).map(|(h, p)| middle(p).extend(h.1.w_axis.z)).collect(),
            };
            // (a station's own lamps have posts in its model)
            let ours = station.map_or(0, |s| s.lamps.len());
            let posts = match station {
                Some(s) if lanterns.len() > ours => smr_game::lanterns::posts(&s.posts, smr_game::lanterns::TALLER).into_iter().collect(),
                Some(_) => Vec::new(),
                None => lanterns.chunks(24).filter_map(|l| smr_game::lanterns::posts(l, 0.0)).collect(),
            };
            let (send, picture) = std::sync::mpsc::channel();
            let of = (plots.clone(), others, monuments.clone(), lanterns.clone());
            let work = move || {
                let (plots, others, monuments, lanterns) = of;
                // (nobody waits for it any more when another game was loaded)
                let _ = send.send(self::picture(&plots, &others, &monuments, &lanterns, &lamps));
            };
            let coming = Coming { town: k, key, station: station.map(|s| s.plot), feet, lanterns, posts, picture };
            if first {
                work();
                let picture = coming.picture.recv().ok().flatten();
                self.show(coming, picture, world);
            } else {
                std::thread::spawn(work);
                self.coming = Some(coming);
                return;
            }
        }
    }

    /// Put the light of a town where its old one was.
    fn show(&mut self, c: Coming, picture: Picture, world: &World) {
        let Coming { town: k, key, station, feet, lanterns, posts, .. } = c;
        let before = self.towns[k].take().map(|t| (t.1.seen.low, t.1.seen.end()));
        self.towns[k] = picture.map(|(low, wide, high, mut dots, bright)| {
            // the ground below a platform has none of its light, nor has what is right beside it
            if let Some(plot) = station {
                for (k, d) in dots.iter_mut().enumerate() {
                    let p = low + (vec2((k % wide) as f32, (k / wide) as f32) + 0.5) * DOT;
                    if smr_game::lanterns::inside(&plot, p, 30.0) {
                        *d = 0;
                    }
                }
            }
            let seen = Dots { low, wide, high, bright };
            (key, Town { lanterns, posts, ..Town::new(seen, &dots, &feet, world) })
        });
        self.onto_walls(k, before, world);
    }

    /// Write what town `k` has before its walls into the picture of the map, also where it was `before`.
    fn onto_walls(&mut self, k: usize, before: Option<(Vec2, Vec2)>, world: &World) {
        let (sheet, across) = self.walls.get_or_insert_with(|| {
            let sheet = Texture2D::from_rgba8(MAP as u16, MAP as u16, &[0; MAP * MAP * 4]);
            sheet.set_filter(FilterMode::Linear);
            (sheet, world.grid as f32 * smr_game::world::SPACING)
        });
        let now = self.towns.get(k).and_then(|t| t.as_ref()).map(|t| (t.1.seen.low, t.1.seen.end()));
        let dot = *across / MAP as f32;
        let clip = |v: f32| (v.max(0.0) as usize).min(MAP);
        let of = |v: f32| (v + *across / 2.0) / dot;
        // (each by itself: a station may have been somewhere else on the map)
        for (low, end) in before.into_iter().chain(now) {
            let [x0, y0, x1, y1] = [clip(of(low.x)), clip(of(low.y)), clip(of(end.x).ceil()), clip(of(end.y).ceil())];
            if x0 >= x1 || y0 >= y1 {
                continue;
            }
            let here = |d: &&Dots| (d.low - dot).cmplt(end).all() && (d.end() + dot).cmpgt(low).all();
            let all: Vec<&Dots> = self.towns.iter().flatten().map(|t| &t.1.seen).filter(here).collect();
            let mut bytes = Vec::with_capacity((x1 - x0) * (y1 - y0) * 4);
            for (y, x) in (y0..y1).flat_map(|y| (x0..x1).map(move |x| (y, x))) {
                let p = (vec2(x as f32, y as f32) + 0.5) * dot - *across / 2.0;
                let most = all.iter().map(|d| d.at(p)).fold(0.0, f32::max);
                bytes.extend([most as u8, most as u8, most as u8, 255]);
            }
            let image = Image { bytes, width: (x1 - x0) as u16, height: (y1 - y0) as u16 };
            sheet.update_part(&image, x0 as i32, y0 as i32, (x1 - x0) as i32, (y1 - y0) as i32);
        }
    }

    /// The light before the walls, a picture of the whole map, and one over how wide that is.
    pub fn walls(&self) -> Option<(&Texture2D, f32)> {
        self.walls.as_ref().map(|(t, across)| (t, 1.0 / across))
    }

    /// All of it is of no use any more.
    pub fn forget(&mut self) {
        self.walls = None;
        self.of = None;
        self.towns.clear();
        self.todo.clear();
        self.coming = None;
    }

    /// The posts of the lanterns, by day as well.
    pub fn draw_posts(&self, camera: &Camera3D) {
        let frustum = Frustum::new(camera.matrix());
        // from farther away even their heads are thinner than a dot of the screen: nobody sees them go
        let near = |t: &&Town| camera.position.distance(t.middle) < t.reach + 15_000.0 && frustum.sees_sphere(t.middle, t.reach);
        self.towns.iter().flatten().map(|t| &t.1).filter(near).flat_map(|t| &t.posts).for_each(draw_mesh);
    }

    /// `strength`: 0 by day, 1 at night.
    pub fn draw(&self, camera: &Camera3D, light: &crate::period::Streets, strength: f32, shadows: (&Texture2D, Mat4)) {
        let frustum = Frustum::new(camera.matrix());
        self.paint.set_uniform("shadow_matrix", shadows.1);
        self.paint.set_texture("Shadow", shadows.0.clone());
        gl_use_material(&self.paint);
        for t in self.towns.iter().flatten().map(|t| &t.1).filter(|t| frustum.sees_sphere(t.middle, t.reach)) {
            // the more the lamps melt into one glow, the less each of them dazzles
            let [r, g, b] =
                on_the_ground(light.color).map(|c| c * strength * (1.0 - 0.3 * light.aura) * from_afar(camera.position.distance(t.middle)));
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
                for _ in 0..TIMES {
                    draw_mesh(&mesh);
                }
            }
        }
        gl_use_material(&self.air);
        let most = light.color.iter().fold(0.01f32, |m, c| m.max(*c));
        for t in self.towns.iter().flatten().map(|t| &t.1).filter(|t| frustum.sees_sphere(t.heart, t.round * 1.5)) {
            let to = camera.position - t.heart;
            let far = to.length();
            let to = to.normalize_or(Vec3::Z);
            let side = Vec3::Z.cross(to).normalize_or(Vec3::X);
            // flatter the lower one looks at it; within the town there is no glow over it to see
            let (wide, high) = (side * t.round, to.cross(side) * t.round * (0.35 + 0.65 * to.z.abs()));
            let strong = GLOW * light.aura * t.size * strength * (far / t.round - 0.4).clamp(0.0, 1.0) / most;
            let [r, g, b] = light.color.map(|c| c * strong);
            let corner = |x: f32, y: f32| Vertex::new2(t.heart + wide * x + high * y, vec2(x, y) * 0.5 + 0.5, Color::new(r, g, b, 1.0));
            let vertices = vec![corner(-1.0, -1.0), corner(1.0, -1.0), corner(1.0, 1.0), corner(-1.0, 1.0)];
            draw_mesh(&Mesh { vertices, indices: vec![0, 1, 2, 0, 2, 3], texture: None });
        }
        // The lanterns themselves: panes with light behind them, and a little glow around. The roof of each is before
        // both for who looks down on it. From afar it would leave nothing to see, so there they come before it.
        gl_use_material(&self.lamp);
        let mut mesh = Mesh { vertices: Vec::new(), indices: Vec::new(), texture: None };
        for foot in self.towns.iter().flatten().flat_map(|t| &t.1.lanterns).filter(|f| frustum.sees_sphere(**f, 80.0)) {
            let at = smr_game::lanterns::light(*foot);
            let to = camera.position - at;
            let far = to.length();
            let to = to.normalize_or(Vec3::Z);
            let side = Vec3::Z.cross(to).normalize_or(Vec3::X);
            let up = to.cross(side);
            let afar = ((far - 1800.0) / 2200.0).clamp(0.0, 1.0);
            let color = |strong: f32| {
                let [r, g, b] = light.color.map(|c| (c / most).powf(0.8) * strong * strength);
                Color::new(r, g, b, 1.0)
            };
            let mut four = |corners: [(Vec3, Vec2); 4], c: Color| {
                let first = mesh.vertices.len() as u16;
                mesh.vertices.extend(corners.map(|(p, uv)| Vertex::new2(p, uv, c)));
                mesh.indices.extend([0, 1, 2, 0, 2, 3].map(|i| first + i));
            };
            if afar < 1.0 {
                smr_game::lanterns::panes(at).into_iter().for_each(|p| four(p.map(|p| (p, Vec2::splat(0.5))), color(0.8 * (1.0 - afar))));
            }
            for (size, strong) in
                [((far * 0.0017).max(5.5), afar * (0.55 + 0.45 * from_afar(far))), ((far * 0.0035).max(24.0), 0.2 * from_afar(far))]
            {
                let corner = |x: f32, y: f32| (at + to * 6.0 * afar + (side * x + up * y) * size, vec2(x, y) * 0.5 + 0.5);
                if strong > 0.0 {
                    four([corner(-1.0, -1.0), corner(1.0, -1.0), corner(1.0, 1.0), corner(-1.0, 1.0)], color(strong));
                }
            }
            // (one drawing takes 5000 indices)
            if mesh.indices.len() > 4900 {
                draw_mesh(&mesh);
                mesh.vertices.clear();
                mesh.indices.clear();
            }
        }
        if !mesh.indices.is_empty() {
            draw_mesh(&mesh);
        }
        gl_use_default_material();
    }
}

impl Town {
    fn new(seen: Dots, dots: &[u8], feet: &[Vec3], world: &World) -> Self {
        let (low, wide, high) = (seen.low, seen.wide, seen.high);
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
                    // a slope above or below the houses is beyond their lamps, and so are water and what is beyond the map
                    let near = feet.iter().min_by(|a, b| a.truncate().distance_squared(p).total_cmp(&b.truncate().distance_squared(p)));
                    let left = near.map_or(0.0, |f| 1.0 - (((f.z - z).abs() - 25.0) / 50.0).clamp(0.0, 1.0));
                    let left = if world.is_wet_at(p.to_array()) { 0.0 } else { left };
                    Vertex::new2(p.extend(z), dot / vec2(wide as f32, high as f32), Color::new(left, left, left, 1.0))
                })
                .collect();
            ground.push(Mesh { vertices, indices, texture: None });
        }
        let half = vec2(wide as f32, high as f32) * DOT * 0.5;
        let middle = low + half;
        let heart = feet.iter().sum::<Vec3>() / feet.len().max(1) as f32;
        let round = 1.9 * (feet.iter().map(|f| f.distance_squared(heart)).sum::<f32>() / feet.len().max(1) as f32).sqrt() + 250.0;
        let size = (feet.len() as f32 / 60.0).min(1.0);
        Self {
            lanterns: Vec::new(),
            posts: Vec::new(),
            sheet,
            seen,
            ground,
            heart: heart + Vec3::Z * 60.0,
            round,
            size,
            middle: middle.extend(world.height_at(middle.to_array())),
            reach: half.length() + 200.0,
        }
    }
}

/// Stands for all that the light of a town depends on: its houses, lanterns and the ground.
fn key(plots: &[Plot], others: &[Plot], lanterns: &[Vec3], lamps: &crate::period::Streets, world: &World) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::hash::DefaultHasher::new();
    let corners = || plots.iter().flatten().copied();
    corners().chain(others.iter().flatten().copied()).for_each(|p| p.to_array().map(f32::to_bits).hash(&mut h));
    lanterns.iter().for_each(|p| p.to_array().map(f32::to_bits).hash(&mut h));
    [lamps.share, lamps.reach, lamps.aura].map(f32::to_bits).hash(&mut h);
    if let (Some(low), Some(high)) = (corners().reduce(Vec2::min), corners().reduce(Vec2::max)) {
        for k in 0..40 * 40 {
            let p = low - MELT + (high - low + 2.0 * MELT) * vec2((k % 40) as f32, (k / 40) as f32) / 39.0;
            (world.surface_at(p.to_array()).0 as i32).hash(&mut h);
        }
    }
    h.finish()
}

fn inside(plot: &Plot, p: Vec2) -> bool {
    (0..4).all(|k| (plot[(k + 1) % 4] - plot[k]).perp_dot(p - plot[k]) > 0.0)
}

/// How bright the ground of a town is: its low corner, how many dots it has across and up, and those;
/// and the same of what falls on the walls.
fn picture(plots: &[Plot], others: &[Plot], monuments: &[usize], lanterns: &[Vec3], lamps: &crate::period::Streets) -> Picture {
    let corners = || plots.iter().flatten().copied();
    let edge = OUT + lamps.reach.max(MELT * 2.0) + DOT * 2.0;
    let low = corners().reduce(Vec2::min)? - edge;
    let size = (corners().reduce(Vec2::max)? + edge - low) / DOT;
    let whole = |v: f32| (v.ceil() as usize).div_ceil(TILE) * TILE;
    let (wide, high) = (whole(size.x), whole(size.y));
    if wide.max(high) > 2048 {
        return None;
    }
    let mut sum = vec![0f32; wide * high];
    for (_, plot) in plots.iter().enumerate().filter(|(n, _)| !monuments.contains(n)) {
        // what falls out of windows and doors, less than from a lantern; from a hut on its own the least
        let (reach, strong) = if smr_game::paving::in_town(plots, plot) { (0.8 * lamps.reach, 0.4) } else { (0.5 * lamps.reach, 0.5) };
        for k in 0..4 {
            let (a, b) = (plot[k], plot[(k + 1) % 4]);
            let along = (b - a).normalize_or_zero();
            let out = vec2(along.y, -along.x);
            // all along it a little of the many windows over each other, more with the years
            let long = (b - a).length();
            // (where it is not against another house)
            let parts = (long / DOT).ceil().max(1.0);
            let open: Vec<bool> = (0..parts as usize)
                .map(|i| {
                    let at = a + along * long * (i as f32 + 0.5) / parts + out * OUT;
                    !plots.iter().chain(others).any(|p| inside(p, at))
                })
                .collect();
            let (from, to) = (a.min(b) - SILL, a.max(b) + SILL);
            let (from, to) = (((from - low) / DOT).max(Vec2::ZERO), ((to - low) / DOT).ceil());
            for y in from.y as usize..(to.y as usize).min(high) {
                for x in from.x as usize..(to.x as usize).min(wide) {
                    let p = low + (vec2(x as f32, y as f32) + 0.5) * DOT - a;
                    let (beside, before) = (p.dot(along), p.dot(out));
                    let past = (beside - long).max(-beside).max(0.0);
                    let part = (beside / long.max(1.0) * parts).clamp(0.0, parts - 1.0) as usize;
                    if !open[part] {
                        continue;
                    }
                    let front = (before / DOT + 0.5).clamp(0.0, 1.0);
                    let near = (1.0 - before.hypot(past) / SILL).max(0.0);
                    sum[y * wide + x] += (0.1 + 0.25 * lamps.share) * front * near * near * (3.0 - 2.0 * near);
                }
            }
            let count = (long / APART).round().max(1.0) as usize;
            for i in 0..count {
                // the same lamps every time the town is lit, also when it has grown
                let seed = smr_game::lanterns::seed(plot, k * 16 + i);
                let [lit, bright] = [seed >> 22, (seed >> 12) & 1023].map(|v| v as f32 / 1023.0);
                let at = a.lerp(b, (i as f32 + 0.5) / count as f32) + out * OUT;
                if lit > lamps.share || plots.iter().chain(others).any(|p| inside(p, at)) {
                    continue;
                }
                let bright = strong * (0.55 + 0.45 * bright);
                let from = ((at - reach - low) / DOT).max(Vec2::ZERO);
                let to = ((at + reach - low) / DOT).ceil();
                for y in from.y as usize..(to.y as usize).min(high) {
                    for x in from.x as usize..(to.x as usize).min(wide) {
                        let p = low + (vec2(x as f32, y as f32) + 0.5) * DOT - at;
                        // nothing gets through the wall behind it
                        let front = ((p.dot(out) + OUT) / DOT + 0.5).clamp(0.0, 1.0);
                        let near = (1.0 - p.length_squared() / (reach * reach)).max(0.0);
                        sum[y * wide + x] += bright * front * near * near;
                    }
                }
            }
        }
    }
    // a wall has little of that: nobody would see where it comes from
    let mut seen: Vec<f32> = sum.iter().map(|v| 0.2 * v).collect();
    // many lamps together are not as many times brighter
    for at in lanterns.iter().map(|l| l.truncate()) {
        let reach = 0.9 * lamps.reach;
        let from = ((at - reach - low) / DOT).max(Vec2::ZERO);
        let to = ((at + reach - low) / DOT).ceil();
        for y in from.y as usize..(to.y as usize).min(high) {
            for x in from.x as usize..(to.x as usize).min(wide) {
                let p = low + (vec2(x as f32, y as f32) + 0.5) * DOT - at;
                let near = (1.0 - p.length_squared() / (reach * reach)).max(0.0);
                // (flat in the middle: a small bright spot looks like a fire)
                let bright = near * near * (3.0 - 2.0 * near);
                sum[y * wide + x] += 0.75 * bright;
                seen[y * wide + x] += 1.1 * bright;
            }
        }
    }
    let glow = melted(&sum.iter().map(|v| 1.0 - (-v).exp()).collect::<Vec<_>>(), wide, high);
    let all = sum.iter().zip(&glow).map(|(v, g)| v * (1.0 - 0.55 * lamps.aura) + 0.7 * lamps.aura * g);
    let byte = |v: f32| (255.0 * (1.0 - (-v).exp())) as u8;
    Some((low, wide, high, all.map(byte).collect(), seen.into_iter().map(byte).collect()))
}

/// The light of all lamps spread over `MELT` around each.
fn melted(sum: &[f32], wide: usize, high: usize) -> Vec<f32> {
    let half = (MELT / DOT / 2.0).round() as usize;
    let along = |from: &[f32], count: usize, step: usize, start: usize, to: &mut [f32]| {
        let at = |i: usize| from[start + i * step];
        let mut all: f32 = (0..half.min(count)).map(at).sum();
        for i in 0..count {
            all += if i + half < count { at(i + half) } else { 0.0 };
            all -= if i > half { at(i - half - 1) } else { 0.0 };
            to[start + i * step] = all / (2 * half + 1) as f32;
        }
    };
    let mut now = sum.to_vec();
    let mut next = now.clone();
    // three times along both ways is as good as round
    for _ in 0..3 {
        (0..high).for_each(|y| along(&now, wide, 1, y * wide, &mut next));
        (0..wide).for_each(|x| along(&next, high, wide, x, &mut now));
    }
    now
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_glow_spreads_and_loses_nothing() {
        let mut one = vec![0.0; 60 * 50];
        one[25 * 60 + 30] = 1.0;
        let all = melted(&one, 60, 50);
        assert!((all.iter().sum::<f32>() - 1.0).abs() < 1e-3);
        assert!(all[25 * 60 + 30] < 0.05 && all[25 * 60 + 38] > 0.0 && all[0].abs() < 1e-6);
    }

    #[test]
    fn strong_light_keeps_its_colour() {
        let [r, g, b] = on_the_ground([0.52, 0.42, 0.28]);
        assert!(r == 1.0 && (g / r - 0.42 / 0.52).abs() < 1e-5 && (b / r - 0.28 / 0.52).abs() < 1e-5);
        assert_eq!(on_the_ground([0.2, 0.1, 0.05]), [0.2, 0.1, 0.05].map(|c| GROUND * c));
    }

    const HOUSE: Plot = [vec2(0.0, 0.0), vec2(200.0, 0.0), vec2(200.0, 200.0), vec2(0.0, 200.0)];

    #[test]
    fn light_falls_on_the_street_and_not_into_the_house() {
        let lamps = crate::period::Streets { color: [1.0; 3], share: 1.0, reach: 90.0, aura: 0.0 };
        let (low, wide, high, dots, _) = picture(&[HOUSE], &[], &[], &[], &lamps).unwrap();
        assert_eq!((wide % TILE, high % TILE, dots.len()), (0, 0, wide * high));
        let at = |p: Vec2| {
            let d = (p - low) / DOT;
            dots[d.y as usize * wide + d.x as usize]
        };
        assert!(at(vec2(100.0, -20.0)) > 60, "{}", at(vec2(100.0, -20.0)));
        assert_eq!((at(vec2(100.0, 100.0)), at(low + 1.0)), (0, 0));
        assert!(picture(&[], &[], &[], &[], &lamps).is_none());
    }

    #[test]
    fn a_wall_against_another_house_has_no_lamps() {
        let next = HOUSE.map(|p| p + vec2(200.0, 0.0));
        let lamps = crate::period::Streets { color: [1.0; 3], share: 1.0, reach: 40.0, aura: 0.0 };
        let (low, wide, _, dots, _) = picture(&[HOUSE, next], &[], &[], &[], &lamps).unwrap();
        let d = (vec2(200.0, 100.0) - low) / DOT;
        assert_eq!(dots[d.y as usize * wide + d.x as usize], 0);
    }
}
