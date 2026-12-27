//! The text keys of a model's animations: what they start ("Effect:node:TYPE", "SOUND:SCRIPT,…") and when they come up. The animation library lists what comes next of a model and
//! makes the list anew only when something came up, began or ended; and all of that waits while
//! the model is out of view.

use crate::actors::Act;
use crate::anim::Sequence;
use smr_nif::{Block, Get, Nif};
use std::rc::Rc;

/// What a key starts.
#[derive(Clone, Debug, PartialEq)]
pub enum Start {
    /// An effect of that type on a node.
    Effect(String, Rc<str>),
    /// A sound from where the model stands.
    Sound(Rc<str>),
}

/// A text key of an animation; many only mark its beginning and end.
#[derive(Clone, Debug, PartialEq)]
pub struct Cue {
    pub time: f32,
    pub starts: Vec<Start>,
}

impl Cue {
    /// All of a sequence's; one key may hold several lines.
    pub(crate) fn read(nif: &Nif, sequence: &Block) -> Vec<Self> {
        let Some(keys) = sequence.link("Text Keys").and_then(|i| nif.blocks.get(i)) else { return Vec::new() };
        keys.list("Text Keys")
            .iter()
            .map(|k| Self { time: k.float("Time"), starts: k.text("Value").lines().flat_map(starts).collect() })
            .collect()
    }
}

fn starts(line: &str) -> Vec<Start> {
    let Some((what, rest)) = line.split_once(':') else { return Vec::new() };
    match what.trim().to_lowercase().as_str() {
        "effect" => rest
            .split_once(':')
            .map(|(node, kind)| Start::Effect(node.trim().to_string(), kind.trim().to_uppercase().into()))
            .into_iter()
            .collect(),
        "sound" => rest.split(',').map(str::trim).filter(|s| !s.is_empty()).map(|s| Start::Sound(s.to_uppercase().into())).collect(),
        _ => Vec::new(),
    }
}

/// Where an animation stands that has just been begun: before its very first moment.
pub const BEFORE: f32 = -1e-3;

/// An animation played from one moment to another (seconds from its beginning, not wrapped).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Played {
    pub file: usize,
    pub from: f32,
    pub to: f32,
    /// Its seconds in one of the clock's; 0 for wheels, which turn by the way they roll and bring
    /// up their keys as they come to them.
    pub pace: f32,
}

impl Played {
    /// Animation `file` goes on from `at` by `dt` seconds.
    pub fn on(file: usize, at: &mut f32, dt: f32) -> Self {
        let from = *at;
        *at += dt;
        Self { file, from, to: *at, pace: 1.0 }
    }

