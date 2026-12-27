//! Bounded TGA32 inputs used by installed industry assets.
use anyhow::{Result, ensure};

pub struct RgbaImage {
    pub width: u16,
    pub height: u16,
    pub pixels: Vec<u8>,
}

pub fn decode_tga32(raw: &[u8]) -> Result<RgbaImage> {
    ensure!(raw.len() >= 44, "Truncated TGA");
    ensure!(raw[..3] == [0, 0, 2] && raw[3..12] == [0; 9], "Unsupported TGA header");
    ensure!(raw[16] == 32 && matches!(raw[17], 8 | 40), "Unsupported TGA pixel format");
    let width = u16::from_le_bytes([raw[12], raw[13]]);
    let height = u16::from_le_bytes([raw[14], raw[15]]);
    ensure!((1..=4096).contains(&width) && (1..=4096).contains(&height), "TGA dimensions outside budget");
    let row_bytes = usize::from(width) * 4;
    let pixel_end = 18 + row_bytes * usize::from(height);
    ensure!(raw.len() == pixel_end + 26 && raw[pixel_end..] == *b"\0\0\0\0\0\0\0\0TRUEVISION-XFILE.\0", "Invalid TGA payload or footer");
    let mut pixels = Vec::with_capacity(row_bytes * usize::from(height));
    for y in 0..usize::from(height) {
        let source_y = if raw[17] & 32 == 0 { usize::from(height) - 1 - y } else { y };
        let start = 18 + source_y * row_bytes;
        for pixel in raw[start..start + row_bytes].chunks_exact(4) {
            pixels.extend_from_slice(&[pixel[2], pixel[1], pixel[0], pixel[3]]);
        }
    }
    Ok(RgbaImage { width, height, pixels })
}

#[cfg(test)]
mod tests {
    use super::decode_tga32;
    use sha2::{Digest, Sha256};

    fn sample(descriptor: u8) -> Vec<u8> {
        let mut raw = vec![0; 18];
        raw[2] = 2;
        raw[12..16].copy_from_slice(&[1, 0, 2, 0]);
        raw[16..18].copy_from_slice(&[32, descriptor]);
        raw.extend_from_slice(&[1, 2, 3, 4, 5, 6, 7, 8]);
        raw.extend_from_slice(b"\0\0\0\0\0\0\0\0TRUEVISION-XFILE.\0");
        raw
    }

    #[test]
    fn rows_channels_and_alpha_are_preserved() {
        assert_eq!(decode_tga32(&sample(8)).unwrap().pixels, [7, 6, 5, 8, 3, 2, 1, 4]);
        assert_eq!(decode_tga32(&sample(40)).unwrap().pixels, [3, 2, 1, 4, 7, 6, 5, 8]);
    }

    #[test]
    fn rejects_invalid_inputs() {
        for raw in [vec![], sample(0), sample(8)[..20].to_vec()] {
            assert!(decode_tga32(&raw).is_err());
        }
        let mut large = sample(8);
        large[12..14].copy_from_slice(&4097_u16.to_le_bytes());
        assert!(decode_tga32(&large).is_err());
    }

    #[test]
    #[ignore = "requires the installed game asset supplied via RAILROADS_TGA"]
    fn installed_depot_radius_matches_independent_reader() {
        let Some(path) = std::env::var_os("RAILROADS_TGA") else { return };
        let raw = std::fs::read(path).unwrap();
        assert_eq!(format!("{:x}", Sha256::digest(&raw)), "eafad376d77616fac8777db820379f1a49060033f00d00abf4baefe800e8387a");
        let image = decode_tga32(&raw).unwrap();
        assert_eq!((image.width, image.height), (256, 256));
        assert_eq!(format!("{:x}", Sha256::digest(&image.pixels)), "6666680a0e71a2ce265686e7bc9f7f91f655b203d98a120c6d34da90c42042c3");
    }
}
