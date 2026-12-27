//! How the picture on a shape is moved, turned and scaled over it (`NiTextureTransform`), and what
//! changes that with time: belts, running water, rays of light.

use crate::curve::Curve;
use smr_nif::{Block, Get, Nif, Value};

/// From where a point is on a shape to where it is in the picture: what (u, v, 1) is multiplied by.
pub(crate) type Rows = [[f32; 3]; 2];
pub(crate) const STILL: Rows = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];

/// How the picture lies.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Slide {
    /// Moved along u and v, turned, scaled along u and v: as the controllers number them.
    pub parts: [f32; 5],
    centre: [f32; 2],
    /// In which order that is done (`TransformMethod`): Maya's old one, Max's.
    way: i64,
}

impl Default for Slide {
    fn default() -> Self {
        Self { parts: [0.0, 0.0, 0.0, 1.0, 1.0], centre: [0.5; 2], way: 1 }
    }
}

impl Slide {
    pub fn rows(&self) -> Rows {
        let ([tu, tv, turn, su, sv], [cu, cv]) = (self.parts, self.centre);
        let (s, c) = turn.sin_cos();
        match self.way {
            0 => {
                let (u, v) = (tu - cu, tv - cv);
                [[c * su, -s * sv, c * u - s * v + cu], [s * su, c * sv, s * u + c * v + cv]]
            }
            1 => {
                let (u, v) = (-cu - tu, tv - cv);
                [[c * su, s * su, (c * u + s * v) * su + cu], [-s * sv, c * sv, (c * v - s * u) * sv + cv]]
            }
            _ => STILL,
        }
    }
}

/// When a controller runs and what it does at its end.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Span {
    pub start: f32,
    pub stop: f32,
    /// 0: over and over, 1: there and back, 2: once.
    pub cycle: i64,
}

impl Span {
    /// Of a controller of a NIF.
    pub fn of(c: &Block) -> Self {
        Self { start: c.float("Start Time"), stop: c.float("Stop Time"), cycle: c.int("Flags") >> 1 & 3 }
    }

    /// The time of the keys `time` seconds after the beginning.
    pub fn at(&self, time: f32) -> f32 {
        let len = (self.stop - self.start).max(1e-6);
        self.start
            + match self.cycle {
                1 => len - (time.rem_euclid(2.0 * len) - len).abs(),
                2 => time.clamp(0.0, len),
                _ => time.rem_euclid(len),
            }
    }
}

/// Does a controller of a NIF go by itself? One that waits for a KF (bit 5; files older than
/// 10.1.0.109 have that for something else) keeps to what it holds.
pub(crate) fn runs(nif: &Nif, c: &Block) -> bool {
    let flags = c.int("Flags");
    flags & 8 != 0 && (flags & 0x20 == 0 || nif.version < 0x0A01_006D)
}

/// What changes one of `Slide::parts`.
#[derive(Clone, Debug)]
pub(crate) struct Slider {
    pub part: usize,
    pub keys: Curve<1>,
    /// Its own time; one of a KF goes by the time of that.
    pub span: Option<Span>,
}

impl Slider {
    /// Which part a KF names, if it is one of the base picture's: `0-0-TT_TRANSLATE_V`.
    pub fn named(what: &str) -> Option<usize> {
        let name = what.strip_prefix("0-0-TT_")?;
        ["TRANSLATE_U", "TRANSLATE_V", "ROTATE", "SCALE_U", "SCALE_V"].iter().position(|n| *n == name)
    }

    /// Set its part as it is at `time`, that of a KF its keys' time.
    pub fn put(&self, time: f32, on: &mut Slide) {
        if let (Some([v]), Some(part)) = (self.keys.at(self.span.map_or(time, |s| s.at(time))), on.parts.get_mut(self.part)) {
            *part = v;
        }
    }
}

/// How the picture of a shape lies, and what moves it by itself.
#[derive(Clone, Debug, Default)]
pub(crate) struct Slides {
    pub rest: Slide,
    pub own: Vec<Slider>,
}

