//! Meshes kept in the graphics card's memory and the lit shader that draws them: still ones, and
//! ones whose vertices follow bones. The card moves those, as the original's does; a pose is a
//! few matrices for each part.

use crate::direct::{self, Buffer, Line, Mesh, Takes, picture};
use crate::model::{Adds, Binding, Model, SubMesh, Surface};
use crate::sliding::{Rows, STILL, Slides};
use anyhow::Result;
use macroquad::miniquad as mq;
use macroquad::prelude::*;
use std::cell::{Cell, RefCell};

/// Bones a part may have; the game's have 28 at most.
const BONES: usize = 32;

/// `facing(k)` and `colour(k)`: what is in the numbers of a [`Packed`].
pub(crate) const GLSL_PACKED: &str = r#"
vec3 facing(float k) {
    vec2 p = vec2(floor(k / 4096.0), mod(k, 4096.0)) / 2047.0 - 1.0;
    vec3 n = vec3(p, 1.0 - abs(p.x) - abs(p.y));
    if (n.z < 0.0) n.xy = (1.0 - abs(p.yx)) * vec2(p.x >= 0.0 ? 1.0 : -1.0, p.y >= 0.0 ? 1.0 : -1.0);
    return normalize(n);
}
vec3 colour(float k) {
    return vec3(floor(k / 65536.0), mod(floor(k / 256.0), 256.0), mod(k, 256.0)) / 255.0;
}
"#;

const VS: &str = r#"
attribute vec4 place;
attribute vec4 look;
#ifdef POSED
attribute vec4 bones;
attribute vec4 weights;
uniform vec4 Bones[96];
#endif
// at a sample inside the triangle: past its edge lies another part of the picture
centroid varying vec2 uv;
varying vec4 col;
varying vec3 n;
centroid varying vec3 at;
varying vec3 light;
uniform mat4 Model;
uniform mat4 Projection;
uniform vec3 along_u;
uniform vec3 along_v;
uniform float plain;
uniform vec3 glow;
uniform vec3 own;
uniform vec3 sunlit;
uniform vec3 sun;
uniform vec3 burns;
varying float burn;
void main() {
    vec4 p = vec4(place.xyz, 1.0);
    vec3 d = facing(place.w);
#ifdef POSED
    vec4 r0 = vec4(0.0), r1 = vec4(0.0), r2 = vec4(0.0);
    for (int i = 0; i < 4; i++) {
        int b = int(bones[i] + 0.5) * 3;
        r0 += weights[i] * Bones[b];
        r1 += weights[i] * Bones[b + 1];
        r2 += weights[i] * Bones[b + 2];
    }
    p = vec4(dot(r0, p), dot(r1, p), dot(r2, p), 1.0);
    d = vec3(dot(r0.xyz, d), dot(r1.xyz, d), dot(r2.xyz, d));
#endif
    gl_Position = Projection * Model * p;
    uv = vec2(dot(along_u, vec3(look.xy, 1.0)), dot(along_v, vec3(look.xy, 1.0)));
    col = vec4(colour(look.z), look.w);
    vec3 w = (Model * vec4(d, 0.0)).xyz;
    n = normalize(w);
    at = (Model * p).xyz;
    // RRT_SimpleShader takes the normal with the model's scale in it
    light = own + sunlit * max(dot(plain > 1.5 ? n : w, sun), 0.0);
    // the card's own light has the colour of the vertex in it, but for what glows
    if (plain > 1.5) light = glow + col.rgb * light;
    light = min(light, 1.0);
    // each lamp is a little brighter or darker than the next (the same as `burn` below)
    float k = place.y * 0.37 + burns.z * 0.011;
    burn = 1.0 + burns.x * sin(k * 5.3 + 1.7) * sin(k * 2.1)
        + burns.y * (0.6 * sin(burns.z * 7.1 + k * 3.0) * sin(burns.z * 2.3 + k) + 0.4 * sin(burns.z * 12.7 + k * 5.0));
}
"#;

