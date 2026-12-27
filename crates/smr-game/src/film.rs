//! The original's films (`Assets/Cinematics/*.bik`, Bink "BIKi"): a reader of our own, written from
//! how the game's film library takes them apart. It gives their pictures one after
//! another, and their sound; nothing here shows or plays them.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;
use std::sync::LazyLock;

/// Bits, the lowest of every byte first; zeros after the last.
struct Bits<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Bits<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, at: 0 }
    }

    /// The next `n` bits (25 at most) as a number, the first one lowest; they stay unread.
    fn peek(&self, n: u32) -> u32 {
        let from = self.at / 8;
        let word = match self.bytes.get(from..from + 4) {
            Some(b) => u32::from_le_bytes([b[0], b[1], b[2], b[3]]),
            None => (0..4).fold(0, |w, i| w | u32::from(self.bytes.get(from + i).copied().unwrap_or(0)) << (8 * i)),
        };
        (word >> (self.at % 8)) & ((1 << n) - 1)
    }

    fn take(&mut self, n: u32) -> i32 {
        let v = self.peek(n);
        self.at += n as usize;
        v as i32
    }

    fn flag(&mut self) -> bool {
        self.take(1) != 0
    }

    /// `v`, or `-v` when the next bit says so; a zero has no such bit.
    fn signed(&mut self, v: i32) -> i32 {
        if v != 0 && self.flag() { -v } else { v }
    }

    /// On to the next 32 bits.
    fn align(&mut self) {
        self.at = self.at.div_ceil(32) * 32;
    }

    fn ran_out(&self) -> bool {
        self.at > self.bytes.len() * 8
    }
}

/// The sixteen codes for sixteen things: how many bits each of the places takes.
const CODES: [&[u8; 16]; 16] = [
    b"4444444444444444",
    b"1455555555555555",
    b"2244555555555555",
    b"2334445555555555",
    b"3333444455555555",
    b"3344444444445555",
    b"2444444444555555",
    b"1335556666666666",
    b"1255666666666666",
    b"1344555566666666",
    b"2234455555666666",
    b"1444455555666666",
    b"2225556666666666",
    b"1333666677777777",
    b"1333567777777777",
    b"2233366666777777",
];

/// The sixteen ways through a block's 64 dots: each letter is the next dot, row by row 0–9, A–Z,
/// a–z, +, -.
const PATHS: [&[u8; 64]; 16] = [
    b"08GOWemuvnfXPH912AIQYgowxphZRJB34CKSaiqyzrjbTLD56EMUcks+-tldVNF7",
    b"xwvumnophgfeWXYZRQPOGHIJBA9801234567FEDCKLMNVUTSabcdlkjiqrst-+zy",
    b"PHIQRJB32A9108GOWemuvnfgowxphZYXTLMUVNF76ED54CKSaiqyzrjks+-tldcb",
    b"3B2A1908GOHPIQJRZhYgXfWemunvowpxyqzr+s-tldkcjbiaSKTLUMVNF7E6D5C4",
    b"OPGH890123ABIJQRSTKLCD4567EFMNUVdclkts-+zyrqjibaZYhgpoxwvunmfeXW",
    b"012389ABGHIJOPQRWXYZefghmnopuvwx4567CDEFKLMNSTUVabcdijklqrstyz+-",
    b"67FED5C43B2A9108GOHPIQJRKSLTMUNVdlckbjaiZhYgXfWenmuvwoxpyqzrst-+",
    b"01234567FEDCBA98GHIJKLMNVUTSRQPOWXYZabcdlkjihgfemnopqrst-+zyxwvu",
    b"089123BAIJRQPHGOWefXYZhgonmuvwxpqyz+-tsrjiabckldVNMUTSKLDC456EF7",
    b"OPGH890123ABIJQRSTKLCD4567EFMNUVcdklst+-yzqrijabYZghopwxuvmnefWX",
    b"08192A3BJRIQHPGOWeXfYgZhpxownvmuyqzr+s-tldkcjbiaVNUMTLSKC4D5E6F7",
    b"08GOPQRJB3219HIA4CKSTUVNF765DLMEaiqyz+-tldcbjrskWemuvwxphZYXfnog",
    b"089123BAJRQIHGOPXWefgYZhpxwonvumqyzrs+-tldckjiabTSKLMUVNEF765DC4",
    b"OG80123BJRQPHA9ISKC4567FNVUTLEDMyqiabcdlt-+zrkjsumeWXYZhpxwvngfo",
    b"08912AIHGOPQRJB376EFNMLD54CKSTUV-+stlkjrzyqiabcdumnvwogfeWXYZhpx",
    b"0189GHOPWXefmnuvwxopghYZQRIJAB2345CDKLSTabijqryz+-stklcdUVMNEF67",
];

/// How coarse the waves of a block are that stands by itself ...
#[rustfmt::skip]
const OWN: [u8; 64] = [
    16, 16, 16, 19, 16, 19, 22, 22,
    22, 22, 26, 24, 26, 22, 22, 27,
    27, 27, 26, 26, 26, 29, 29, 29,
    27, 27, 27, 26, 34, 34, 34, 29,
    29, 29, 27, 27, 37, 34, 34, 32,
    32, 29, 29, 38, 37, 35, 35, 34,
    35, 40, 40, 40, 38, 38, 48, 48,
    46, 46, 58, 56, 56, 69, 69, 83,
];

