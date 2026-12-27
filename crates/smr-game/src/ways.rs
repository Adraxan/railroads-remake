//! Our own way-finding for trains (this branch only): the quickest way through all the stops of a
//! round, by the time the bends and slopes take, with the platform of every stop chosen for what
//! comes after it as well. The original takes the nearest platform each time, even one from which
//! the next stop can only be reached by going round half the map.

use crate::network::{Network, PieceId, turn};
use std::cell::Cell;
use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::f32::consts::PI;
use std::sync::{Arc, Mutex};

thread_local! {
    // (the tests of the original's rules want those)
    static SMART: Cell<bool> = const { Cell::new(!cfg!(test)) };
    // what the game played says of its trains (`rules.rs`)
    static OLD: Cell<bool> = const { Cell::new(false) };
}

/// Trains find their way by themselves; off, they go by the original's rules.
pub fn smart() -> bool {
    clever() && !OLD.with(Cell::get)
}

/// The same for the rivals, unless the game says otherwise (`Game::clever`).
pub fn clever() -> bool {
    SMART.with(Cell::get)
}

/// The trains of the game played go by the original's rules.
pub(crate) fn by_original(on: bool) {
    OLD.with(|o| o.set(on));
}

pub fn set_smart(on: bool) {
    SMART.with(|s| s.set(on));
}

/// Trains find their way by themselves as long as this lives.
#[cfg(test)]
pub(crate) struct Smart;

#[cfg(test)]
impl Smart {
    pub(crate) fn on() -> Self {
        set_smart(true);
        Self
    }
}

#[cfg(test)]
impl Drop for Smart {
    fn drop(&mut self) {
        set_smart(false);
    }
}

/// A piece of track and the way it is run, as one number.
pub type Run = usize;

pub fn run_of((p, fwd): (PieceId, bool)) -> Run {
    2 * p + usize::from(fwd)
}

pub fn piece_of(r: Run) -> (PieceId, bool) {
    (r / 2, r % 2 == 1)
}

/// Units a train makes in a step at 1 mph.
pub const PER_STEP: f32 = 0.25 * 7.5;

/// How the track lies every so often along a piece.
#[derive(Clone, Copy, Debug)]
pub struct Lie {
    /// Speed its bends allow, run from `b` to `a` and from `a` to `b`.
    pub bend: [f32; 2],
    /// Slope from `a` to `b`.
    pub pitch: f32,
}

/// What the way-finding wants to know of the track, worked out anew only when that changes.
#[derive(Debug, Default)]
pub struct Rail {
    stamp: u64,
    /// The runs each run leads on to.
    pub next: Vec<Vec<Run>>,
    pub lies: Vec<Vec<Lie>>,
    /// Steps an ordinary train takes for each run.
    pub time: Vec<f32>,
}

/// The [`Rail`] of a network, shared by its copies.
#[derive(Default)]
pub struct Kept(Mutex<Option<Arc<Rail>>>);

impl Clone for Kept {
    fn clone(&self) -> Self {
        Self(Mutex::new(self.0.lock().ok().and_then(|r| r.clone())))
    }
}

/// The speed a steady bend of `per_unit` degrees allows: it is limited by the turn a step makes,
/// which grows with the speed (`crate::train::curve_limit`). Where the track points the same way
/// 400 units on, no more than that turn counts.
fn bend_speed(per_unit: f32, far: f32) -> f32 {
    const BANDS: [(f32, f32); 8] =
        [(200.0, 1.5), (80.0, 2.0), (70.0, 2.5), (60.0, 3.25), (50.0, 4.0), (40.0, 4.75), (30.0, 5.5), (20.0, 6.5)];
    let k = (per_unit * PER_STEP).max(1e-6);
    BANDS.iter().map(|&(v, most)| v.min(most / k)).fold(crate::train::curve_limit(far.to_radians()), f32::max)
}

impl Rail {
    fn stamp(net: &Network) -> u64 {
        let mut h = net.pieces.len() as u64 ^ 0x9E37_79B9_7F4A_7C15;
        for p in &net.pieces {
            for x in [p.a as u64, p.b as u64, p.owner as u64, u64::from(p.curve.length.to_bits())] {
                h = (h ^ x).wrapping_mul(0x0100_0000_01B3).rotate_left(23);
            }
        }
        h
    }

