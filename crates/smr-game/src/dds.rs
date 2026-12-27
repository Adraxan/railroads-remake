//! Minimal DDS reader for the game's textures: DXT1/DXT3/DXT5 and 32-bit RGBA,
//! decoded to RGBA8.

use anyhow::{Result, bail, ensure};

pub struct Rgba {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<u8>,
}

fn u32le(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

fn rgb565(c: u16) -> [u8; 3] {
    let r = (c >> 11) & 31;
    let g = (c >> 5) & 63;
    let b = c & 31;
    [((r << 3) | (r >> 2)) as u8, ((g << 2) | (g >> 4)) as u8, ((b << 3) | (b >> 2)) as u8]
}

/// Colour block of DXT1/3/5; `dxt1` enables the 3-colour + transparent mode.
fn color_block(b: &[u8], dxt1: bool) -> [[u8; 4]; 16] {
    let c0 = u16::from_le_bytes([b[0], b[1]]);
    let c1 = u16::from_le_bytes([b[2], b[3]]);
    let (p0, p1) = (rgb565(c0), rgb565(c1));
    let mix = |a: u8, b: u8, wa: u32, wb: u32| ((a as u32 * wa + b as u32 * wb) / (wa + wb)) as u8;
    let mut pal = [[0u8; 4]; 4];
    pal[0] = [p0[0], p0[1], p0[2], 255];
    pal[1] = [p1[0], p1[1], p1[2], 255];
    if c0 > c1 || !dxt1 {
        for k in 0..3 {
            pal[2][k] = mix(p0[k], p1[k], 2, 1);
            pal[3][k] = mix(p0[k], p1[k], 1, 2);
        }
        pal[2][3] = 255;
        pal[3][3] = 255;
    } else {
        for k in 0..3 {
            pal[2][k] = mix(p0[k], p1[k], 1, 1);
        }
        pal[2][3] = 255;
        pal[3] = [0, 0, 0, 0];
    }
    let bits = u32le(b, 4);
    std::array::from_fn(|i| pal[((bits >> (2 * i)) & 3) as usize])
}

fn alpha_dxt3(b: &[u8]) -> [u8; 16] {
    std::array::from_fn(|i| {
        let nib = (b[i / 2] >> ((i % 2) * 4)) & 15;
        nib * 17
    })
}

fn alpha_dxt5(b: &[u8]) -> [u8; 16] {
    let (a0, a1) = (b[0] as u32, b[1] as u32);
    let mut pal = [0u32; 8];
    pal[0] = a0;
    pal[1] = a1;
    if a0 > a1 {
        for k in 1..7 {
            pal[k + 1] = ((7 - k as u32) * a0 + k as u32 * a1) / 7;
        }
    } else {
        for k in 1..5 {
            pal[k + 1] = ((5 - k as u32) * a0 + k as u32 * a1) / 5;
        }
        pal[6] = 0;
        pal[7] = 255;
    }
    let mut bits = 0u64;
    for (k, byte) in b[2..8].iter().enumerate() {
        bits |= (*byte as u64) << (8 * k);
    }
    std::array::from_fn(|i| pal[((bits >> (3 * i)) & 7) as usize] as u8)
}

/// The six faces (+X, -X, +Y, -Y, +Z, -Z) of a cube map without mip levels.
pub fn decode_faces(bytes: &[u8]) -> Result<Vec<Rgba>> {
    ensure!(bytes.len() >= 128 && u32le(bytes, 112) & 0xFC00 == 0xFC00, "not a full cube map");
    let size = (bytes.len() - 128) / 6;
    bytes[128..].chunks_exact(size).take(6).map(|face| decode(&[&bytes[..128], face].concat())).collect()
}

fn size(bytes: &[u8]) -> Result<(usize, usize)> {
    ensure!(bytes.len() >= 128 && &bytes[0..4] == b"DDS ", "not a DDS file");
    let (width, height) = (u32le(bytes, 16) as usize, u32le(bytes, 12) as usize);
    ensure!(width > 0 && height > 0 && width <= 8192 && height <= 8192, "bad DDS size");
    Ok((width, height))
}

/// The picture in its full size.
pub fn decode(bytes: &[u8]) -> Result<Rgba> {
    let (width, height) = size(bytes)?;
    Ok(level(bytes, &bytes[128..], width, height)?.0)
}

/// The picture and its smaller versions (mip levels), as many as the file has.
pub fn levels(bytes: &[u8]) -> Result<Vec<Rgba>> {
    let (width, height) = size(bytes)?;
    let mut data = &bytes[128..];
    let mut all = Vec::new();
    for k in 0..u32le(bytes, 28).max(1) {
        let Ok((picture, long)) = level(bytes, data, (width >> k).max(1), (height >> k).max(1)) else { break };
        data = &data[long..];
        all.push(picture);
    }
    ensure!(!all.is_empty(), "no picture in it");
    Ok(all)
}

/// The picture and its smaller versions as they lie in the file, packed: the kind, and the size and
/// bytes of each. None if it is not packed.
pub fn packed(bytes: &[u8]) -> Option<([u8; 4], Vec<(usize, usize, &[u8])>)> {
    let (width, height) = size(bytes).ok()?;
    if u32le(bytes, 80) & 4 == 0 {
        return None;
    }
    let kind = [bytes[84], bytes[85], bytes[86], bytes[87]];
    let block = match &kind {
        b"DXT1" => 8,
        b"DXT3" | b"DXT5" => 16,
        _ => return None,
    };
    let mut data = &bytes[128..];
    let mut all = Vec::new();
    for k in 0..u32le(bytes, 28).max(1) {
        let (w, h) = ((width >> k).max(1), (height >> k).max(1));
        let Some((own, rest)) = data.split_at_checked(w.div_ceil(4) * h.div_ceil(4) * block) else { break };
        data = rest;
        all.push((w, h, own));
    }
    (!all.is_empty()).then_some((kind, all))
}

/// Can the picture be read in its full size?
pub fn readable(bytes: &[u8]) -> bool {
    size(bytes).and_then(|(width, height)| Ok(takes(bytes, width, height)?.0)).is_ok_and(|long| bytes.len() >= 128 + long)
}

/// How many bytes a picture takes, of the kind the file's `header` tells, and a DXT one's kind and block.
fn takes(header: &[u8], width: usize, height: usize) -> Result<(usize, u8, usize)> {
    let (flags, fourcc) = (u32le(header, 80), &header[84..88]);
    if flags & 4 != 0 {
        let (block, kind) = match fourcc {
            b"DXT1" => (8, 1),
            b"DXT3" => (16, 3),
            b"DXT5" => (16, 5),
            _ => bail!("unsupported DDS fourcc {:?}", String::from_utf8_lossy(fourcc)),
        };
        return Ok((width.div_ceil(4) * height.div_ceil(4) * block, kind, block));
    }
    match u32le(header, 88) {
        bits @ (24 | 32) if flags & 0x40 != 0 => Ok((width * height * bits as usize / 8, 0, 0)),
        _ => bail!("unsupported DDS pixel format"),
    }
}

/// One picture at the start of `data`, of the kind the file's `header` tells, and how many bytes
/// it takes.
fn level(header: &[u8], data: &[u8], width: usize, height: usize) -> Result<(Rgba, usize)> {
    let bytes = header;
    let (long, kind, block) = takes(bytes, width, height)?;
    ensure!(data.len() >= long, "DDS data truncated");
    let mut pixels = vec![0u8; width * height * 4];
    if kind != 0 {
        let (bw, bh) = (width.div_ceil(4), height.div_ceil(4));
        for by in 0..bh {
            for bx in 0..bw {
                let b = &data[(by * bw + bx) * block..][..block];
                let (alpha, colors) = match kind {
                    1 => (None, color_block(b, true)),
                    3 => (Some(alpha_dxt3(&b[0..8])), color_block(&b[8..], false)),
                    _ => (Some(alpha_dxt5(&b[0..8])), color_block(&b[8..], false)),
                };
                for i in 0..16 {
                    let (x, y) = (bx * 4 + i % 4, by * 4 + i / 4);
                    if x >= width || y >= height {
                        continue;
                    }
                    let mut c = colors[i];
                    if let Some(a) = alpha {
                        c[3] = a[i];
                    }
                    pixels[(y * width + x) * 4..][..4].copy_from_slice(&c);
                }
            }
        }
    } else if u32le(bytes, 88) == 24 {
        // BGR
        for (o, i) in pixels.chunks_exact_mut(4).zip(data.chunks_exact(3)) {
            o.copy_from_slice(&[i[2], i[1], i[0], 255]);
        }
    } else {
        let masks = [u32le(bytes, 92), u32le(bytes, 96), u32le(bytes, 100), u32le(bytes, 104)];
        let has_alpha = u32le(bytes, 80) & 1 != 0;
        for i in 0..width * height {
            let v = u32le(data, i * 4);
            for (k, m) in masks.iter().enumerate() {
                pixels[i * 4 + k] =
                    if *m == 0 { if k == 3 && !has_alpha { 255 } else { 0 } } else { ((v & m) >> m.trailing_zeros()) as u8 };
            }
            if !has_alpha {
                pixels[i * 4 + 3] = 255;
            }
        }
    }
    Ok((Rgba { width, height, pixels }, long))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::install_dir;

    #[test]
    #[ignore = "needs the original game"]
    fn decodes_game_terrain_textures() {
        let dir = install_dir().join("Assets/Terrain/Textures");
        if !dir.exists() {
            return;
        }
        for name in ["Grass_patch01.dds", "Beach_rocky01.dds", "cobblestone.dds"] {
            let img = decode(&std::fs::read(dir.join(name)).unwrap()).unwrap();
            assert!(img.width >= 256 && img.pixels.len() == img.width * img.height * 4);
            let avg: u32 = img.pixels.chunks(4).map(|p| p[1] as u32).sum::<u32>() / (img.width * img.height) as u32;
            assert!(avg > 20, "{name} decoded nearly black");
        }
    }

    /// Leaves are cut out as sharply in the small versions of the file as in the big one; made
    /// by averaging they would fade away with distance.
    #[test]
    #[ignore = "needs the original game"]
    fn small_versions_keep_the_leaves() {
        let install = install_dir();
        if !install.exists() {
            return;
        }
        let leaves = crate::assets::Assets::open(&install).unwrap().read("Trees_Pine_diff.dds").unwrap();
        let all = levels(&leaves).unwrap();
        assert_eq!(all.len(), 10);
        for (k, l) in all.iter().enumerate().take(6) {
            assert_eq!((l.width, l.height), (512 >> k, 512 >> k));
            let solid = l.pixels.chunks(4).filter(|p| p[3] >= 250).count() as f32 / (l.width * l.height) as f32;
            assert!((0.6..0.7).contains(&solid), "version {k}: {solid}");
        }
    }
}