/// ... and of one added to a piece of the picture before.
#[rustfmt::skip]
const ADDED: [u8; 64] = [
    16, 17, 17, 18, 18, 18, 19, 19,
    19, 19, 20, 20, 20, 20, 20, 21,
    21, 21, 21, 21, 21, 22, 22, 22,
    22, 22, 22, 22, 23, 23, 23, 23,
    23, 23, 23, 23, 24, 24, 24, 25,
    24, 24, 24, 25, 26, 26, 26, 26,
    25, 27, 27, 27, 27, 27, 28, 28,
    28, 28, 30, 30, 30, 31, 31, 33,
];

/// The sixteen steps of coarseness, as fractions.
const STEPS: [(u8, u8); 16] =
    [(1, 1), (4, 3), (5, 3), (2, 1), (8, 3), (7, 2), (4, 1), (5, 1), (6, 1), (8, 1), (12, 1), (17, 1), (22, 1), (28, 1), (34, 1), (44, 1)];

struct Tables {
    /// By code (seven bits, the first read lowest): the place it stands for, and its length.
    codes: [[(u8, u8); 128]; 16],
    paths: [[u8; 64]; 16],
    own: [[i32; 64]; 16],
    added: [[i32; 64]; 16],
}

static TABLES: LazyLock<Tables> = LazyLock::new(|| Tables {
    codes: std::array::from_fn(codes),
    paths: std::array::from_fn(|i| {
        PATHS[i].map(|c| match c {
            b'0'..=b'9' => c - b'0',
            b'A'..=b'Z' => c - b'A' + 10,
            b'a'..=b'z' => c - b'a' + 36,
            b'+' => 62,
            _ => 63,
        })
    }),
    own: weights(&OWN),
    added: weights(&ADDED),
});

/// Every place takes the first code still free: counted with the first bit lowest in the first two
/// of the sixteen, with the first bit highest in the others.
fn codes(of: usize) -> [(u8, u8); 128] {
    let mut table = [(0, 0); 128];
    for (place, length) in CODES[of].iter().map(|c| c - b'0').enumerate() {
        let free = (0..128u8).map(|n| if of < 2 { n } else { n.reverse_bits() >> 1 }).find(|&n| table[usize::from(n)].1 == 0);
        let Some(first) = free else { break };
        for code in (usize::from(first) % (1 << length)..128).step_by(1 << length) {
            table[code] = (place as u8, length);
        }
    }
    table
}

/// The numbers a block's waves are multiplied by, with the inverse transform's own factors in them
/// (in 4096ths; rounded to single precision first, as the original's).
fn weights(coarse: &[u8; 64]) -> [[i32; 64]; 16] {
    let wave = |k: usize| if k == 0 { 1.0 } else { (k as f64 * std::f64::consts::PI / 16.0).cos() * std::f64::consts::SQRT_2 };
    STEPS.map(|(times, over)| {
        std::array::from_fn(|i| {
            let exact = f64::from(coarse[i]) * wave(i / 8) * wave(i % 8) * 4096.0 * f64::from(times) / f64::from(over);
            (f64::from(exact as f32) + 0.5).floor() as i32
        })
    })
}

/// A code with what its sixteen places mean this time.
struct Tree {
    code: usize,
    means: [u8; 16],
}

impl Tree {
    fn read(bits: &mut Bits) -> Self {
        let code = bits.take(4) as usize;
        let mut means: [u8; 16] = std::array::from_fn(|i| i as u8);
        if code == 0 {
        } else if bits.flag() {
            // the first few are given, the others follow in their order
            let given: Vec<u8> = (0..=bits.take(3)).map(|_| bits.take(4) as u8).collect();
            let others = (0..16).filter(|m| !given.contains(m));
            for (to, m) in means.iter_mut().zip(given.iter().copied().chain(others)) {
                *to = m;
            }
        } else {
            // shuffled together: halves of 1, 2, 4, then 8
            for half in [1, 2, 4, 8].into_iter().take(bits.take(2) as usize + 1) {
                for both in means.chunks_exact_mut(2 * half) {
                    let old = both.to_vec();
                    let (mut a, mut b) = (0, half);
                    for to in both {
                        let second = a == half || (b < 2 * half && bits.flag());
                        let from = if second { &mut b } else { &mut a };
                        *to = old[*from];
                        *from += 1;
                    }
                }
            }
        }
        Self { code, means }
    }

    fn next(&self, bits: &mut Bits) -> i32 {
        let (place, length) = TABLES.codes[self.code][bits.peek(7) as usize];
        bits.at += usize::from(length);
        i32::from(self.means[usize::from(place)])
    }
}

/// One of the lists the blocks of a plane are made from, filled for a while ahead at the
/// beginning of a row of blocks.
struct List {
    /// How many bits say how many come at once.
    count: u32,
    got: Vec<i32>,
    at: usize,
    ended: bool,
}