impl Slides {
    /// Of the base picture of a `NiTexturingProperty`.
    pub fn read(nif: &Nif, property: &Block) -> Self {
        let pair = |v: &Value, name: &str| <[f32; 2]>::try_from(v.floats(name)).ok();
        let rest = property.get("Base Texture").filter(|d| d.int("Has Texture Transform") != 0).map(|d| {
            let ([tu, tv], [su, sv]) = (pair(d, "Translation").unwrap_or([0.0; 2]), pair(d, "Tiling").unwrap_or([1.0; 2]));
            Slide {
                parts: [tu, tv, d.float("W Rotation"), su, sv],
                centre: pair(d, "Center Offset").unwrap_or([0.5; 2]),
                way: d.int("Transform Type?"),
            }
        });
        let linked = |b: &Block, field: &str| b.link(field).and_then(|i| nif.blocks.get(i));
        let mut own = Vec::new();
        let mut next = linked(property, "Controller");
        while let Some(c) = next {
            // (the original's files move the base picture alone)
            if c.ty == "NiTextureTransformController" && runs(nif, c) && c.int("Unknown2") == 0 && c.int("Texture Slot") == 0 {
                // (an old file has its keys without an interpolator; one of a KFM is moved by its KFs)
                let of = |b: &Block| Curve::read(linked(b, "Data").and_then(|d| d.get("Data")));
                let keys = match linked(c, "Interpolator") {
                    Some(i) if i.ty == "NiFloatInterpolator" => {
                        Some(of(i)).map(|k| if k.is_empty() { Curve::constant([i.float("Float Value")]) } else { k })
                    }
                    Some(_) => None,
                    None => Some(of(c)).filter(|k| !k.is_empty()),
                };
                own.extend(keys.map(|keys| Slider { part: c.int("Operation") as usize, keys, span: Some(Span::of(c)) }));
            }
            next = linked(c, "Next Controller");
        }
        Self { rest: rest.unwrap_or_default(), own }
    }

    /// Does the picture lie as it was drawn, always?
    pub fn still(&self) -> bool {
        self.own.is_empty() && self.rest.rows() == STILL
    }

    /// How it lies `time` seconds after the shape came.
    pub fn at(&self, time: f32) -> Slide {
        let mut s = self.rest;
        self.own.iter().for_each(|o| o.put(time, &mut s));
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn there(s: &Slide, u: f32, v: f32) -> [f32; 2] {
        s.rows().map(|r| r[0] * u + r[1] * v + r[2])
    }

    #[test]
    fn a_picture_is_moved_turned_and_scaled_about_its_middle() {
        let of = |parts| Slide { parts, ..Default::default() };
        assert_eq!(of([0.0, 0.0, 0.0, 1.0, 1.0]).rows(), STILL);
        assert_eq!(there(&of([0.25, 0.0, 0.0, 1.0, 1.0]), 0.5, 0.5), [0.25, 0.5]);
        assert_eq!(there(&of([0.0, 0.25, 0.0, 1.0, 1.0]), 0.5, 0.5), [0.5, 0.75]);
        assert_eq!(there(&of([0.0, 0.0, 0.0, 2.0, 3.0]), 1.0, 1.0), [1.5, 2.0]);
        let [u, v] = there(&of([0.0, 0.0, std::f32::consts::FRAC_PI_2, 1.0, 1.0]), 1.0, 0.5);
        assert!((u - 0.5).abs() < 1e-6 && v.abs() < 1e-6, "{u} {v}");
    }

    #[test]
    fn it_runs_over_and_over_or_there_and_back_or_once() {
        let at = |cycle: i64, t: f32| Span { start: 1.0, stop: 5.0, cycle }.at(t);
        assert_eq!([at(0, 0.0), at(0, 3.0), at(0, 5.0)], [1.0, 4.0, 2.0]);
        assert_eq!([at(1, 0.0), at(1, 3.0), at(1, 5.0), at(1, 9.0)], [1.0, 4.0, 4.0, 2.0]);
        assert_eq!([at(2, 0.0), at(2, 3.0), at(2, 5.0)], [1.0, 4.0, 5.0]);
    }
}