const FS: &str = r#"
centroid varying vec2 uv;
varying vec4 col;
varying vec3 n;
centroid varying vec3 at;
varying vec3 light;
uniform sampler2D Texture;
// alpha up to which nothing is drawn; -1: solid all over
uniform float cut;
uniform float plain;
// what lights it, see `Light`
uniform float lamp;
uniform float shadowed;
uniform sampler2D Shadow;
// added to the light before it goes to the screen
uniform vec3 hilight;
// the colour of its train
uniform vec3 paint;
// how see-through it is
uniform float clear;
varying float burn;
// train_view_lights_direct.nif (three directional lights, one point light) over the 0.45
// ambient the Customize Train view sets
vec3 studio_light(vec3 n) {
    return vec3(0.45)
        + vec3(1.0, 0.980, 0.914) * max(dot(n, normalize(vec3(298.08, -341.09, 235.31))), 0.0)
        + 0.7 * vec3(1.0, 0.957, 0.804) * max(dot(n, normalize(vec3(-340.17, -265.78, 136.33))), 0.0)
        + 0.6 * vec3(0.710, 0.851, 0.898) * max(dot(n, normalize(vec3(26.73, 398.07, 86.12))), 0.0)
        + max(dot(n, normalize(vec3(0.25, -2.02, 99.76) - at)), 0.0);
}
// what is left of the lamp's light, see `HallShadows` (read as sRGB)
float hall_shadow(vec3 p) {
    vec4 q = shadow_matrix * vec4(p, 1.0);
    return texture2D(Shadow, q.xy / q.w * 0.5 + 0.5).r;
}
void main() {
    vec4 s = texture2D(Texture, uv);
    vec4 t = s * col;
    if (t.a <= cut) discard;
    if (lamp < -0.5) {
        // it is there to throw a shadow
        frag = vec4(vec3(0.0), (1.0 - clear) * (cut < 0.0 ? 1.0 : t.a));
        return;
    }
    if (lamp > 2.5) {
        // half as bright as its texture: so measured on two of the original's pictures
        frag = vec4(t.rgb * (lamp > 3.5 ? 1.0 : 0.5), t.a);
        return;
    }
    vec3 c;
    if (lamp > 1.5) {
        // the paint goes on the light, not on the number for it
        vec3 l = mix(t.rgb / 12.92, pow((t.rgb + 0.055) / 1.055, vec3(2.4)), step(0.04045, t.rgb)) * mix(paint, vec3(1.0), texture2D(NormalMap, uv).a);
        c = mix(l * 12.92, 1.055 * pow(l, vec3(1.0 / 2.4)) - 0.055, step(0.0031308, l)) * studio_light(normalize(n));
    } else if (plain > 0.5) {
        c = ((plain > 1.5 ? s.rgb : t.rgb) * light + hilight) * burn;
    } else {
        // rails take half of a shadow
        vec3 lit = shadowed > 0.5 && shadowed < 1.5 ? min(texture2D(Shadow, shadow_uv(at)).rgb + 0.5, 1.0) : vec3(1.0);
        c = shade(t.rgb, paint, normalize(n), at, uv, lamp > 0.5 ? vec3(1.0, 3.0, 32.0) : vec3(1.2, 5.0, 10.0), lit);
        c = sqrt(max(c + hilight, 0.0));
    }
    if (shadowed > 1.5) c *= sqrt(lin(vec3(hall_shadow(at))));
    frag = vec4(c, (1.0 - clear) * (cut < 0.0 ? 1.0 : t.a));
}
"#;

/// Shader maps of a model part: normals, shine mask, reflection mask, what it reflects.
pub type Maps = std::rc::Rc<[Texture2D; 4]>;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Vtx {
    pub pos: [f32; 3],
    pub uv: [f32; 2],
    pub normal: [f32; 3],
    pub color: [u8; 4],
}

/// A vertex as the card gets it: fetching one takes it the longer the more inputs it has, so all is
/// in two.
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct Packed {
    /// Its place and its normal: how far along the unfolded octahedron, 12 bits each way.
    place: [f32; 4],
    /// Where on the picture, its colour in 24 bits and its alpha.
    look: [f32; 4],
}

impl Packed {
    /// What it is to a shader.
    pub const INPUTS: [mq::VertexAttribute; 2] = [
        mq::VertexAttribute::with_buffer("place", mq::VertexFormat::Float4, 0),
        mq::VertexAttribute::with_buffer("look", mq::VertexFormat::Float4, 0),
    ];

    /// Something else in place of how solid it is.
    pub fn number(&mut self, n: u8) {
        self.look[3] = n.into();
    }

    pub fn new([x, y, z]: [f32; 3], uv: [f32; 2], normal: [f32; 3], color: [f32; 4]) -> Self {
        Self { place: [x, y, z, facing(normal)], look: [uv[0], uv[1], colour([color[0], color[1], color[2]]), color[3]] }
    }
}

/// A direction in one number, as `facing` of the shaders reads it.
fn facing(n: [f32; 3]) -> f32 {
    let n = Vec3::from(n).try_normalize().unwrap_or(Vec3::Z);
    let n = n / n.abs().element_sum();
    let sign = |v: f32| if v >= 0.0 { 1.0 } else { -1.0 };
    let [x, y] = if n.z < 0.0 { [(1.0 - n.y.abs()) * sign(n.x), (1.0 - n.x.abs()) * sign(n.y)] } else { [n.x, n.y] };
    pair([x, y])
}

/// Two numbers from -1 to 1 in one.
pub(crate) fn pair(two: [f32; 2]) -> f32 {
    let [a, b] = two.map(|v| ((v + 1.0) * 2047.0).round());
    a * 4096.0 + b
}

/// Red, green and blue in one number, as `colour` of the shaders reads it.
pub(crate) fn colour(c: [f32; 3]) -> f32 {
    c.iter().fold(0.0, |all, v| all * 256.0 + (v.clamp(0.0, 1.0) * 255.0).round())
}