impl List {
    fn new(most: usize) -> Self {
        Self { count: (most + 511).ilog2() + 1, got: Vec::new(), at: 0, ended: false }
    }

    /// More of the list, when all of it is used up: `read` adds the given number to it.
    fn fill(&mut self, bits: &mut Bits, read: impl FnOnce(&mut Bits, usize, &mut Vec<i32>)) {
        if self.ended || self.at < self.got.len() {
            return;
        }
        (self.at, self.ended) = (0, true);
        self.got.clear();
        let n = bits.take(self.count) as usize;
        if n > 0 {
            self.ended = false;
            read(bits, n, &mut self.got);
            self.got.truncate(n);
        }
    }

    /// `None` in a broken file only.
    fn next(&mut self) -> Option<i32> {
        self.at += 1;
        self.got.get(self.at - 1).copied()
    }
}

/// One value for all of them, or each by itself.
fn alike(bits: &mut Bits, n: usize, to: &mut Vec<i32>, all: impl FnOnce(&mut Bits) -> i32, mut each: impl FnMut(&mut Bits) -> i32) {
    if bits.flag() {
        let v = all(bits);
        to.resize(n, v);
    } else {
        to.extend((0..n).map(|_| each(bits)));
    }
}

/// The kinds of blocks: numbers from 12 on say the last one 4, 8, 12 or 32 times again.
fn kinds(tree: &Tree, bits: &mut Bits, n: usize, to: &mut Vec<i32>) {
    if bits.flag() {
        let v = bits.take(4);
        to.resize(n, v);
        return;
    }
    while to.len() < n {
        match tree.next(bits) {
            v @ 0..12 => to.push(v),
            v => {
                let last = to.last().copied().unwrap_or(0);
                to.resize(to.len() + [4, 8, 12, 32][v as usize - 12], last);
            }
        }
    }
}

/// The average levels of blocks: the first one whole, then in eights what is added each time.
fn levels(first: i32, bits: &mut Bits, n: usize, to: &mut Vec<i32>) {
    let mut v = first;
    to.push(v);
    while to.len() < n {
        let wide = bits.take(4) as u32;
        for _ in 0..(n - to.len()).min(8) {
            if wide > 0 {
                let more = bits.take(wide);
                v += bits.signed(more);
            }
            to.push(v);
        }
    }
}

/// Where the numbers of a block lie: fours of neighbours, two by two.
const FOURS: [u8; 16] = [0, 2, 4, 6, 20, 22, 16, 32, 34, 48, 50, 18, 36, 38, 52, 54];

fn place(number: u8) -> usize {
    let within = [0, 1, 8, 9][usize::from(number % 4)];
    usize::from(FOURS[usize::from(number / 4)]) + within
}

/// What is asked about while a block's numbers come in, from the highest bit down: whether one of
/// that many of them begins here.
#[derive(Clone, Copy)]
enum Ask {
    /// Four, and the sixteen after them.
    Twenty(u8),
    Sixteen(u8),
    Four(u8),
    One(u8),
    Done,
}

/// The numbers of a block still to come.
struct Search {
    /// Those left over from fours, the last one added asked about first; `NONE` when it has come.
    ones: [u8; 64],
    alone: usize,
    /// The others, asked about after those.
    groups: [Ask; 16],
    together: usize,
}

const NONE: u8 = 255;

impl Search {
    fn new(first: &[Ask]) -> Self {
        let mut groups = [Ask::Done; 16];
        groups[..first.len()].copy_from_slice(first);
        Self { ones: [NONE; 64], alone: 0, groups, together: first.len() }
    }

    /// Asks about all of them once; `came` hears of those that begin now, and says whether to go on.
    fn round(&mut self, bits: &mut Bits, mut came: impl FnMut(&mut Bits, u8) -> bool) -> bool {
        for i in (0..self.alone).rev() {
            if self.ones[i] != NONE && bits.flag() && !came(bits, std::mem::replace(&mut self.ones[i], NONE)) {
                return false;
            }
        }
        let mut i = 0;
        while i < self.together {
            let ask = self.groups[i];
            if matches!(ask, Ask::Done) || !bits.flag() {
                i += 1;
                continue;
            }
            let four = match ask {
                Ask::Twenty(n) => {
                    self.groups[i] = Ask::Sixteen(n + 4);
                    n
                }
                Ask::Sixteen(n) => {
                    // still four fours: this one is asked about again, the others at the end
                    self.groups[i] = Ask::Four(n);
                    for more in [4, 8, 12] {
                        self.groups[self.together] = Ask::Four(n + more);
                        self.together += 1;
                    }
                    continue;
                }
                Ask::Four(n) => {
                    self.groups[i] = Ask::Done;
                    i += 1;
                    n
                }
                Ask::One(n) => {
                    self.groups[i] = Ask::Done;
                    i += 1;
                    if !came(bits, n) {
                        return false;
                    }
                    continue;
                }
                Ask::Done => continue,
            };
            for n in four..four + 4 {
                if bits.flag() {
                    // not yet: by itself from the next round on
                    self.ones[self.alone] = n;
                    self.alone += 1;
                } else if !came(bits, n) {
                    return false;
                }
            }
        }
        true
    }
}