    /// Keys these wheels came to.
    fn rolled_over(&self, s: &Sequence) -> impl Iterator<Item = usize> {
        let (from, to, start, len) = (self.from, self.to, s.start, (s.stop - s.start).max(1e-3));
        let keys = s.cues.iter().enumerate().filter(move |(_, c)| {
            let at = (c.time - start).clamp(0.0, len);
            // the first round it comes up in after `from`
            let round = ((from - at) / len).floor() + 1.0;
            to > from && at + round.max(0.0) * len <= to
        });
        keys.map(|k| k.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct On {
    act: usize,
    pace: f32,
    /// The clock at its beginning; None until the model was in view after that.
    since: Option<f64>,
}

/// What is to come up of the animations of one model.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Coming {
    /// Whose effects they are: they end with it.
    pub(crate) owner: Rc<()>,
    /// Some of them may still be there.
    pub(crate) smokes: bool,
    /// Which model that is, by where its nodes are kept.
    pub(crate) model: usize,
    clock: f64,
    /// Those that play, in the order they began.
    on: Vec<On>,
    /// When, of which animation, which of its keys; the first ones first.
    next: Vec<(f64, usize, usize)>,
    /// One began or ended since the list was made.
    stale: bool,
    /// It had its first look round, for which it need not be in view.
    met: bool,
}

/// How far into its round, `len` long, an animation counts as that has begun and not been set to
/// the clock yet: the library has the lowest number there is for its beginning.
/// What stands at 0 therefore comes up late the first time, unless something else does before.
fn unset(len: f64) -> f64 {
    let over = f32::MAX as f64 % len;
    if over > 0.0 { len - over } else { 0.0 }
}

impl Coming {
    /// For another model.
    pub(crate) fn of(model: usize) -> Self {
        Self { model, ..Default::default() }
    }

    /// Go on by `dt` seconds, `played` being all that plays on the model. Tells what ended.
    pub fn step(&mut self, played: &[Played], dt: f32) -> Vec<usize> {
        self.clock += dt as f64;
        let mut ended = Vec::new();
        self.on.retain(|o| {
            let goes_on = played.iter().any(|p| p.file == o.act && p.from >= 0.0);
            if !goes_on {
                ended.push(o.act);
            }
            goes_on
        });
        self.stale |= !ended.is_empty();
        for p in played {
            if !self.on.iter().any(|o| o.act == p.file) {
                // one begun in the middle is set to that
                let since = (p.from >= 0.0).then(|| self.clock - (p.to / p.pace.max(1e-6)) as f64);
                self.on.push(On { act: p.file, pace: p.pace, since });
                self.stale = true;
            }
        }
        ended
    }

    /// Whether there is anything to do for a model in view.
    pub fn due(&self) -> bool {
        !self.met || self.stale || self.next.first().is_some_and(|n| n.0 < self.clock)
    }

    /// It had its first look round.
    pub fn met(&self) -> bool {
        self.met
    }

    /// The model is in view: what came up since it last was, each key once (the animation and the
    /// key's number there), and what comes next.
    pub fn bring(&mut self, sequences: &[Option<Sequence>]) -> Vec<(usize, usize)> {
        let n = self.next.partition_point(|n| n.0 < self.clock);
        let up: Vec<_> = self.next.drain(..n).map(|(_, act, key)| (act, key)).collect();
        if n > 0 || self.stale || !self.met {
            self.list(sequences);
        }
        (self.met, self.stale) = (true, false);
        for o in &mut self.on {
            o.since.get_or_insert(self.clock);
        }
        up
    }

    fn list(&mut self, sequences: &[Option<Sequence>]) {
        self.next.clear();
        for o in self.on.iter().filter(|o| o.pace > 0.0) {
            let Some(s) = sequences.get(o.act).and_then(Option::as_ref) else { continue };
            let len = lasts(s);
            let now = match o.since {
                Some(_) => self.now(o, s),
                None if goes_round(s) => unset(len),
                None => 0.0,
            };
            for (k, c) in s.cues.iter().enumerate() {
                let at = (c.time - s.start) as f64;
                let wait = match at - now {
                    w if w >= 0.0 => w,
                    w if goes_round(s) => w + len,
                    _ => continue,
                };
                self.next.push((self.clock + wait / o.pace as f64, o.act, k));
            }
        }
        self.next.sort_by(|a, b| a.0.total_cmp(&b.0));
    }

    /// Seconds into the animation, within its round.
    fn now(&self, o: &On, s: &Sequence) -> f64 {
        let gone = o.since.map_or(0.0, |since| (self.clock - since) * o.pace as f64);
        if goes_round(s) { gone.rem_euclid(lasts(s)) } else { gone.clamp(0.0, lasts(s)) }
    }

    /// The animations `played` with the time each has got to: one that began out of view is still
    /// at its beginning when it comes into it.
    pub fn acts(&self, played: &[Played], sequences: &[Option<Sequence>]) -> Vec<Act> {
        let time = |p: &Played| {
            let o = self.on.iter().find(|o| o.act == p.file && o.pace > 0.0)?;
            Some(self.now(o, sequences.get(p.file)?.as_ref()?) as f32)
        };
        played.iter().map(|p| (p.file, time(p).unwrap_or(p.to.max(0.0)))).collect()
    }
}

fn lasts(s: &Sequence) -> f64 {
    ((s.stop - s.start) as f64).max(1e-3)
}

fn goes_round(s: &Sequence) -> bool {
    s.cycle == 0
}

/// Keys that wheels among `played` came to.
pub fn rolled_over<'a>(played: &'a [Played], sequences: &'a [Option<Sequence>]) -> impl Iterator<Item = (usize, usize)> + 'a {
    let wheels = played.iter().filter(|p| p.pace == 0.0).filter_map(|p| Some((p, sequences.get(p.file)?.as_ref()?)));
    wheels.flat_map(|(p, s)| p.rolled_over(s).map(|k| (p.file, k)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An animation with keys at these times.
    fn sequence(len: f32, once: bool, at: &[f32]) -> Option<Sequence> {
        let mut s = Sequence::default();
        (s.stop, s.cycle) = (len, if once { 2 } else { 0 });
        s.cues = at.iter().map(|&time| Cue { time, starts: Vec::new() }).collect();
        Some(s)
    }

    /// Play them for `secs`, `new` the first time; when which keys came up.
    fn play(c: &mut Coming, s: &[Option<Sequence>], at: &mut [f32], secs: f32, seen: bool) -> Vec<(f32, usize, usize)> {
        const DT: f32 = 0.01;
        let mut out = Vec::new();
        for i in 1..=(secs / DT).round() as usize {
            let played: Vec<Played> = at.iter_mut().enumerate().filter(|(_, t)| t.is_finite()).map(|(k, t)| Played::on(k, t, DT)).collect();
            c.step(&played, DT);
            if c.due() && (seen || !c.met()) {
                out.extend(c.bring(s).into_iter().map(|(a, k)| ((i as f32 * DT * 100.0).round() / 100.0, a, k)));
            }
        }
        out
    }

    #[test]
    fn keys_say_what_to_start() {
        assert_eq!(starts("Effect: dummy_fx :fx_smoke"), [Start::Effect("dummy_fx".into(), "FX_SMOKE".into())]);
        assert_eq!(starts("SOUND:AS3D_A, as3d_b,"), [Start::Sound("AS3D_A".into()), Start::Sound("AS3D_B".into())]);
        assert!(starts("start eventcode=121").is_empty() && starts("F:3").is_empty());
    }

    #[test]
    fn what_goes_round_comes_up_late_the_first_time() {
        // (3.333 s: the first level of a power plant)
        let s = [sequence(3.333_333, false, &[0.0, 3.333_333])];
        let late = 3.333_333 - unset(3.333_333_f32 as f64) as f32;
        let up = play(&mut Coming::default(), &s, &mut [BEFORE], 12.0, true);
        let first: Vec<f32> = up.iter().filter(|u| u.2 == 0).map(|u| u.0).collect();
        assert_eq!(first.len(), 4, "{first:?}");
        assert!(late > 0.1 && (first[0] - late).abs() < 0.03, "{first:?}, {late}");
        // from then on where it stands
        for (n, t) in first[1..].iter().enumerate() {
            assert!((t - 3.333 * (n + 1) as f32).abs() < 0.03, "{first:?}");
        }
        // a whole number of rounds fits: it comes up at once
        assert_eq!(unset(2.0), 0.0);
        assert_eq!(play(&mut Coming::default(), &[sequence(2.0, false, &[0.0])], &mut [BEFORE], 3.0, true).len(), 2);
    }

    #[test]
    fn what_plays_once_comes_up_at_its_time() {
        let s = [sequence(1.0, true, &[0.0, 0.5, 1.0]), sequence(3.333_333, false, &[0.0])];
        let mut up = play(&mut Coming::default(), &s, &mut [BEFORE, f32::NAN], 5.0, true);
        assert!(up.len() > 300, "what stands at the very end comes up for as long as that lasts");
        up.dedup_by_key(|u| u.2);
        assert_eq!(up.iter().map(|u| u.2).collect::<Vec<_>>(), [0, 1, 2]);
        assert!(up[0].0 < 0.03 && (up[1].0 - 0.5).abs() < 0.03 && (up[2].0 - 1.0).abs() < 0.03, "{up:?}");
        // it sets the other one to the clock too: that comes up first a round later
        let up = play(&mut Coming::default(), &s, &mut [BEFORE, BEFORE], 4.0, true);
        let other: Vec<f32> = up.iter().filter(|u| u.1 == 1).map(|u| u.0).collect();
        assert!(other.len() == 1 && (other[0] - 3.33).abs() < 0.03, "{other:?}");
    }

    #[test]
    fn out_of_view_it_waits() {
        let s = [sequence(1.0, false, &[0.2]), sequence(2.0, true, &[0.0, 1.5])];
        let mut c = Coming::default();
        let mut at = [0.0, f32::NAN];
        assert_eq!(play(&mut c, &s, &mut at, 0.1, true), []);
        // ten times round: it comes up once as it comes into view, then as it stands
        assert_eq!(play(&mut c, &s, &mut at, 10.0, false), []);
        let up = play(&mut c, &s, &mut at, 1.0, true);
        assert_eq!(up.iter().map(|u| u.0).collect::<Vec<_>>(), [0.01, 0.11], "{up:?}");
        // one begun meanwhile begins as it is seen
        at[1] = BEFORE;
        assert_eq!(play(&mut c, &s, &mut at, 0.5, false), []);
        let acts = |c: &Coming| c.acts(&[Played { file: 1, from: 0.5, to: 0.5, pace: 1.0 }], &s)[0].1;
        assert_eq!(acts(&c), 0.0);
        let up = play(&mut c, &s, &mut at, 1.6, true);
        let own: Vec<f32> = up.iter().filter(|u| u.1 == 1).map(|u| u.0).collect();
        assert!(own.len() == 2 && own[0] < 0.03 && (own[1] - 1.5).abs() < 0.03, "{own:?}");
        assert!((acts(&c) - 1.59).abs() < 1e-3, "{}", acts(&c));
    }

    #[test]
    fn begun_in_the_middle_it_goes_on_from_there() {
        let s = [sequence(3.0, true, &[0.0, 1.0, 2.0])];
        let up = play(&mut Coming::default(), &s, &mut [1.5], 2.0, true);
        assert!(up.len() == 1 && up[0].2 == 2 && (up[0].0 - 0.5).abs() < 0.03, "{up:?}");
        // begun again: from the start
        let mut c = Coming::default();
        play(&mut c, &s, &mut [1.5], 0.1, true);
        assert_eq!(c.step(&[Played { file: 0, from: BEFORE, to: 0.0, pace: 1.0 }], 0.01), [0], "the old one has ended");
        assert_eq!(c.step(&[], 0.01), [0]);
    }

    #[test]
    fn a_slow_one_takes_its_time() {
        let s = [sequence(2.0, true, &[1.0])];
        let (mut c, mut at, mut came) = (Coming::default(), BEFORE, None);
        for i in 1..=500 {
            let p = Played { pace: 0.5, ..Played::on(0, &mut at, 0.005) };
            c.step(&[p], 0.01);
            if c.due() && !c.bring(&s).is_empty() {
                came = Some(i);
            }
        }
        assert!(came.is_some_and(|i: i32| (i - 200).abs() < 4), "{came:?}");
    }

    #[test]
    fn wheels_come_to_their_keys_once_a_round() {
        let s = sequence(2.0, false, &[0.0, 0.5]).unwrap();
        let count = |from: f32, to: f32| Played { file: 0, from, to, pace: 0.0 }.rolled_over(&s).count();
        assert_eq!((count(-0.001, 0.1), count(0.1, 0.4), count(0.4, 0.6), count(1.9, 2.1), count(2.3, 2.6)), (1, 0, 1, 1, 1));
        assert_eq!((count(0.5, 0.5), count(1.0, 1.0)), (0, 0));
        assert_eq!((0..1000).map(|i| count(i as f32 * 0.01, (i + 1) as f32 * 0.01)).sum::<usize>(), 10, "five rounds of two");
    }
}