/// The bones of its part that move a vertex, and how much each.
#[repr(C)]
#[derive(Clone, Copy)]
struct Grip {
    bones: [u8; 4],
    weights: [f32; 4],
}

struct Part {
    /// Its vertices, and what holds them if they follow several bones.
    mesh: Mesh,
    /// They do: a part that moves with one node is as good as a still one that stands elsewhere.
    held: bool,
    surface: Surface,
    /// Which part of the model it is.
    of: usize,
    /// Its texture and its maps, as the card knows them and to keep them.
    pictures: [u32; 5],
    _texture: Texture2D,
    _maps: Maps,
    /// How its picture lies, if not as it was drawn.
    slides: Option<Slides>,
}

/// A window in the side of a car, as the model stands: its middle, half of how long it is, and the way out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pane {
    pub at: Vec3,
    pub half: f32,
    pub out: Vec3,
}

/// How bright the lamp behind a window `along` the car is now, about 1. The shader has the same.
pub fn burn(along: f32, [uneven, flicker]: [f32; 2], time: f32) -> f32 {
    let k = along * 0.37 + time * 0.011;
    1.0 + uneven * (k * 5.3 + 1.7).sin() * (k * 2.1).sin()
        + flicker * (0.6 * (time * 7.1 + k * 3.0).sin() * (time * 2.3 + k).sin() + 0.4 * (time * 12.7 + k * 5.0).sin())
}

/// The windows in the sides of a car, from the faces of its glass. The car stands along `along`.
fn panes(positions: &[[f32; 3]], normals: &[[f32; 3]], triangles: &[[u32; 3]], along: Vec3) -> Vec<Pane> {
    let across = Vec3::Z.cross(along);
    // of each side: from where to where along the car, and the middle of that
    let mut all: Vec<(f32, [f32; 2], Vec3)> = Vec::new();
    for t in triangles {
        let [a, b, c] = t.map(|k| Vec3::from(positions[k as usize]));
        let out = (b - a).cross(c - a).normalize_or_zero().dot(across);
        if out.abs() < 0.7 {
            continue;
        }
        let side = normals.get(t[0] as usize).map_or(out, |n| Vec3::from(*n).dot(across)).signum();
        let xs = [a, b, c].map(|v| v.dot(along));
        let (low, high) = (xs[0].min(xs[1]).min(xs[2]), xs[0].max(xs[1]).max(xs[2]));
        all.push((side, [low, high], (a + b + c) / 3.0));
    }
    all.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1[0].total_cmp(&b.1[0])));
    let mut panes: Vec<(f32, [f32; 2], Vec3, f32)> = Vec::new();
    for (side, [low, high], middle) in all {
        match panes.last_mut() {
            // (the two halves of one, or one above the other)
            Some(l) if l.0 == side && low < l.1[1] - 0.05 => (l.1[1], l.2, l.3) = (l.1[1].max(high), l.2 + middle, l.3 + 1.0),
            _ => panes.push((side, [low, high], middle, 1.0)),
        }
    }
    panes
        .into_iter()
        .map(|(side, [low, high], sum, count)| {
            let middle = sum / count;
            Pane { at: middle + along * ((low + high) / 2.0 - middle.dot(along)), half: (high - low) / 2.0, out: across * side }
        })
        .collect()
}

impl Part {
    fn shines(&self) -> bool {
        self.surface.plain.is_some_and(shines)
    }
}

/// Glass that is bright of itself, day and night: the windows of a car with people in it, the lens of a signal.
fn shines(l: crate::model::Plain) -> bool {
    const NONE: [f32; 3] = [0.0; 3];
    l.sun == NONE && (l.own != NONE || l.glow != NONE) || l.fixed && l.glow != NONE
}

/// A model in the card's memory.
pub struct GpuModel {
    parts: Vec<Part>,
    /// The template's box; for a model bent along a path, the box in the world.
    pub min: Vec3,
    pub max: Vec3,
    /// Its parts move, out of the box too.
    posed: bool,
    /// The windows it has light in, if it is a car.
    pub panes: Vec<Pane>,
}

fn bytes(c: [f32; 4]) -> [u8; 4] {
    c.map(|v| (v * 255.0) as u8)
}

/// What a texture and its maps are to the card.
fn pictures_of(texture: &Texture2D, maps: &Maps) -> [u32; 5] {
    [texture, &maps[0], &maps[1], &maps[2], &maps[3]].map(picture)
}

/// A model laid in the world piece by piece. What looks the same becomes one mesh, as all the
/// bridges of a piece of track are in the original.
#[derive(Default)]
pub struct Laid(Vec<LaidPart>);

struct LaidPart {
    vertices: Vec<Vtx>,
    triangles: Vec<u32>,
    pictures: [u32; 5],
    texture: Texture2D,
    maps: Maps,
    surface: Surface,
}