/// The waves of a block, multiplied out.
fn waves(bits: &mut Bits, level: i32, weights: &[[i32; 64]; 16]) -> [i32; 64] {
    let mut block = [0; 64];
    block[0] = level;
    let mut search = Search::new(&[Ask::Twenty(4), Ask::Twenty(24), Ask::Twenty(44), Ask::One(1), Ask::One(2), Ask::One(3)]);
    for below in (0..bits.take(4) as u32).rev() {
        search.round(bits, |bits, n| {
            let v = 1 << below | bits.take(below);
            block[place(n)] = if bits.flag() { -v } else { v };
            true
        });
    }
    let weights = &weights[bits.take(4) as usize];
    std::array::from_fn(|i| block[i].wrapping_mul(weights[i]) >> 11)
}

/// Dots to be added to a block: `most` changes and one more.
fn corrections(bits: &mut Bits, most: i32) -> [u8; 64] {
    let mut block = [0i32; 64];
    let mut known: [u8; 64] = [0; 64];
    let mut n_known = 0;
    let mut left = most;
    let mut search = Search::new(&[Ask::Twenty(4), Ask::Twenty(24), Ask::Twenty(44), Ask::Four(0)]);
    for step in (0..=bits.take(3)).rev().map(|b| 1 << b) {
        for &n in &known[..n_known] {
            if bits.flag() {
                let v = &mut block[place(n)];
                *v += if *v < 0 { -step } else { step };
                left -= 1;
                if left < 0 {
                    return block.map(|v| v as u8);
                }
            }
        }
        let go_on = search.round(bits, |bits, n| {
            known[n_known] = n;
            n_known += 1;
            block[place(n)] = if bits.flag() { -step } else { step };
            left -= 1;
            left >= 0
        });
        if !go_on {
            break;
        }
    }
    block.map(|v| v as u8)
}

/// One line of eight of the inverse transform.
fn line(v: [i32; 8]) -> [i32; 8] {
    let times = |a: i32, by: i32| a.wrapping_mul(by) >> 11;
    let sum = v[2] + v[6];
    let turned = times(v[2] - v[6], 2896) - sum;
    let even = [v[0] + v[4] + sum, v[0] - v[4] + turned, v[0] - v[4] - turned, v[0] + v[4] - sum];
    let (inner, outer) = (v[5] + v[3], v[1] + v[7]);
    let (cross, across) = (v[5] - v[3], v[1] - v[7]);
    let both = times(cross + across, 3784);
    let a = outer + inner;
    let b = times(cross, -5352) - a + both;
    let c = times(outer - inner, 2896) - b;
    let d = times(across, 2217) - both + c;
    [even[0] + a, even[1] + b, even[2] + c, even[3] - d, even[3] + d, even[2] - c, even[1] - b, even[0] - a]
}

/// The dots a block's waves add up to (whole turns of 256 fall away, as in the original).
fn dots(waves: &[i32; 64]) -> [u8; 64] {
    let mut half = [0; 64];
    for x in 0..8 {
        let column = line(std::array::from_fn(|y| waves[y * 8 + x]));
        for (y, v) in column.into_iter().enumerate() {
            half[y * 8 + x] = v;
        }
    }
    let mut out = [0; 64];
    for (from, to) in half.chunks_exact(8).zip(out.chunks_exact_mut(8)) {
        let row = line(std::array::from_fn(|x| from[x]));
        for (to, v) in to.iter_mut().zip(row) {
            *to = ((v + 127) >> 8) as u8;
        }
    }
    out
}

/// One of the three planes of a picture, in whole blocks.
#[derive(Clone)]
struct Plane {
    wide: usize,
    high: usize,
    dots: Vec<u8>,
}

impl Plane {
    fn new(wide: usize, high: usize) -> Self {
        let (wide, high) = (wide.next_multiple_of(8), high.next_multiple_of(8));
        Self { wide, high, dots: vec![0; wide * high] }
    }

    fn put(&mut self, x: usize, y: usize, block: &[u8; 64]) {
        for (row, from) in block.chunks_exact(8).enumerate() {
            let to = (y + row) * self.wide + x;
            self.dots[to..to + 8].copy_from_slice(from);
        }
    }

    /// The same, every dot two by two.
    fn put_twice(&mut self, x: usize, y: usize, block: &[u8; 64]) {
        for row in 0..16 {
            let to = (y + row) * self.wide + x;
            for (i, dot) in self.dots[to..to + 16].iter_mut().enumerate() {
                *dot = block[row / 2 * 8 + i / 2];
            }
        }
    }

    /// The block that begins `(dx, dy)` from there; it may run past the end of a row, not of the picture.
    fn piece(&self, x: usize, y: usize, dx: i32, dy: i32) -> Option<[u8; 64]> {
        let from = (y * self.wide + x) as isize + dy as isize * self.wide as isize + dx as isize;
        let from = usize::try_from(from).ok()?;
        let mut block = [0; 64];
        for (row, to) in block.chunks_exact_mut(8).enumerate() {
            let at = from + row * self.wide;
            to.copy_from_slice(self.dots.get(at..at + 8)?);
        }
        Some(block)
    }