    fn new(net: &Network, stamp: u64) -> Self {
        let next = (0..2 * net.pieces.len())
            .map(|r| {
                let (p, fwd) = piece_of(r);
                let exit = if fwd { net.pieces[p].b } else { net.pieces[p].a };
                let arrive = net.away(p, exit);
                let on =
                    |&&q: &&PieceId| q != p && turn(net.away(q, exit), arrive) >= PI / 2.0 && net.pieces[q].owner == net.pieces[p].owner;
                net.nodes[exit].pieces.iter().filter(on).map(|&q| run_of((q, net.pieces[q].a == exit))).collect()
            })
            .collect();
        let lies: Vec<Vec<Lie>> = net
            .pieces
            .iter()
            .map(|p| {
                let (c, len) = (&p.curve, p.curve.length.max(1.0));
                let n = (len / 120.0).round().clamp(2.0, 64.0) as usize;
                let heading: Vec<f32> = (0..=n).map(|i| c.heading(i as f32 / n as f32)).collect();
                let far = (400.0 / len * n as f32).ceil() as usize;
                (0..n)
                    .map(|i| {
                        let sharp = turn(heading[i], heading[i + 1]).to_degrees() / (len / n as f32);
                        let on = turn(heading[i], heading[(i + far).min(n)]).to_degrees();
                        let back = turn(heading[i + 1], heading[(i + 1).saturating_sub(far)]).to_degrees();
                        let t = (i as f32 + 0.5) / n as f32;
                        Lie {
                            bend: [bend_speed(sharp, back), bend_speed(sharp, on)],
                            pitch: crate::structures::pitch(c, c.derivative(t)[2]),
                        }
                    })
                    .collect()
            })
            .collect();
        let mut rail = Self { stamp, next, lies, time: Vec::new() };
        rail.time = (0..2 * net.pieces.len()).map(|r| rail.steps(net, r, |pitch| 60.0 / (1.0 + 6.0 * pitch.max(0.0)))).collect();
        rail
    }

    /// Steps run `r` takes a train whose engine makes `engine(slope)` mph.
    pub fn steps(&self, net: &Network, r: Run, engine: impl Fn(f32) -> f32) -> f32 {
        let (p, fwd) = piece_of(r);
        let lies = &self.lies[p];
        let each = net.pieces[p].curve.length / lies.len() as f32 / PER_STEP;
        lies.iter().map(|l| each / l.bend[usize::from(fwd)].min(engine(if fwd { l.pitch } else { -l.pitch })).max(4.0)).sum()
    }

    /// The runs that lead to run `r`.
    pub fn before(&self, r: Run) -> impl Iterator<Item = Run> + '_ {
        self.next[r ^ 1].iter().map(|&q| q ^ 1)
    }

    /// Time from any of `starts` (each with the time its end is reached) to the end of every run,
    /// and the run before it; no further than until `done` says so.
    pub fn spread(&self, starts: &[(Run, f32)], done: impl FnMut(Run, f32) -> bool) -> (Vec<f32>, Vec<u32>) {
        self.spread_by(&self.time, starts, done)
    }

    /// The same with other times for the runs.
    pub fn spread_by(&self, time: &[f32], starts: &[(Run, f32)], mut done: impl FnMut(Run, f32) -> bool) -> (Vec<f32>, Vec<u32>) {
        let n = self.next.len();
        let (mut at, mut from) = (vec![f32::INFINITY; n], vec![u32::MAX; n]);
        let mut heap = BinaryHeap::new();
        let mut seen = vec![false; n];
        let key = |t: f32| Reverse((t * 64.0) as u64);
        for &(r, t) in starts {
            if t < at[r] {
                at[r] = t;
                heap.push((key(t), r));
            }
        }
        while let Some((_, r)) = heap.pop() {
            if std::mem::replace(&mut seen[r], true) {
                continue;
            }
            if done(r, at[r]) {
                break;
            }
            for &q in &self.next[r] {
                let t = at[r] + time[q];
                if t < at[q] && !seen[q] {
                    (at[q], from[q]) = (t, r as u32);
                    heap.push((key(t), q));
                }
            }
        }
        (at, from)
    }
}