impl Laid {
    /// `triangles` index `vertices`, which are in the world.
    pub fn add(&mut self, vertices: Vec<Vtx>, triangles: Vec<u32>, texture: Texture2D, maps: Maps, surface: Surface) {
        let pictures = pictures_of(&texture, &maps);
        match self.0.iter_mut().find(|p| p.pictures == pictures && p.surface == surface) {
            Some(p) => {
                let first = p.vertices.len() as u32;
                p.vertices.extend(vertices);
                p.triangles.extend(triangles.into_iter().map(|i| first + i));
            }
            None => self.0.push(LaidPart { vertices, triangles, pictures, texture, maps, surface }),
        }
    }

    /// The model, if there is any of it, in the box it fills.
    pub fn model(self) -> Option<GpuModel> {
        let mut m = GpuModel::new(Vec3::INFINITY, Vec3::NEG_INFINITY);
        for p in self.0 {
            for v in &p.vertices {
                m.min = m.min.min(Vec3::from(v.pos));
                m.max = m.max.max(Vec3::from(v.pos));
            }
            m.push(&p.vertices, None, &p.triangles, p.texture, p.maps, p.surface, 0);
        }
        (!m.parts.is_empty()).then_some(m)
    }
}

impl GpuModel {
    pub fn new(min: Vec3, max: Vec3) -> Self {
        Self { parts: Vec::new(), min, max, posed: false, panes: Vec::new() }
    }

    fn push(
        &mut self,
        vertices: &[Vtx],
        held: Option<&[Grip]>,
        indices: &[u32],
        texture: Texture2D,
        maps: Maps,
        surface: Surface,
        of: usize,
    ) {
        if vertices.is_empty() || indices.is_empty() {
            return;
        }
        let packed: Vec<Packed> =
            vertices.iter().map(|v| Packed::new(v.pos, v.uv, v.normal, v.color.map(|c| f32::from(c) / 255.0))).collect();
        let mut all = vec![Buffer::new(&packed, false).into()];
        all.extend(held.map(|h| Buffer::new(h, false).into()));
        let pictures = pictures_of(&texture, &maps);
        self.parts.push(Part {
            mesh: Mesh::new(all, indices),
            held: held.is_some(),
            surface,
            of,
            pictures,
            _texture: texture,
            _maps: maps,
            slides: None,
        });
    }

    /// Add part `of` of a model as it stands.
    pub fn add_part(&mut self, p: &SubMesh, of: usize, texture: Texture2D, maps: Maps) {
        let vertices: Vec<Vtx> = (0..p.positions.len())
            .map(|i| Vtx { pos: p.positions[i], uv: p.uvs[i], normal: p.normals[i], color: bytes(p.colors[i]) })
            .collect();
        let indices: Vec<u32> = p.triangles.iter().flatten().copied().collect();
        self.push(&vertices, None, &indices, texture, maps, p.surface, of);
        self.lay(p, of);
    }

    /// The picture of the part just added lies as that of `p` does.
    fn lay(&mut self, p: &SubMesh, of: usize) {
        if let Some(last) = self.parts.last_mut().filter(|l| l.of == of && !p.slides.still()) {
            last.slides = Some(p.slides.clone());
        }
    }

    /// Add part `of` of a model that will be posed.
    pub fn add_posed(&mut self, m: &Model, of: usize, texture: Texture2D, maps: Maps) {
        let p = &m.parts[of];
        let up = m.up_of(of);
        let vertices: Vec<Vtx> = (0..p.rest.len())
            .map(|i| Vtx { pos: p.rest[i], uv: p.uvs[i], normal: p.rest_normals.get(i).copied().unwrap_or(up), color: bytes(p.colors[i]) })
            .collect();
        let held: Option<Vec<Grip>> = match &p.binding {
            Binding::Rigid(_) => None,
            Binding::Skin(_, weights, _) => Some(weights.iter().map(|w| held(w)).collect()),
        };
        let indices: Vec<u32> = p.triangles.iter().flatten().copied().collect();
        if p.surface.plain.is_some_and(shines) {
            let size = self.max - self.min;
            let along = if size.y > size.x { Vec3::Y } else { Vec3::X };
            for pane in panes(&p.positions, &p.normals, &p.triangles, along) {
                // (a window may have several panes one behind the other)
                let same = |q: &Pane| q.out.dot(pane.out) > 0.5 && (q.at - pane.at).dot(along).abs() < q.half + pane.half;
                if !self.panes.iter().any(same) {
                    self.panes.push(pane);
                }
            }
        }
        self.posed = true;
        self.push(&vertices, held.as_deref(), &indices, texture, maps, p.surface, of);
        self.lay(p, of);
    }

    /// Whether a bent model can be on screen.
    pub fn seen(&self, f: &crate::frustum::Frustum) -> bool {
        f.sees_box([self.min, self.max], Mat4::IDENTITY)
    }

    /// The same of a model standing at `at`.
    pub fn seen_at(&self, f: &crate::frustum::Frustum, at: Mat4) -> bool {
        if !self.posed {
            return f.sees_box([self.min, self.max], at);
        }
        let scale = at.x_axis.length().max(at.y_axis.length()).max(at.z_axis.length());
        f.sees_sphere(at.transform_point3((self.min + self.max) * 0.5), (self.max - self.min).length() * 0.5 * scale)
    }
}