    /// The next picture of this plane, from the one before it; `None` when the file is broken.
    fn read(&mut self, bits: &mut Bits, before: &Self) -> Option<()> {
        let across = self.wide / 8;
        let [mut kind, mut inner, mut colour, mut mask, mut right, mut down, mut own, mut added, mut run] =
            [across, across / 2, across * 64, across * 8, across, across, across, across, across * 48].map(List::new);
        let kind_tree = Tree::read(bits);
        let inner_tree = Tree::read(bits);
        // the upper half of a colour is coded by the upper half of the one before it
        let upper: [Tree; 16] = std::array::from_fn(|_| Tree::read(bits));
        let lower = Tree::read(bits);
        let mut last = 0;
        let mask_tree = Tree::read(bits);
        let right_tree = Tree::read(bits);
        let down_tree = Tree::read(bits);
        let run_tree = Tree::read(bits);

        for y in (0..self.high).step_by(8) {
            kind.fill(bits, |bits, n, to| kinds(&kind_tree, bits, n, to));
            inner.fill(bits, |bits, n, to| kinds(&inner_tree, bits, n, to));
            colour.fill(bits, |bits, n, to| {
                let mut next = |bits: &mut Bits| {
                    last = upper[last as usize].next(bits);
                    last << 4 | lower.next(bits)
                };
                if bits.flag() {
                    let v = next(bits);
                    to.resize(n, v);
                } else {
                    to.extend((0..n).map(|_| next(bits)));
                }
            });
            mask.fill(bits, |bits, n, to| to.extend((0..n).map(|_| mask_tree.next(bits) | mask_tree.next(bits) << 4)));
            for (list, tree) in [(&mut right, &right_tree), (&mut down, &down_tree)] {
                let sign = |bits: &mut Bits, v| bits.signed(v);
                list.fill(bits, |bits, n, to| {
                    alike(
                        bits,
                        n,
                        to,
                        |b| {
                            let v = b.take(4);
                            sign(b, v)
                        },
                        |b| {
                            let v = tree.next(b);
                            sign(b, v)
                        },
                    );
                });
            }
            own.fill(bits, |bits, n, to| levels(bits.take(11), bits, n, to));
            added.fill(bits, |bits, n, to| {
                let first = bits.take(10);
                levels(bits.signed(first), bits, n, to);
            });
            run.fill(bits, |bits, n, to| alike(bits, n, to, |b| b.take(4), |b| run_tree.next(b)));

            let mut x = 0;
            while x < self.wide {
                let what = kind.next()?;
                // a kind that needs nothing of the picture before
                let mut alone = |what: i32, bits: &mut Bits| -> Option<[u8; 64]> {
                    let mut block = [0u8; 64];
                    match what {
                        // runs along a path, of one colour or of as many as there are dots
                        3 => {
                            let path = &TABLES.paths[bits.take(4) as usize];
                            let mut at = 0;
                            while at < 63 {
                                let one = bits.flag().then(|| colour.next());
                                for _ in 0..=run.next()? {
                                    let c = match one {
                                        Some(c) => c?,
                                        None => colour.next()?,
                                    };
                                    block[usize::from(*path.get(at)?)] = c as u8;
                                    at += 1;
                                }
                            }
                            if at == 63 {
                                block[usize::from(path[63])] = colour.next()? as u8;
                            }
                        }
                        5 => block = dots(&waves(bits, own.next()?, &TABLES.own)),
                        6 => block = [colour.next()? as u8; 64],
                        8 => {
                            let two = [colour.next()? as u8, colour.next()? as u8];
                            for row in block.chunks_exact_mut(8) {
                                let which = mask.next()?;
                                for (i, dot) in row.iter_mut().enumerate() {
                                    *dot = two[(which >> i & 1) as usize];
                                }
                            }
                        }
                        9 => {
                            for dot in &mut block {
                                *dot = colour.next()? as u8;
                            }
                        }
                        _ => return None,
                    }
                    Some(block)
                };
                match what {
                    0 => self.put(x, y, &before.piece(x, y, 0, 0)?),
                    // four blocks' room, seen to with the upper two
                    1 => {
                        if y % 16 == 0 {
                            if x + 16 > self.wide || y + 16 > self.high {
                                return None;
                            }
                            let block = alone(inner.next()?, bits)?;
                            self.put_twice(x, y, &block);
                        }
                        x += 8;
                    }
                    2 | 4 | 7 => {
                        let mut block = before.piece(x, y, right.next()?, down.next()?)?;
                        let more = match what {
                            4 => {
                                let most = bits.take(7);
                                corrections(bits, most)
                            }
                            7 => dots(&waves(bits, added.next()?, &TABLES.added)),
                            _ => [0; 64],
                        };
                        for (dot, more) in block.iter_mut().zip(more) {
                            *dot = dot.wrapping_add(more);
                        }
                        self.put(x, y, &block);
                    }
                    _ => {
                        let block = alone(what, bits)?;
                        self.put(x, y, &block);
                    }
                }
                x += 8;
            }
        }
        bits.align();
        (!bits.ran_out()).then_some(())
    }
}

