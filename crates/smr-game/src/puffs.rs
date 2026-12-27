//! Draws the particles of `fx`: pictures turned to the camera, over everything solid.

use crate::assets::Assets;
use crate::direct::Paint;
use crate::fx::{Effects, Puff};
use crate::sliding::Rows;
use macroquad::miniquad::{BlendFactor, BlendState, BlendValue, Equation};
use macroquad::models::{Mesh, Vertex, draw_mesh};
use macroquad::prelude::*;
use std::collections::HashMap;

const VS: &str = r#"#version 150
#define attribute in
#define varying out
precision highp float;
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
attribute vec4 normal;
varying vec2 uv;
varying vec2 still;
varying vec4 col;
uniform mat4 Model;
uniform mat4 Projection;
void main() {
    gl_Position = Projection * Model * vec4(position, 1.0);
    uv = texcoord;
    still = normal.xy;
    col = color0 / 255.0;
}
"#;

/// The picture in the particle's colour, and what glows added to it.
const FS: &str = r#"#version 150
#define varying in
#define texture2D texture
#define gl_FragColor fragColor
precision highp float;
out vec4 fragColor;
varying vec2 uv;
varying vec2 still;
varying vec4 col;
uniform sampler2D Texture;
uniform sampler2D Glow;
uniform float glows;
void main() {
    vec4 c = texture2D(Texture, uv) * col;
    gl_FragColor = vec4(c.rgb + texture2D(Glow, still).rgb * glows, c.a);
}
"#;

/// How many are drawn with one call: the buffers hold no more than 8000 corners (`conf`).
const AT_ONCE: usize = 1000;

pub struct Painter {
    /// Covering what is behind, and added to it.
    materials: [Paint; 2],
    textures: HashMap<String, Texture2D>,
}

impl Painter {
    pub fn new(assets: &Assets, effects: &Effects) -> anyhow::Result<Self> {
        let shader = |adds: bool| {
            let over = if adds { BlendFactor::One } else { BlendFactor::OneMinusValue(BlendValue::SourceAlpha) };
            Paint::new(
                VS,
                FS,
                MaterialParams {
                    pipeline_params: PipelineParams {
                        depth_test: Comparison::LessOrEqual,
                        depth_write: false,
                        color_blend: Some(BlendState::new(Equation::Add, BlendFactor::Value(BlendValue::SourceAlpha), over)),
                        ..Default::default()
                    },
                    uniforms: vec![UniformDesc::new("glows", UniformType::Float1)],
                    textures: vec!["Glow".into()],
                },
            )
        };
        let mut textures = HashMap::new();
        for name in effects.textures() {
            match crate::render_model::decode_texture(assets, &name) {
                // (NiTexturingProperty clamps them all)
                Some(all) => drop(textures.insert(name, crate::scene3d::upload_levels(&all, false))),
                None => eprintln!("effect texture {name}: not there"),
            }
        }
        Ok(Self { materials: [shader(false)?, shader(true)?], textures })
    }

    /// Draw all of `effects` seen by `camera`, the far ones first.
    pub fn draw(&self, effects: &Effects, camera: &Camera3D) {
        let ahead = (camera.target - camera.position).normalize_or_zero();
        let right = ahead.cross(camera.up).normalize_or_zero();
        let up = right.cross(ahead);
        let mut all: Vec<_> = effects.puffs().collect();
        let far = |at: Vec3| (at - camera.position).dot(ahead);
        all.sort_by(|a, b| far(b.2).total_cmp(&far(a.2)));
        for (system, slide, _, puffs) in all {
            let Some(texture) = self.textures.get(&system.texture) else { continue };
            let glow = system.glow.as_ref().and_then(|g| self.textures.get(g));
            let m = &self.materials[usize::from(system.adds)];
            // samplers and uniforms are read when the batch is flushed
            unsafe { get_internal_gl() }.flush();
            m.set_texture("Glow", glow.unwrap_or(texture).clone());
            m.set_uniform("glows", if glow.is_some() { 1.0f32 } else { 0.0 });
            gl_use_material(m);
            for puffs in puffs.chunks(AT_ONCE) {
                draw_mesh(&cloud(puffs, slide, right, up, texture));
            }
            unsafe { get_internal_gl() }.flush();
            gl_use_default_material();
        }
    }
}

/// Their pictures, turned to a camera with that right and up.
fn cloud(puffs: &[Puff], slide: Rows, right: Vec3, up: Vec3, texture: &Texture2D) -> Mesh {
    let mut mesh = Mesh {
        vertices: Vec::with_capacity(puffs.len() * 4),
        indices: Vec::with_capacity(puffs.len() * 6),
        texture: Some(texture.clone()),
    };
    for p in puffs {
        let (s, c) = p.angle.sin_cos();
        let (r, u) = ((right * c + up * s) * p.radius, (up * c - right * s) * p.radius);
        let n = mesh.vertices.len() as u16;
        let color = p.color.map(|c| (c.clamp(0.0, 1.0) * 255.0) as u8);
        //
        for (at, uv) in [(-r - u, [0.0, 1.0f32]), (r - u, [1.0, 1.0]), (r + u, [1.0, 0.0]), (u - r, [0.0, 0.0])] {
            mesh.vertices.push(Vertex {
                position: p.at + at,
                uv: slide.map(|r| r[0] * uv[0] + r[1] * uv[1] + r[2]).into(),
                color,
                normal: vec4(uv[0], uv[1], 0.0, 0.0),
            });
        }
        mesh.indices.extend([0, 1, 2, 0, 2, 3].map(|i| n + i));
    }
    mesh
}
