//! Passengers on the platforms: as many wait as the town has for the
//! trains, each at a place the building keeps for them. Some walk to a car that is being filled
//! and one comes out of every car that is emptied.
use crate::actors::{Act, Actor, Body};
use crate::assets::Assets;
use crate::cues::BEFORE;
use crate::frustum::Frustum;
use crate::meshes::Drawn;
use crate::render_model::ModelCache;
use macroquad::prelude::*;
use std::rc::Rc;

/// Animations and EventCodes of the passengers in RRT_Goods.xml: Idle1, Idle2, Fidget1..5, Walk, Run.
const MODELS: [&str; 4] = ["passenger.kfm", "passenger_man_B.kfm", "passenger_woman_A.kfm", "passenger_woman_B.kfm"];
const EVENTS: [i32; 9] = [0, 6, 2, 3, 7, 10, 12, 1, 8];
const FIDGETS: usize = 2;
const WALK: usize = 7;
const RUN: usize = 8;

/// How far a walker gets in a second (2 units a frame, at 60 of them).
const PACE: f32 = 120.0;

/// Models of all kinds of passengers.
pub type Looks = Vec<Rc<Body>>;

pub fn looks(assets: &Assets) -> Looks {
    MODELS.iter().filter_map(|k| Body::load(assets, k, &EVENTS)).map(Rc::new).collect()
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Doing {
    Stands,
    Fidgets,
    Walks,
    /// Has got where they walked to.
    There,
}

struct Person {
    look: Rc<Body>,
    doing: Doing,
    act: Act,
    at: Mat4,
    /// Seconds here, and when to think of something else to do.
    clock: f32,
    bored: f32,
    goal: Vec3,
    /// World ticks a walker still has.
    left: u32,
    actor: Option<Actor>,
}

impl Person {
    /// Someone at a place of `spot`'s, looking more or less to its left.
    fn new(looks: &Looks, spot: Mat4) -> Option<Self> {
        let look = looks.get(rand::gen_range(0, looks.len().max(1)))?.clone();
        let turn = (45 + rand::gen_range(0, 91)) as f32;
        let mut p = Self {
            look,
            doing: Doing::Stands,
            act: (0, BEFORE),
            at: spot * Mat4::from_rotation_z(-turn.to_radians()),
            clock: 0.0,
            bored: 0.0,
            goal: Vec3::ZERO,
            left: 0,
            actor: None,
        };
        p.stand();
        Some(p)
    }

    fn stand(&mut self) {
        self.act = (rand::gen_range(0, 2), BEFORE);
        self.wait();
    }

    fn wait(&mut self) {
        self.bored = self.clock + (20 + rand::gen_range(0, 21)) as f32 * 0.1;
    }

    fn off(&self) -> bool {
        matches!(self.doing, Doing::Walks | Doing::There)
    }

    /// Set off for `goal`, one in four of them in a hurry.
    fn go(&mut self, goal: Vec3) {
        let here = self.at.w_axis.truncate();
        let to = (goal - here).truncate().normalize_or_zero();
        // (the game's own idea of the angle; exact only along the axes)
        let turn = (1.0 + to.y) * 90.0;
        let turn = if to.x > 0.0 { 360.0 - turn } else { turn };
        self.at = Mat4::from_translation(here) * Mat4::from_rotation_z(-turn.to_radians());
        self.left = if rand::gen_range(0, 100) < 25 { 3 } else { 2 };
        self.act = (if self.left == 3 { RUN } else { WALK }, BEFORE);
        (self.goal, self.doing) = (goal, Doing::Walks);
    }

    fn live(&mut self, dt: f32) {
        self.clock += dt;
        self.act.1 += dt;
        match self.doing {
            Doing::Stands if self.clock >= self.bored => {
                if rand::gen_range(0, 100) < 25 {
                    (self.doing, self.act) = (Doing::Fidgets, (FIDGETS + rand::gen_range(0, 5), BEFORE));
                } else {
                    self.wait();
                }
            }
            Doing::Fidgets if self.act.1 >= self.look.lasts(self.act.0) => {
                self.doing = Doing::Stands;
                self.stand();
            }
            Doing::Walks => {
                let here = self.at.w_axis.truncate();
                let way = (self.goal - here).truncate();
                let step = dt * PACE * if self.act.0 == RUN { 2.0 } else { 1.0 };
                if step < way.length() {
                    self.at.w_axis += (way.normalize() * step).extend(0.0).extend(0.0);
                } else {
                    self.at.w_axis = self.goal.extend(1.0);
                    self.doing = Doing::There;
                    self.stand();
                }
            }
            _ => {}
        }
    }

    /// A world tick: false when a walker is to be gone.
    fn stays(&mut self) -> bool {
        if self.off() {
            if self.left == 0 {
                return false;
            }
            self.left -= 1;
        }
        true
    }
}

/// Everybody at one station.
#[derive(Default)]
pub struct Crowd {
    waiting: Vec<Person>,
    came: Vec<Person>,
}

impl Crowd {
    /// A world tick; `n` people should be waiting, the first of them at the first of `spots`. Nobody new comes while some are on their way to a car.
    pub fn tick(&mut self, looks: &Looks, n: usize, spots: &[Mat4]) {
        self.waiting.retain_mut(Person::stays);
        self.came.retain_mut(Person::stays);
        if self.waiting.iter().any(Person::off) {
            return;
        }
        self.waiting.truncate(n);
        while self.waiting.len() < n.min(spots.len()) {
            let Some(p) = Person::new(looks, spots[self.waiting.len()]) else { return };
            self.waiting.push(p);
        }
    }

    /// The last `n` of those who wait get into the car at `car`.
    pub fn board(&mut self, n: usize, car: Vec3) {
        self.waiting.iter_mut().rev().take(n).for_each(|p| p.go(car));
    }

    /// Someone gets out of the car at `car` and makes for one of `spots`.
    pub fn leave(&mut self, looks: &Looks, car: Vec3, spots: &[Mat4]) {
        if let Some(to) = spots.get(rand::gen_range(0, spots.len().max(1)))
            && let Some(mut p) = Person::new(looks, Mat4::from_translation(car))
        {
            p.go(to.w_axis.truncate());
            self.came.push(p);
        }
    }

    /// Go on by `dt` seconds, seen in `view`; None: too far to be seen.
    pub fn live(&mut self, cache: &mut ModelCache, assets: &Assets, dt: f32, view: Option<&Frustum>) {
        for p in self.waiting.iter_mut().chain(&mut self.came) {
            p.live(dt);
            let Some(view) = view else {
                p.actor = None;
                continue;
            };
            let (look, at) = (&p.look, p.at);
            let a = p.actor.get_or_insert_with(|| Actor::new(cache, assets, look.clone(), at));
            a.root = at;
            a.pose(&[p.act], view);
        }
    }

    pub fn drawn(&self) -> impl Iterator<Item = Drawn<'_>> {
        self.waiting.iter().chain(&self.came).filter_map(|p| p.actor.as_ref()?.drawn())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn looks() -> Option<Looks> {
        let install = crate::world::install_dir();
        install.exists().then(|| super::looks(&Assets::open(&install).unwrap()))
    }

    #[test]
    #[ignore = "needs the original game"]
    fn as_many_wait_as_the_town_has() {
        let Some(looks) = looks() else { return };
        assert_eq!(looks.len(), 4);
        // each has every animation, and those that end take some time
        assert!(looks.iter().all(|l| (0..EVENTS.len()).all(|k| l.lasts(k) > 0.5)));
        let spots: Vec<Mat4> = (0..6).map(|k| Mat4::from_translation(vec3(80.0, 30.0 * k as f32, 25.0))).collect();
        let mut c = Crowd::default();
        c.tick(&looks, 4, &spots);
        assert_eq!(c.waiting.len(), 4);
        // they look towards the track, to the left of the building
        for p in &c.waiting {
            let front = p.at.transform_vector3(vec3(0.0, -1.0, 0.0));
            assert!(front.x < -0.7, "{front}");
        }
        for _ in 0..600 {
            c.waiting.iter_mut().for_each(|p| p.live(0.05));
        }
        assert!(c.waiting.iter().all(|p| matches!(p.doing, Doing::Stands | Doing::Fidgets)));
        // two get in: they walk, nobody comes meanwhile, and then the town has two left
        let car = vec3(0.0, 60.0, 10.0);
        c.board(2, car);
        let far = |c: &Crowd| c.waiting.last().unwrap().at.w_axis.truncate().truncate().distance(car.truncate());
        let before = far(&c);
        c.tick(&looks, 5, &spots);
        assert_eq!(c.waiting.len(), 4);
        c.waiting.iter_mut().for_each(|p| p.live(0.25));
        assert!(far(&c) < before - 25.0);
        for _ in 0..4 {
            c.tick(&looks, 2, &spots);
        }
        assert_eq!(c.waiting.len(), 2);
        // one gets out, walks to a place on the platform and is gone
        c.leave(&looks, car, &spots);
        assert_eq!(c.came.len(), 1);
        c.came.iter_mut().for_each(|p| p.live(5.0));
        assert_eq!(c.came[0].doing, Doing::There);
        assert!((c.came[0].at.w_axis.z - 25.0).abs() < 1e-3);
        for _ in 0..4 {
            c.tick(&looks, 2, &spots);
        }
        assert!(c.came.is_empty() && c.waiting.len() == 2);
    }
}