/// A film, read picture by picture.
pub struct Film {
    file: File,
    pub wide: usize,
    pub high: usize,
    /// Seconds from one picture to the next.
    pub every: f64,
    /// Where the pictures begin in the file, and where the last one ends.
    places: Vec<u32>,
    /// The tracks of sound: rate, and what kind of sound in the upper half.
    tracks: Vec<u32>,
    /// Brightness, red and blue, the colours at half the size; and those of the picture before.
    planes: [Plane; 3],
    before: [Plane; 3],
    /// The picture to be read next.
    pub at: usize,
}

impl Film {
    pub fn open(path: &Path) -> Option<Self> {
        let mut file = File::open(path).ok()?;
        let mut word = || {
            let mut b = [0; 4];
            file.read_exact(&mut b).ok()?;
            Some(u32::from_le_bytes(b))
        };
        if word()? != u32::from_le_bytes(*b"BIKi") {
            return None;
        }
        let _size = word()?;
        let pictures = word()?;
        let (_largest, _again) = (word()?, word()?);
        let (wide, high) = (word()? as usize, word()? as usize);
        let (per, seconds) = (word()?, word()?);
        let flags = word()?;
        let tracks = word()?;
        // no film of the game's is see-through or grey
        if flags & 0x12_0000 != 0
            || per == 0
            || !(1..=1 << 20).contains(&pictures)
            || tracks > 16
            || !(1..=4096).contains(&wide)
            || !(1..=4096).contains(&high)
        {
            return None;
        }
        // of each track of sound: the most bytes at once, its rate and kind, its number
        let tracks: Vec<u32> = (0..tracks * 3)
            .map(|_| word())
            .collect::<Option<Vec<_>>>()?
            .chunks_exact(tracks.max(1) as usize)
            .nth(1)
            .unwrap_or_default()
            .to_vec();
        let places: Vec<u32> = (0..=pictures).map(|_| word().map(|w| w & !1)).collect::<Option<_>>()?;
        let planes = [Plane::new(wide, high), Plane::new(wide / 2, high / 2), Plane::new(wide / 2, high / 2)];
        Some(Self { file, wide, high, every: f64::from(seconds) / f64::from(per), places, tracks, before: planes.clone(), planes, at: 0 })
    }

    pub fn pictures(&self) -> usize {
        self.places.len() - 1
    }

    /// Back to the first picture, which needs none before it.
    pub fn rewind(&mut self) {
        self.at = 0;
    }

    /// The next picture; `None` after the last one, or when the file is broken.
    pub fn read(&mut self) -> Option<()> {
        let (&from, &to) = (self.places.get(self.at)?, self.places.get(self.at + 1)?);
        self.at += 1;
        let mut data = vec![0; to.checked_sub(from)? as usize];
        self.file.seek(SeekFrom::Start(u64::from(from))).ok()?;
        self.file.read_exact(&mut data).ok()?;
        let mut rest = data.as_slice();
        for _ in &self.tracks {
            let (length, more) = rest.split_first_chunk::<4>()?;
            rest = more.get(u32::from_le_bytes(*length) as usize..)?;
        }
        std::mem::swap(&mut self.planes, &mut self.before);
        let mut bits = Bits::new(rest);
        // how long the first plane is
        bits.at = 32;
        for (now, before) in self.planes.iter_mut().zip(&self.before) {
            now.read(&mut bits, before)?;
        }
        Some(())
    }

    /// All the sound of the film (its first track).
    pub fn sound(&mut self) -> Option<Sound> {
        let kind = *self.tracks.first()?;
        let mut sound = Sound::new(kind & 0xffff, kind >> 16)?;
        for &from in &self.places[..self.places.len() - 1] {
            self.file.seek(SeekFrom::Start(u64::from(from))).ok()?;
            let mut length = [0; 4];
            self.file.read_exact(&mut length).ok()?;
            let mut data = vec![0; u32::from_le_bytes(length) as usize];
            self.file.read_exact(&mut data).ok()?;
            sound.read(&data)?;
        }
        Some(sound)
    }

    /// The picture read last, four bytes a dot.
    pub fn picture(&self, rgba: &mut Vec<u8>) {
        rgba.resize(self.wide * self.high * 4, 255);
        let [bright, red, blue] = &self.planes;
        for (y, row) in rgba.chunks_exact_mut(self.wide * 4).enumerate() {
            let bright = &bright.dots[y * bright.wide..];
            let red = &red.dots[y / 2 * red.wide..];
            let blue = &blue.dots[y / 2 * blue.wide..];
            for (x, to) in row.chunks_exact_mut(4).enumerate() {
                let [r, g, b] = colour(bright[x], red[x / 2], blue[x / 2]);
                to.copy_from_slice(&[r, g, b, 255]);
            }
        }
    }
}

