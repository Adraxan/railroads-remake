//! TGA pictures as the game's files and players' maps have them: with a palette, in colour or in
//! grey, packed or not, from any corner.

use crate::dds::Rgba;

pub fn decode(raw: &[u8]) -> Option<Rgba> {
    let at = |k: usize| raw.get(k).copied().map(usize::from);
    let word = |k: usize| Some(at(k)? | at(k + 1)? << 8);
    let (kind, w, h, bits, corner) = (at(2)?, word(12)?, word(14)?, at(16)?, at(17)?);
    let map_end = 18 + at(0)? + if at(1)? == 1 { word(5)? * at(7)?.div_ceil(8) } else { 0 };
    if w == 0 || h == 0 || !matches!(kind, 1..=3 | 9..=11) {
        return None;
    }
    let colour = |b: &[u8]| -> Option<[u8; 4]> {
        Some(match *b {
            [v] => [v, v, v, 255],
            [lo, hi] => {
                let v = u16::from_le_bytes([lo, hi]);
                let five = |k: u16| ((v >> k & 31) * 255 / 31) as u8;
                [five(10), five(5), five(0), 255]
            }
            [b, g, r] => [r, g, b, 255],
            [b, g, r, a] => [r, g, b, a],
            _ => return None,
        })
    };
    let one = bits.div_ceil(8);
    let palette = raw.get(18 + at(0)?..map_end)?;
    let (entry, first) = (at(7)?.div_ceil(8).max(1), word(3)?);
    let pixel = |b: &[u8]| -> Option<[u8; 4]> {
        if kind & 7 != 1 {
            return colour(b);
        }
        let k = b.iter().rev().fold(0, |n, &v| n << 8 | usize::from(v)).checked_sub(first)?;
        colour(palette.get(k * entry..(k + 1) * entry)?)
    };
    let mut src = raw.get(map_end..)?;
    let mut take = |n: usize| {
        let (now, rest) = src.split_at_checked(n)?;
        src = rest;
        Some(now)
    };
    let all = w * h * 4;
    let mut pixels = Vec::with_capacity(all);
    while pixels.len() < all {
        // a packet of the same colour, or of as many different ones
        let (count, same) = if kind < 8 { (w * h, false) } else { take(1).map(|b| (usize::from(b[0] & 127) + 1, b[0] & 128 != 0))? };
        if same {
            let p = pixel(take(one)?)?;
            (0..count).for_each(|_| pixels.extend_from_slice(&p));
        } else {
            for b in take(count * one)?.chunks_exact(one) {
                pixels.extend_from_slice(&pixel(b)?);
            }
        }
    }
    pixels.truncate(all);
    if corner & 0x10 != 0 {
        pixels.chunks_exact_mut(w * 4).for_each(|row| row.as_chunks_mut::<4>().0.reverse());
    }
    if corner & 0x20 == 0 {
        pixels = pixels.chunks_exact(w * 4).rev().flatten().copied().collect();
    }
    Some(Rgba { width: w, height: h, pixels })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(kind: u8, bits: u8, corner: u8, data: &[u8]) -> Vec<u8> {
        let mut f = vec![0; 18];
        (f[2], f[12], f[14], f[16], f[17]) = (kind, 2, 2, bits, corner);
        f.extend_from_slice(data);
        f
    }

    #[test]
    fn every_kind_gives_the_same_picture() {
        // red, green / blue, blue
        let want = [[255, 0, 0, 255], [0, 255, 0, 255], [0, 0, 255, 255], [0, 0, 255, 255]].concat();
        let (r, g, b) = ([0, 0, 255], [0, 255, 0], [255, 0, 0]);
        let plain = |rows: [[u8; 3]; 4]| rows.concat();
        assert_eq!(decode(&file(2, 24, 0x20, &plain([r, g, b, b]))).unwrap().pixels, want);
        let mut footer = file(2, 24, 0, &plain([b, b, r, g]));
        footer.extend_from_slice(b"what an editor leaves behind");
        assert_eq!(decode(&footer).unwrap().pixels, want);
        assert_eq!(decode(&file(2, 24, 0x30, &plain([g, r, b, b]))).unwrap().pixels, want);
        let packed = [&[1][..], &r, &g, &[0x81], &b].concat();
        assert_eq!(decode(&file(10, 24, 0x20, &packed)).unwrap().pixels, want);
        let mut palette = file(1, 8, 0x20, &[]);
        (palette[1], palette[5], palette[7]) = (1, 3, 24);
        palette.extend([r, g, b].concat());
        palette.extend([0, 1, 2, 2]);
        assert_eq!(decode(&palette).unwrap().pixels, want);
        assert!(decode(&file(2, 24, 0x20, &[1, 2, 3])).is_none(), "cut short");
    }
}