/// The four strongest of a vertex's bones, as strong together as all of them.
fn held(all: &[(u16, f32)]) -> Grip {
    let mut w = all.to_vec();
    w.sort_by(|a, b| b.1.total_cmp(&a.1));
    let sum = |w: &[(u16, f32)]| w.iter().map(|x| x.1).sum::<f32>();
    let k = if w.len() > 4 { sum(&w) / sum(&w[..4]) } else { 1.0 };
    Grip {
        bones: std::array::from_fn(|i| w.get(i).map_or(0, |x| x.0 as u8)),
        weights: std::array::from_fn(|i| w.get(i).map_or(0.0, |x| x.1 * k)),
    }
}

/// How a part of a posed model stands: the rows of its bones' matrices, how solid it is and how its
/// picture lies.
#[derive(Clone)]
pub(crate) struct Held {
    pub bones: Vec<[f32; 4]>,
    pub solid: f32,
    pub slide: Rows,
    /// What its material gives off now, if that changes.
    pub glow: Option<[f32; 3]>,
}

impl Held {
    /// The matrix of its first bone.
    fn first(&self) -> Mat4 {
        let row = |k: usize| self.bones.get(k).map_or(Mat4::IDENTITY.row(k), |r| Vec4::from(*r));
        Mat4::from_cols(row(0), row(1), row(2), Vec4::W).transpose()
    }
}

/// How a posed model stands, part by part.
#[derive(Clone, Default)]
pub struct Pose(pub(crate) Vec<Held>);

/// A model to draw: in its pose if it has one, where, with so much light added, in the colour of its
/// train (white: as its pictures are), and how solid.
#[derive(Clone, Copy)]
pub struct Drawn<'a> {
    pub model: &'a GpuModel,
    pub pose: Option<&'a Pose>,
    pub at: Mat4,
    pub hilight: Vec3,
    pub paint: Vec3,
    pub solid: f32,
    /// Its place in a train, for the parts that take turns.
    pub turn: u8,
    /// How far the lamps behind its windows are turned up, 0 to 1.
    pub lamp: f32,
}

/// How much light burns in a car with nobody in it: none.
const EMPTY: f32 = 0.0;

impl Drawn<'_> {
    /// How solid a part is, 0 to 1.
    fn solid(&self, p: &Part) -> f32 {
        if !self.takes(p) {
            return 0.0;
        }
        self.solid * self.pose.and_then(|q| q.0.get(p.of)).map_or(1.0, |q| q.solid)
    }

    /// Whether it is this one's turn to show a part.
    fn takes(&self, p: &Part) -> bool {
        p.surface.turn.is_none_or(|[one, of]| self.turn % of == one)
    }

    /// How far its lamps should be turned up: 1 with people in it, 0 for an empty car or one without windows.
    pub fn lit(&self) -> f32 {
        let of = |p: &Part| if self.solid(p) > 0.01 { 1.0 } else { EMPTY };
        self.model.parts.iter().filter(|p| p.shines() && self.takes(p)).map(of).fold(0.0, f32::max)
    }

    /// Is any of it seen through?
    pub fn faint(&self) -> bool {
        self.model.parts.iter().any(|p| (0.01..0.99).contains(&self.solid(p)))
    }
}

impl<'a> From<&'a GpuModel> for Drawn<'a> {
    fn from(model: &'a GpuModel) -> Self {
        Self { model, pose: None, at: Mat4::IDENTITY, hilight: Vec3::ZERO, paint: Vec3::ONE, solid: 1.0, turn: 0, lamp: 1.0 }
    }
}

/// The numbers of the shader, as it takes them.
#[repr(C)]
#[derive(Clone, Copy)]
struct Numbers {
    model: [f32; 16],
    projection: [f32; 16],
    slide: Rows,
    cam: [f32; 3],
    cut: f32,
    plain: f32,
    glow: [f32; 3],
    own: [f32; 3],
    sunlit: [f32; 3],
    sun: [f32; 3],
    lamp: f32,
    shadowed: f32,
    shadow_matrix: [f32; 16],
    hilight: [f32; 3],
    paint: [f32; 3],
    clear: f32,
    /// Lamps behind glass: how uneven they burn, how much they flicker, and the time with a start of its own.
    burns: [f32; 3],
}

#[repr(C)]
#[derive(Clone, Copy)]
struct PosedNumbers {
    all: Numbers,
    bones: [[f32; 4]; BONES * 3],
}

/// The shader for still models and the one for posed ones.
#[derive(Clone)]
pub struct Program {
    lines: [Line; 2],
    adds: bool,
}