impl std::fmt::Debug for Kept {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Kept")
    }
}

/// The way that ends with run `r`, back to where [`Rail::spread`] began.
pub(crate) fn back(from: &[u32], r: Run) -> Vec<(PieceId, bool)> {
    let mut way = vec![piece_of(r)];
    let mut r = r;
    while from[r] != u32::MAX {
        r = from[r] as usize;
        way.push(piece_of(r));
    }
    way.reverse();
    way
}

type Way = Vec<(PieceId, bool)>;

impl Network {
    /// What the way-finding knows of this track.
    pub fn rail(&self) -> Arc<Rail> {
        let stamp = Rail::stamp(self);
        let mut kept = self.rail.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        match &*kept {
            Some(r) if r.stamp == stamp => r.clone(),
            _ => kept.insert(Arc::new(Rail::new(self, stamp))).clone(),
        }
    }

    /// How much of run `r` lies past the stop point of station `s`.
    pub fn past_stop(&self, s: usize, r: Run) -> f32 {
        let (p, fwd) = piece_of(r);
        let at = (self.stop_arc(s, p) / self.pieces[p].curve.length.max(1.0)).clamp(0.0, 1.0);
        if fwd { 1.0 - at } else { at }
    }

    /// The quickest way from `starts` to one of `goals`, by the time the track takes.
    pub fn quickest(&self, starts: &[(PieceId, bool)], goals: &[PieceId]) -> Option<Way> {
        let rail = self.rail();
        let first: Vec<_> = starts.iter().map(|&s| (run_of(s), 0.0)).collect();
        let mut goal = None;
        let (_, from) = rail.spread(&first, |r, _| {
            let hit = goals.contains(&(r / 2)) && !first.iter().any(|f| f.0 == r);
            if hit {
                goal = Some(r);
            }
            hit
        });
        goal.map(|r| back(&from, r))
    }

