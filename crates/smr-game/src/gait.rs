//! What a train's engine is seen doing: the layers of its animation (sets them,
//! the original clears them, moves them on). They are shown only; the way the
//! train moves does not depend on them.

use crate::cues::{BEFORE, Played};

/// Animations of an engine, in the order they are laid over each other: the numbers its KFM knows
/// them by (`<EventCodes>` of RRT_Trains.xml): the wheels idle, starting, running and stopping, the
/// engine idle, starting, running, struggling and stopping, its bell and whistle.
pub const EVENTS: [i32; 11] = [0, 2, 1, 3, 5100, 5201, 5101, 5102, 5301, 500, 600];
const WHEELS: usize = 0;
const BODY: usize = 4;
const BELL: usize = 9;
const HORN: usize = 10;
/// Uphill this steep the engine is seen to struggle, unless it still gains speed.
pub const STEEP: f32 = 0.157_079_64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Run {
    Idle,
    Start,
    Normal,
    Struggle,
    Stop,
}

/// How a train moves now.
#[derive(Clone, Copy, Debug, Default)]
pub struct Motion {
    /// Under way, not standing at a stop.
    pub running: bool,
    pub braking: bool,
    /// Going up steeply and slowing down.
    pub labours: bool,
    /// The player rings or whistles.
    pub calls: [bool; 2],
}

#[derive(Clone, Copy, Debug)]
pub struct Gait {
    pub run: Run,
    /// Seconds into the engine's own layer, the bell's and the whistle's.
    at: f32,
    bell: Option<f32>,
    horn: Option<f32>,
    /// Seconds of this round of the bell.
    round: f32,
    was: Option<[bool; 2]>,
}

impl Default for Gait {
    fn default() -> Self {
        Self { run: Run::Idle, at: BEFORE, bell: None, horn: None, round: 0.0, was: None }
    }
}

impl Gait {
    fn wheels(&self) -> usize {
        WHEELS
            + match self.run {
                Run::Idle => 0,
                Run::Start => 1,
                Run::Normal | Run::Struggle => 2,
                Run::Stop => 3,
            }
    }

    fn body(&self) -> usize {
        BODY + self.run as usize
    }

    /// Go on by `dt` seconds, over which the wheels turned from one time of their layer to another
    /// (`rolled`); `len` gives the length of an animation, 0 of one there is none of. Tells what
    /// plays.
    pub fn tick(&mut self, m: &Motion, dt: f32, rolled: [f32; 2], len: impl Fn(usize) -> f32) -> Vec<Played> {
        let was = self.body();
        let now = [m.running, m.running && m.braking];
        let begins = [0, 1].map(|k| self.was.is_some_and(|w| now[k] && !w[k]));
        let ends = self.at >= len(self.body());
        let mut again = false;
        if self.was.is_none() {
            // first seen in the middle of it
            self.run = if !m.running {
                Run::Idle
            } else if m.braking {
                Run::Stop
            } else {
                Run::Normal
            };
        } else if !m.running {
            self.run = Run::Idle;
        } else if begins[1] || now[1] && self.run != Run::Stop {
            //
            self.run = Run::Stop;
        } else if begins[0] {
            //
            self.run = Run::Start;
        } else if now[1] {
            again = ends;
        } else if self.run != Run::Start || ends {
            self.run = if m.labours { Run::Struggle } else { Run::Normal };
        }
        // neither is begun again while it sounds
        if (begins[1] || m.calls[0]) && self.bell.is_none() {
            (self.bell, self.round) = (Some(BEFORE), 0.0);
        }
        if (begins[0] || m.calls[1]) && self.horn.is_none() {
            self.horn = Some(BEFORE);
        }
        self.was = Some(now);
        if self.body() != was || again {
            self.at = BEFORE;
        }
        // the bell goes on round and round for as long as it brakes
        if self.bell.is_some() && self.round >= len(BELL) {
            self.round = 0.0;
            self.bell = self.bell.filter(|_| self.run == Run::Stop);
        }
        self.horn = self.horn.filter(|t| *t < len(HORN));
        self.round += dt;
        let mut out =
            vec![Played { file: self.wheels(), from: rolled[0], to: rolled[1], pace: 0.0 }, Played::on(self.body(), &mut self.at, dt)];
        for (file, t) in [(BELL, &mut self.bell), (HORN, &mut self.horn)] {
            out.extend(t.as_mut().map(|t| Played::on(file, t, dt)));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_engine_starts_runs_brakes_and_stands() {
        let len = |f: usize| if f == HORN { 0.5 } else { 2.0 };
        let mut g = Gait::default();
        // what it does then, how long the bell went on, how often its own animation and the bell began
        let mut go = |m: Motion, secs: f32| {
            let mut bells = 0;
            let mut begun = [0; 2];
            for _ in 0..(secs * 10.0).round() as usize {
                let played = g.tick(&m, 0.1, [1.0, 1.05], len);
                bells += played.iter().filter(|p| p.file == BELL).count();
                for (k, all) in [BODY..BELL, BELL..HORN].into_iter().enumerate() {
                    begun[k] += played.iter().filter(|p| all.contains(&p.file) && p.from < 0.0).count();
                }
                assert_eq!(played[0], Played { file: g.wheels(), from: 1.0, to: 1.05, pace: 0.0 });
            }
            (g.run, bells, begun)
        };
        let run = Motion { running: true, ..Default::default() };
        assert_eq!(go(Motion::default(), 1.0).0, Run::Idle);
        assert_eq!(go(run, 1.0).0, Run::Start);
        assert_eq!(go(run, 2.0).0, Run::Normal);
        assert_eq!(go(Motion { labours: true, ..run }, 0.1).0, Run::Struggle);
        assert_eq!(go(run, 0.1).0, Run::Normal);
        // braking for longer than its animation: that starts over, the bell goes round and round
        let (r, bells, begun) = go(Motion { braking: true, ..run }, 5.0);
        assert_eq!((r, bells, begun), (Run::Stop, 50, [3, 1]));
        let (r, bells, _) = go(Motion::default(), 5.0);
        assert_eq!(r, Run::Idle);
        assert!((1..21).contains(&bells), "rings on for {bells}");
        // the player's calls; one that sounds is not begun again
        let call = Motion { calls: [true, true], ..Default::default() };
        assert_eq!(go(call, 1.0).2, [0, 1]);
    }
}