impl Program {
    /// `adds`: the colours are added to what is there, and hide nothing.
    pub fn new(adds: bool) -> Result<Self> {
        let fs = [
            crate::light::FS_HEAD,
            crate::light::GLSL_LINEAR,
            crate::light::GLSL_OCTA,
            crate::light::GLSL_SHADE,
            crate::passes::GLSL_SHADOW,
            FS,
        ]
        .concat();
        let over = if adds { mq::BlendFactor::One } else { mq::BlendFactor::OneMinusValue(mq::BlendValue::SourceAlpha) };
        let one = |posed: bool| -> Result<Line> {
            let vs = [crate::light::VS_HEAD, if posed { "#define POSED\n" } else { "" }, GLSL_PACKED, VS].concat();
            let mut uniforms = vec![
                mq::UniformDesc::new("Model", mq::UniformType::Mat4),
                mq::UniformDesc::new("Projection", mq::UniformType::Mat4),
                mq::UniformDesc::new("along_u", mq::UniformType::Float3),
                mq::UniformDesc::new("along_v", mq::UniformType::Float3),
                mq::UniformDesc::new("cam", mq::UniformType::Float3),
                mq::UniformDesc::new("cut", mq::UniformType::Float1),
                mq::UniformDesc::new("plain", mq::UniformType::Float1),
                mq::UniformDesc::new("glow", mq::UniformType::Float3),
                mq::UniformDesc::new("own", mq::UniformType::Float3),
                mq::UniformDesc::new("sunlit", mq::UniformType::Float3),
                mq::UniformDesc::new("sun", mq::UniformType::Float3),
                mq::UniformDesc::new("lamp", mq::UniformType::Float1),
                mq::UniformDesc::new("shadowed", mq::UniformType::Float1),
                mq::UniformDesc::new("shadow_matrix", mq::UniformType::Mat4),
                mq::UniformDesc::new("hilight", mq::UniformType::Float3),
                mq::UniformDesc::new("paint", mq::UniformType::Float3),
                mq::UniformDesc::new("clear", mq::UniformType::Float1),
                mq::UniformDesc::new("burns", mq::UniformType::Float3),
            ];
            let mut attributes = Packed::INPUTS.to_vec();
            if posed {
                uniforms.push(mq::UniformDesc::new("Bones", mq::UniformType::Float4).array(BONES * 3));
                attributes.push(mq::VertexAttribute::with_buffer("bones", mq::VertexFormat::Byte4, 1));
                attributes.push(mq::VertexAttribute::with_buffer("weights", mq::VertexFormat::Float4, 1));
            }
            Line::new(
                &vs,
                &fs,
                &Takes {
                    pictures: &["Texture", "Shadow", "Cube", "NormalMap", "SpecMask", "EnvMask", "EnvMap"],
                    numbers: &uniforms,
                    vertex: &attributes,
                    copies: &[],
                },
                mq::PipelineParams {
                    depth_test: mq::Comparison::LessOrEqual,
                    depth_write: !adds,
                    cull_face: mq::CullFace::Back,
                    color_blend: Some(mq::BlendState::new(mq::Equation::Add, mq::BlendFactor::Value(mq::BlendValue::SourceAlpha), over)),
                    alpha_blend: Some(mq::BlendState::new(mq::Equation::Add, mq::BlendFactor::One, over)),
                    ..Default::default()
                },
            )
        };
        Ok(Self { lines: [one(false)?, one(true)?], adds })
    }
}

/// How the colours of a part mix with what is there: miniquad sets that with a pipeline alone, and
/// would not know of the change.
fn mix(adds: Option<Adds>) {
    use mq::gl::*;
    let (from, to, alpha) = match adds {
        None => (GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA, (GL_ONE, GL_ONE_MINUS_SRC_ALPHA)),
        Some(Adds::ByAlpha) => (GL_SRC_ALPHA, GL_ONE, (GL_ZERO, GL_ONE)),
        Some(Adds::Whole) => (GL_ONE, GL_ONE, (GL_ZERO, GL_ONE)),
    };
    unsafe { glBlendFuncSeparate(from, to, alpha.0, alpha.1) };
}

/// What lights the models drawn with a [`Shade`].
#[derive(Clone, Copy, PartialEq)]
pub enum Light {
    /// The scenario's cube map, the way `NormalMap.fx` has it.
    Scene,
    /// The same the way `ftrack.fx` has it.
    Track,
    /// The lamps of the Customize Train view.
    Studio,
    /// None: half as bright as the textures, or as bright.
    Dim,
    Bare,
}

/// The shader in one light: what all the models drawn in it share.
pub struct Shade {
    program: Program,
    light: Light,
    numbers: Cell<Numbers>,
    eye: Cell<Vec3>,
    cube: Texture2D,
    shadow: RefCell<Texture2D>,
    /// What everything reflects in place of what its NIF names.
    env: Option<Texture2D>,
}