/// Brightness and the two colours to red, green, blue: the whole numbers the library multiplies
/// them by (there), sixteenths until the end.
fn colour(bright: u8, red: u8, blue: u8) -> [u8; 3] {
    let y = (i32::from(bright) << 6) * 19081 >> 16;
    let r = (i32::from(red) << 5) * 26640 >> 16;
    let b = (i32::from(blue) << 4) * 26640 >> 16;
    [y + 2 * r - 3632, y - r - b + 2215, y + 5 * b - 4467].map(|v| (v.clamp(0, 4095) >> 4) as u8)
}

/// Up to where each band of tones reaches (Hz), as the ear tells them apart; one more to the end.
const BANDS: [u32; 24] = [
    100, 200, 300, 400, 510, 630, 770, 920, 1080, 1270, 1480, 1720, 2000, 2320, 2700, 3150, 3700, 4400, 5300, 6400, 7700, 9500, 12000,
    15500,
];

/// How many eights of tones come alike.
const EIGHTS: [u8; 16] = [2, 3, 4, 5, 6, 8, 9, 10, 11, 12, 13, 14, 15, 16, 32, 64];

/// The sound of a film: blocks of tones, each one beginning in the last sixteenth of the one before.
pub struct Sound {
    pub rate: u32,
    pub channels: usize,
    /// All of it so far, the channels in turn.
    pub samples: Vec<i16>,
    /// Moments in a block.
    long: usize,
    /// Where the tones of each band begin, and the end of the last.
    bands: Vec<usize>,
    /// The end of the last block, to go over into the next one.
    tail: Vec<i16>,
    /// Room for the sums.
    spare: Vec<f64>,
}

impl Sound {
    /// `None` for a kind no film of the game's has.
    fn new(rate: u32, kind: u32) -> Option<Self> {
        // 16 bits, cosines
        if kind & 0x5000 != 0x5000 || rate == 0 {
            return None;
        }
        let long = match rate {
            44100.. => 2048,
            22050.. => 1024,
            _ => 512,
        };
        let top = rate.div_ceil(2);
        let within = BANDS.iter().position(|&b| top <= b).unwrap_or(BANDS.len());
        let begins = BANDS[..within].iter().map(|&b| ((b * long as u32 / 2 / top) as usize).max(1) * 2);
        let bands = std::iter::once(2).chain(begins).chain([long]).collect();
        Some(Self {
            rate,
            channels: if kind & 0x2000 != 0 { 2 } else { 1 },
            samples: Vec::new(),
            long,
            bands,
            tail: Vec::new(),
            spare: vec![0.0; long],
        })
    }

    /// The blocks that came with one picture; often there are none.
    fn read(&mut self, data: &[u8]) -> Option<()> {
        if data.is_empty() {
            return Some(());
        }
        let mut bits = Bits::new(data);
        // how much sound this makes
        bits.at = 32;
        while bits.at + 32 <= data.len() * 8 {
            self.block(&mut bits);
            bits.align();
        }
        (!bits.ran_out()).then_some(())
    }

    fn block(&mut self, bits: &mut Bits) {
        bits.at += 2;
        let mut block = vec![0; self.long * self.channels];
        for channel in 0..self.channels {
            let mut tones = vec![0.0; self.long];
            for tone in &mut tones[..2] {
                let power = bits.take(5);
                let size = f64::from(bits.take(23)) * 2f64.powi(power - 23);
                *tone = if bits.flag() { -size } else { size };
            }
            let strength: Vec<f64> = self.bands[1..].iter().map(|_| 10f64.powf(0.0664 * f64::from(bits.take(8).min(95)))).collect();
            let mut band = 0;
            let mut at = 2;
            while at < self.long {
                let eights = if bits.flag() { EIGHTS[bits.take(4) as usize] } else { 1 };
                let to = (at + usize::from(eights) * 8).min(self.long);
                let wide = bits.take(4) as u32;
                if wide == 0 {
                    at = to;
                    continue;
                }
                for tone in &mut tones[at..to] {
                    while self.bands[band + 1] <= at {
                        band += 1;
                    }
                    let size = bits.take(wide);
                    *tone = f64::from(bits.signed(size)) * strength[band];
                    at += 1;
                }
            }
            cosines(&mut tones, &mut self.spare);
            let loud = 2.0 / (self.long as f64).sqrt();
            for (to, v) in block[channel..].iter_mut().step_by(self.channels).zip(tones) {
                *to = (v * loud).round_ties_even().clamp(-32768.0, 32767.0) as i16;
            }
        }
        // from the last block's end into this one
        let over = block.len() / 16;
        for (i, (to, &from)) in block.iter_mut().zip(&self.tail).enumerate() {
            *to = ((i32::from(from) * (over - i) as i32 + i32::from(*to) * i as i32) >> over.ilog2()) as i16;
        }
        self.tail = block.split_off(block.len() - over);
        self.samples.append(&mut block);
    }
}

