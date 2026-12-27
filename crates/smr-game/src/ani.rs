//! Moving mouse pointers (`.ani`, a RIFF file with a whole cursor file for every picture). Windows
//! reads them by itself; a Mac does not.

pub struct Pointer {
    pub wide: usize,
    pub high: usize,
    /// The dot it points with.
    pub hot: (u16, u16),
    /// Four bytes a dot, from the top; all of them zero where it is not.
    pub pictures: Vec<Vec<u8>>,
    /// Which picture is shown and for how many seconds, in turn, then again.
    steps: Vec<(usize, f64)>,
}

fn word(b: &[u8], at: usize) -> Option<usize> {
    Some(u16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?).into())
}

fn long(b: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?) as usize)
}

/// The pieces of a RIFF file: name and content.
fn pieces(mut b: &[u8]) -> Vec<(&[u8], &[u8])> {
    let mut all = Vec::new();
    while let Some(length) = long(b, 4)
        && let Some(content) = b.get(8..8 + length)
    {
        all.push((&b[..4], content));
        b = b.get(8 + length.next_multiple_of(2)..).unwrap_or_default();
    }
    all
}

impl Pointer {
    pub fn read(file: &[u8]) -> Option<Self> {
        if file.get(..4)? != b"RIFF" || file.get(8..12)? != b"ACON" {
            return None;
        }
        let (mut order, mut times, mut every) = (None, None, 0);
        let mut pointer = Self { wide: 0, high: 0, hot: (0, 0), pictures: Vec::new(), steps: Vec::new() };
        let list = |b: &[u8]| (0..b.len() / 4).map(|i| long(b, 4 * i)).collect::<Option<Vec<_>>>();
        for (name, content) in pieces(&file[12..]) {
            match name {
                b"anih" => every = long(content, 28)?,
                b"seq " => order = list(content),
                b"rate" => times = list(content),
                b"LIST" if content.starts_with(b"fram") => {
                    for (_, cursor) in pieces(&content[4..]) {
                        pointer.add(cursor)?;
                    }
                }
                _ => {}
            }
        }
        let order = order.unwrap_or_else(|| (0..pointer.pictures.len()).collect());
        let times = times.unwrap_or_else(|| vec![every; order.len()]);
        pointer.steps = order.into_iter().zip(times.into_iter().map(|t| t as f64 / 60.0)).collect();
        let good = pointer.steps.iter().all(|s| s.0 < pointer.pictures.len()) && pointer.steps.iter().map(|s| s.1).sum::<f64>() > 0.0;
        good.then_some(pointer)
    }

    /// One picture: a cursor file with a single size in it, 24 bits a dot and a mask.
    fn add(&mut self, file: &[u8]) -> Option<()> {
        self.hot = (word(file, 10)? as u16, word(file, 12)? as u16);
        let b = file.get(long(file, 18)?..)?;
        let (wide, high) = (long(b, 4)?, long(b, 8)? / 2);
        if word(b, 14)? != 24 || !(1..=256).contains(&wide) || !(1..=256).contains(&high) {
            return None;
        }
        let dots = b.get(long(b, 0)?..)?;
        let (row, mask_row) = ((wide * 3).next_multiple_of(4), wide.div_ceil(32) * 4);
        let mask = dots.get(row * high..row * high + mask_row * high)?;
        let mut picture = vec![0; wide * high * 4];
        for (i, to) in picture.chunks_exact_mut(4).enumerate() {
            // the last row first
            let (x, y) = (i % wide, high - 1 - i / wide);
            if mask[y * mask_row + x / 8] >> (7 - x % 8) & 1 == 0 {
                let from = &dots[y * row + x * 3..];
                to.copy_from_slice(&[from[2], from[1], from[0], 255]);
            }
        }
        (self.wide, self.high) = (wide, high);
        self.pictures.push(picture);
        Some(())
    }

    /// Which picture it is that long after the beginning.
    pub fn at(&self, seconds: f64) -> usize {
        let mut left = seconds.max(0.0) % self.steps.iter().map(|s| s.1).sum::<f64>();
        for &(picture, time) in &self.steps {
            if left < time {
                return picture;
            }
            left -= time;
        }
        self.steps[0].0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "needs the original game"]
    fn the_games_pointers_are_read() {
        let folder = crate::world::install_dir().join("Assets/Cursors");
        let Ok(arrow) = std::fs::read(folder.join("Pointer.ani")) else { return };
        let arrow = Pointer::read(&arrow).unwrap();
        assert_eq!((arrow.wide, arrow.high, arrow.hot, arrow.pictures.len()), (32, 32, (6, 3), 7));
        // the shine goes over it, then it rests
        assert_eq!([0.0, 0.2, 0.9, 1.5, 2.8, 2.9].map(|t| arrow.at(t)), [0, 1, 5, 6, 6, 0]);
        let dot = |x: usize, y: usize| &arrow.pictures[0][(y * 32 + x) * 4..][..4];
        assert!(dot(0, 0) == [0; 4] && dot(31, 31) == [0; 4], "clear in the corners");
        assert!((6..9).any(|x| (3..6).any(|y| dot(x, y)[3] == 255)), "its tip points");
        for name in ["Edit.ani", "Waiting.ani"] {
            let p = Pointer::read(&std::fs::read(folder.join(name)).unwrap()).unwrap();
            assert_eq!((p.hot, p.pictures.len(), p.at(1.1)), ((16, 16), 7, 6));
        }
        assert!(Pointer::read(b"RIFF\0\0\0\0ACON").is_none() && Pointer::read(b"").is_none());
    }
}