impl Shade {
    /// `shadowed`: 0 not, 1 by the sun, 2 by the roundhouse's lamp.
    pub fn new(program: Program, light: Light, shadowed: f32, cube: Texture2D, shadow: Texture2D, env: Option<Texture2D>) -> Self {
        let unit = Mat4::IDENTITY.to_cols_array();
        let numbers = Numbers {
            model: unit,
            projection: unit,
            slide: STILL,
            cam: [0.0; 3],
            cut: -1.0,
            plain: 0.0,
            glow: [0.0; 3],
            own: [0.0; 3],
            sunlit: [0.0; 3],
            sun: crate::light::SUN,
            lamp: light as u8 as f32,
            shadowed,
            shadow_matrix: crate::passes::NOWHERE.to_cols_array(),
            hilight: [0.0; 3],
            paint: [1.0; 3],
            clear: 0.0,
            burns: [0.0; 3],
        };
        Self { program, light, numbers: Cell::new(numbers), eye: Cell::default(), cube, shadow: RefCell::new(shadow), env }
    }

    fn set(&self, f: impl FnOnce(&mut Numbers)) {
        let mut n = self.numbers.get();
        f(&mut n);
        self.numbers.set(n);
    }

    /// Where the camera is, for shine and reflections. None: what is drawn is to throw a shadow
    /// alone, so no light falls on it.
    pub fn eye(&self, eye: Option<Vec3>) {
        self.set(|n| n.lamp = if eye.is_some() { self.light as u8 as f32 } else { -1.0 });
        let Some(eye) = eye else { return };
        self.eye.set(eye);
        // the shader of track is told minus its place
        let cam = if self.light == Light::Track { -eye } else { eye };
        self.set(|n| n.cam = cam.to_array());
    }

    pub fn shadows(&self, matrix: Mat4, picture: Option<Texture2D>) {
        self.set(|n| n.shadow_matrix = matrix.to_cols_array());
        if let Some(p) = picture {
            *self.shadow.borrow_mut() = p;
        }
    }