/// `1 / (2 cos(π (k + ½) / n))` for the first half of every power of two up to 2048: from `n / 2` on.
static HALVES: LazyLock<Vec<f64>> = LazyLock::new(|| {
    let mut all = vec![0.0; 2048];
    for half in (0..11).map(|b| 1usize << b) {
        for k in 0..half {
            all[half + k] = 0.5 / (std::f64::consts::PI * (k as f64 + 0.5) / (2 * half) as f64).cos();
        }
    }
    all
});

/// What the tones add up to: at moment `k` of `n`, every tone `j` times `cos(π j (k + ½) / n)`.
/// The even tones make the same sum half as long, and so do the odd ones, each with the one before
/// it, times `2 cos`; the second half mirrors the first. `spare` is as long as `tones`.
fn cosines(tones: &mut [f64], spare: &mut [f64]) {
    let half = tones.len() / 2;
    if half == 0 {
        return;
    }
    let (even, odd) = spare.split_at_mut(half);
    let mut before = 0.0;
    for (i, two) in tones.chunks_exact(2).enumerate() {
        even[i] = two[0];
        odd[i] = two[1] + before;
        before = two[1];
    }
    let (a, b) = tones.split_at_mut(half);
    cosines(even, a);
    cosines(odd, b);
    let by = &HALVES[half..2 * half];
    for k in 0..half {
        let o = odd[k] * by[k];
        a[k] = even[k] + o;
        b[half - 1 - k] = even[k] - o;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cinematics() -> std::path::PathBuf {
        crate::world::install_dir().join("Assets/Cinematics")
    }

    #[test]
    fn the_transforms_are_what_they_say() {
        let wave = |j: usize, k: usize, n: usize| (std::f64::consts::PI * j as f64 * (k as f64 + 0.5) / n as f64).cos();
        let mut tones: Vec<f64> = (0..64).map(|i| f64::from(i * 37 % 101 - 50)).collect();
        let sums: Vec<f64> = (0..64).map(|k| (0..64).map(|j| tones[j] * wave(j, k, 64)).sum()).collect();
        cosines(&mut tones, &mut [0.0; 64]);
        assert!(tones.iter().zip(&sums).all(|(a, b)| (a - b).abs() < 1e-8));
        // a block of one level, and one wave across it
        let mut waves = [0; 64];
        waves[0] = 100 << 8;
        assert_eq!(dots(&waves), [100; 64]);
        waves[1] = 4000;
        let row: Vec<i32> = dots(&waves)[..8].iter().map(|&v| i32::from(v) - 100).collect();
        let exact: Vec<i32> =
            (0..8).map(|k| (4000.0 / 256.0 * wave(1, k, 8) / (std::f64::consts::PI / 16.0).cos()).round() as i32).collect();
        assert!(row.iter().zip(&exact).all(|(a, b)| (a - b).abs() <= 1), "{row:?} {exact:?}");
    }

    #[test]
    #[ignore = "needs the original game"]
    fn the_menus_film_can_be_seen_and_heard() {
        let Some(mut film) = Film::open(&cinematics().join("RR_Menu.bik")) else { return };
        assert_eq!((film.wide, film.high, film.pictures()), (1024, 768, 600));
        let mut rgba = Vec::new();
        for _ in 0..12 {
            film.read().unwrap();
        }
        film.picture(&mut rgba);
        let dot = |x: usize, y: usize| &rgba[(y * 1024 + x) * 4..][..3];
        // the sky over the station, its red door
        let [sky, door] = [dot(300, 40), dot(740, 460)];
        assert!(sky[2] > 180 && sky[0] < 60, "{sky:?}");
        assert!(door[0] > 170 && door[1] < 60 && door[2] < 60, "{door:?}");
        let sound = film.sound().unwrap();
        assert_eq!((sound.rate, sound.channels), (44100, 2));
        let long = sound.samples.len() as f64 / 88200.0;
        assert!((0.0..0.05).contains(&(long - 600.0 * film.every)), "{long}");
        // a train goes by: loud in the middle, silent at the end
        let loud = |second: usize| sound.samples[second * 88200..][..88200].iter().map(|&v| f64::from(v).abs()).sum::<f64>() / 88200.0;
        assert!(loud(8) > 1000.0 && loud(0) < 200.0 && loud(19) < 400.0, "{} {} {}", loud(8), loud(0), loud(19));
    }

    #[test]
    #[ignore = "needs the original game"]
    fn a_broken_film_ends() {
        let Ok(mut bytes) = std::fs::read(cinematics().join("TWIMTBP_640x480.bik")) else { return };
        let end = bytes.len();
        for (i, b) in bytes[4000..end].iter_mut().enumerate() {
            if i % 97 == 0 {
                *b ^= 0x5a;
            }
        }
        let path = std::env::temp_dir().join(format!("smr-film-{}.bik", std::process::id()));
        std::fs::write(&path, bytes).unwrap();
        let mut film = Film::open(&path).unwrap();
        // whatever comes out, nothing falls over
        while film.at < film.pictures() {
            let _ = film.read();
        }
        let _ = film.sound();
        drop(film);
        std::fs::remove_file(path).unwrap();
        assert!(Film::open(&cinematics().join("none.bik")).is_none());
    }
}