    /// The ways through `stops` in turn from one of the platforms `at` of station `s0`: of all the
    /// platforms there are at each, those that make the whole quickest. Tracks in `busy` do not
    /// count at the first of the stops.
    pub fn quickest_round(&self, s0: usize, at: &[PieceId], stops: &[usize], busy: &[PieceId]) -> Option<Vec<Way>> {
        // the time a train takes for turning round
        const TURN: f32 = 4.0;
        let rail = self.rail();
        // platforms of the stop before, each with the time it is reached
        let mut here: Vec<(PieceId, f32)> = at.iter().map(|&p| (p, 0.0)).collect();
        let mut station = s0;
        // per stop: its platforms, each with the way there and the platform that begins on
        let mut legs: Vec<Vec<(PieceId, Way)>> = Vec::new();
        for (k, &s) in stops.iter().enumerate() {
            let tracks: Vec<PieceId> = self.station_tracks(s).into_iter().filter(|t| k > 0 || !busy.contains(t)).collect();
            let mut there: Vec<(PieceId, f32, Way)> = Vec::new();
            // a track that both have on their lists is ridden along
            let stays: Vec<_> = here.iter().copied().filter(|h| self.station_tracks(s).contains(&h.0)).collect();
            for &(p, t) in stays.iter().filter(|h| tracks.contains(&h.0)) {
                let fwd = self.stop_arc(s, p) > self.stop_arc(station, p);
                let r = run_of((p, fwd));
                there.push((p, t + rail.time[r] * (self.past_stop(station, r) - self.past_stop(s, r)).abs(), vec![(p, fwd)]));
            }
            let starts: Vec<(Run, f32)> = here
                .iter()
                .filter(|h| !stays.iter().any(|x| x.0 == h.0))
                .flat_map(|&(p, t)| [false, true].map(|fwd| run_of((p, fwd))).map(|r| (r, t + rail.time[r] * self.past_stop(station, r))))
                .collect();
            if !starts.is_empty() {
                let mut left = 2 * tracks.len();
                let (time, from) = rail.spread(&starts, |r, _| {
                    left -= usize::from(tracks.contains(&(r / 2)));
                    left == 0
                });
                for &p in &tracks {
                    let best = [false, true]
                        .map(|fwd| run_of((p, fwd)))
                        .into_iter()
                        .filter(|&r| time[r].is_finite() && from[r] != u32::MAX)
                        .map(|r| (r, time[r] - rail.time[r] * self.past_stop(s, r)))
                        .min_by(|a, b| a.1.total_cmp(&b.1));
                    if let Some((r, t)) = best
                        && there.iter().find(|x| x.0 == p).is_none_or(|x| t < x.1)
                    {
                        there.retain(|x| x.0 != p);
                        there.push((p, t, back(&from, r)));
                    }
                }
            }
            if there.is_empty() {
                return None;
            }
            // (turning costs a little: of two equal ways the one straight on)
            here = there.iter().map(|x| (x.0, x.1 + TURN)).collect();
            legs.push(there.into_iter().map(|x| (x.0, x.2)).collect());
            station = s;
        }
        // back from the quickest end
        let mut p = here.iter().min_by(|a, b| a.1.total_cmp(&b.1))?.0;
        let mut ways = Vec::new();
        for leg in legs.into_iter().rev() {
            let (_, way) = leg.into_iter().find(|x| x.0 == p)?;
            p = way[0].0;
            ways.push(way);
        }
        ways.reverse();
        Some(ways)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::Game;
    use crate::world::{World, install_dir};

    /// Steps a train takes for the ways of a round, from stop point to stop point.
    fn takes(net: &Network, stops: &[usize], ways: &[Way]) -> f32 {
        let rail = net.rail();
        let mut sum = 0.0;
        for (k, way) in ways.iter().enumerate() {
            let runs: Vec<Run> = way.iter().map(|&w| run_of(w)).collect();
            sum += runs.iter().map(|&r| rail.time[r]).sum::<f32>();
            sum -= rail.time[runs[0]] * (1.0 - net.past_stop(stops[k], runs[0]));
            sum -= rail.time[runs[runs.len() - 1]] * net.past_stop(stops[k + 1], runs[runs.len() - 1]);
        }
        sum
    }

    /// No choice of platforms makes a round quicker than the one that is found, on the track the
    /// rivals lay in some years.
    #[test]
    #[ignore = "needs the original game"]
    fn a_round_takes_the_best_platform_of_every_stop() {
        let install = install_dir();
        if !install.exists() {
            return;
        }
        let mut g = Game::new(World::load_us_east(&install).unwrap());
        g.add_ai(3);
        g.rng = 7;
        g.start_cities(None);
        for _ in 0..12_000 {
            g.step();
        }
        let net = &g.net;
        let mut seen = 0;
        for a in 0..net.stations.len() {
            for b in 0..net.stations.len() {
                let owner = net.stations[a].owner;
                let c = (0..net.stations.len()).filter(|&c| c != b && net.stations[c].owner == owner).nth((a + b) % 3);
                let Some(c) = c.filter(|_| a != b && net.stations[b].owner == owner) else { continue };
                let from = net.station_tracks(a)[0];
                let Some(ways) = net.quickest_round(a, &[from], &[b, c], &[]) else { continue };
                assert!(ways[0][0].0 == from && ways[1][0].0 == ways[0].last().unwrap().0, "{ways:?}");
                let found = takes(net, &[a, b, c], &ways);
                for p in net.station_tracks(b) {
                    for q in net.station_tracks(c) {
                        let by = |x: PieceId, y: PieceId| net.quickest(&[(x, false), (x, true)], &[y]);
                        let (Some(one), Some(two)) = (by(from, p), by(p, q)) else { continue };
                        seen += 1;
                        assert!(found < takes(net, &[a, b, c], &[one, two]) + 1.0, "{a} {b} {c} by {p} and {q}: {ways:?}");
                    }
                }
            }
        }
        assert!(seen > 20, "{seen}");
    }
}