    /// Draw the solid parts of all of these into what is being drawn, as the camera set there
    /// sees them, or if `faint` the parts coming or going: they go over what is solid behind them.
    pub fn draw<'a>(&self, all: impl IntoIterator<Item = Drawn<'a>>, faint: bool) {
        self.draw_parts(all.into_iter().collect(), |solid| (solid < 0.99) == faint, |s| !s.sheer, None);
    }

    /// Draw all of these over what is there; they hide nothing that comes after them.
    pub fn draw_over<'a>(&self, all: impl IntoIterator<Item = Drawn<'a>>) {
        self.draw_parts(all.into_iter().collect(), |_| true, |_| false, None);
    }

    /// Add the light of the windows of cars with people in them, or of the lenses of signals, to the picture: only the glass that
    /// shines of itself, in this colour.
    /// `burns`: how uneven they are from window to window, and how much they flicker.
    pub fn draw_windows<'a>(&self, all: impl IntoIterator<Item = Drawn<'a>>, light: [f32; 3], burns: [f32; 2]) {
        self.set(|n| n.burns = [burns[0], burns[1], get_time() as f32]);
        self.draw_parts(all.into_iter().collect(), |_| true, |_| false, Some(light));
        self.set(|n| n.burns = [0.0; 3]);
    }

    fn draw_parts(&self, all: Vec<Drawn>, which: impl Fn(f32) -> bool, hides: impl Fn(&Surface) -> bool, windows: Option<[f32; 3]>) {
        if all.is_empty() {
            return;
        }
        let eye = self.eye.get();
        let (mut order, mut late) = (Vec::new(), Vec::new());
        for d in &all {
            let far = d.at.transform_point3((d.model.min + d.model.max) * 0.5).distance_squared(eye);
            // (the bright glass of an empty car is hidden, but a lamp may burn in it)
            let shown = |p: &&Part| match windows {
                Some(_) => p.shines() && d.takes(p),
                None => d.solid(p) > 0.01 && which(d.solid(p)),
            };
            for p in d.model.parts.iter().filter(shown) {
                if p.surface.late { late.push((far, d, p)) } else { order.push((d, p)) }
            }
        }
        late.sort_by(|a, b| b.0.total_cmp(&a.0));
        order.extend(late.into_iter().map(|(_, d, p)| (d, p)));
        let mut n = self.numbers.get();
        n.sun = crate::light::direction();
        let lit = n.lamp >= 0.0;
        n.projection = unsafe { get_internal_gl() }.quad_gl.get_projection_matrix().to_cols_array();
        let (cube, shadow, env) = (picture(&self.cube), picture(&self.shadow.borrow()), self.env.as_ref().map(picture));
        direct::draw(|pen| {
            let (mut writes, mut adds) = (true, None);
            for (d, p) in order {
                let held = d.pose.and_then(|q| q.0.get(p.of));
                let bones = held.filter(|_| p.held);
                n.model = held.filter(|_| !p.held).map_or(d.at, |h| d.at * h.first()).to_cols_array();
                n.hilight = if lit { d.hilight.to_array() } else { [0.0; 3] };
                n.paint = d.paint.to_array();
                pen.line(&self.program.lines[usize::from(bones.is_some())]);
                if writes != hides(&p.surface) {
                    writes = !writes;
                    unsafe { mq::gl::glDepthMask(writes as u8) };
                }
                let how = if windows.is_some() { Some(Adds::ByAlpha) } else { p.surface.adds };
                if adds != how && !self.program.adds {
                    adds = how;
                    mix(adds);
                }
                // all of track has one shader and is drawn from an alpha of 10 up
                let track = self.light == Light::Track;
                n.cut = if track { 9.5 / 255.0 } else { p.surface.cut.unwrap_or(-1.0) };
                n.clear = 1.0 - d.solid(p);
                (n.plain, n.glow, n.own, n.sunlit) = match p.surface.plain {
                    Some(l) if !track && lit => {
                        (if l.fixed { 2.0 } else { 1.0 }, held.and_then(|h| h.glow).unwrap_or(l.glow), l.own, l.sun)
                    }
                    _ => (0.0, [0.0; 3], [0.0; 3], [0.0; 3]),
                };
                if let Some(light) = windows.map(|w| w.map(|c| c * d.lamp)) {
                    (n.plain, n.glow, n.own, n.sunlit, n.hilight) = (2.0, light, [0.0; 3], [0.0; 3], [0.0; 3]);
                    if d.solid(p) <= 0.01 {
                        // only the light, not the people
                        // (the lamps of a car are on their way down; what else has such glass keeps to a third)
                        let less = if d.lamp < 1.0 { 1.0 } else { 0.33 };
                        (n.glow, n.hilight, n.clear) = ([0.0; 3], light.map(|c| c * less), 0.0);
                    }
                }
                // its maps matter only where the scene lights it by them, or for where its paint goes
                let mapped = lit && (n.plain < 0.5 && matches!(self.light, Light::Scene | Light::Track) || self.light == Light::Studio);
                let [texture, normal, spec, mask, own_env] = p.pictures;
                pen.pictures(&[texture, shadow, cube, normal, spec, mask, env.unwrap_or(own_env)], if mapped { 7 } else { 2 });
                // (what stands still has its pictures move by the clock of the program)
                n.slide = held.map_or_else(|| p.slides.as_ref().map_or(STILL, |s| s.at(get_time() as f32).rows()), |h| h.slide);
                match bones {
                    Some(h) => {
                        let mut u = PosedNumbers { all: n, bones: [[0.0; 4]; BONES * 3] };
                        u.bones.iter_mut().zip(&h.bones).for_each(|(to, r)| *to = *r);
                        pen.numbers(&u);
                    }
                    None => pen.numbers(&n),
                }
                pen.draw(&p.mesh, 1);
            }
            // (light alone is drawn among other light that writes no depth either)
            if !writes && windows.is_none() {
                unsafe { mq::gl::glDepthMask(1) };
            }
            if adds.is_some() {
                mix(None);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_window_of_a_car_is_found_once() {
        // two windows on the right side of a car along Y, one on the left, and one in its end
        let (mut positions, mut normals, mut triangles) = (Vec::new(), Vec::new(), Vec::new());
        let mut quad = |corners: [[f32; 3]; 4], normal: [f32; 3]| {
            let k = positions.len() as u32;
            positions.extend(corners);
            normals.extend([normal; 4]);
            triangles.extend([[k, k + 1, k + 2], [k, k + 2, k + 3]]);
        };
        for y in [-20.0, 10.0] {
            quad([[5.0, y, 20.0], [5.0, y + 8.0, 20.0], [5.0, y + 8.0, 30.0], [5.0, y, 30.0]], [1.0, 0.0, 0.0]);
        }
        quad([[-5.0, 0.0, 20.0], [-5.0, 6.0, 20.0], [-5.0, 6.0, 30.0], [-5.0, 0.0, 30.0]], [-1.0, 0.0, 0.0]);
        quad([[-2.0, 40.0, 20.0], [2.0, 40.0, 20.0], [2.0, 40.0, 30.0], [-2.0, 40.0, 30.0]], [0.0, 1.0, 0.0]);
        let mut all: Vec<_> = panes(&positions, &normals, &triangles, Vec3::Y).iter().map(|q| (q.at.y, q.half, q.out.x)).collect();
        all.sort_by(|a, b| a.0.total_cmp(&b.0));
        assert_eq!(all, [(-16.0, 4.0, 1.0), (3.0, 3.0, -1.0), (14.0, 4.0, 1.0)]);
    }

    #[test]
    fn a_vertex_keeps_its_four_strongest_bones() {
        let h = held(&[(3, 0.1), (7, 0.4), (1, 0.3), (0, 0.15), (9, 0.05)]);
        assert_eq!(h.bones, [7, 1, 0, 3]);
        assert!((h.weights.iter().sum::<f32>() - 1.0).abs() < 1e-6);
        let h = held(&[(5, 1.0)]);
        assert_eq!((h.bones, h.weights), ([5, 0, 0, 0], [1.0, 0.0, 0.0, 0.0]));
    }
}
