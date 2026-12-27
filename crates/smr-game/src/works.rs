//! Factories, mines and farms as they stand on the map: each has the look of its level, is built up or falls apart on the way to
//! another (szGrowKFM, BuildDecay), and moves and smokes with its KFM's animations.
use crate::actors::{Act, Actor, Body};
use crate::assets::Assets;
use crate::cues::{BEFORE, Played};
use crate::frustum::{Frustum, Solid};
use crate::fx::Effects;
use crate::game::Game;
use crate::industries::Industry;
use crate::meshes::Drawn;
use crate::render_model::ModelCache;
use crate::world::World;
use macroquad::prelude::*;
use std::collections::HashMap;
use std::rc::Rc;

/// EventCodes of RRT_Industries.xml: the look of each level, going down to the first and second,
/// at work (one of them at a time), extra actions, and going up to the second and third.
const EVENTS: [i32; 13] = [111, 211, 311, 21, 32, 121, 221, 321, 501, 502, 503, 12, 23];
const DECAY: usize = 3;
/// Working and extra: the first of each and how many.
const SIDE: [(usize, usize); 2] = [(5, 3), (8, 3)];
const GROW: usize = 11;

struct Kind {
    main: Rc<Body>,
    /// The model shown while it goes up a level.
    grow: Option<Rc<Body>>,
    /// All of the main model, whatever of it is seen.
    solid: Solid,
}

impl Kind {
    fn load(assets: &Assets, main: &str, grow: Option<&str>) -> Option<Self> {
        let load = |kfm: &str| {
            let mut body = Body::load(assets, kfm, &EVENTS)?;
            // these play once whatever their files say
            let side = SIDE.into_iter().flat_map(|(first, n)| first..first + n);
            side.for_each(|k| body.acts[k].iter_mut().for_each(|a| a.cycle = 2));
            Some(Rc::new(body))
        };
        let main = load(main)?;
        let solid = Solid::new(main.model.plain_points(&[]).into_iter().map(Vec3::from).collect());
        Some(Self { main, grow: grow.and_then(load), solid })
    }
}

/// What one industry is doing: each layer's animation and the seconds into it.
#[derive(Clone, Debug, PartialEq)]
struct Work {
    level: usize,
    act: Act,
    side: [Option<Act>; 2],
}

impl Work {
    fn new(level: usize, body: &Body) -> Self {
        // it is first seen somewhere in the middle of its work
        let side = SIDE.map(|(first, n)| {
            let has = (first..first + n).filter(|&k| body.acts[k].is_some()).count();
            (has > 0).then(|| {
                let k = first + rand::gen_range(0, has);
                (k, rand::gen_range(0.0, body.lasts(k)))
            })
        });
        Self { level, act: (level, BEFORE), side }
    }

    fn grows(&self) -> bool {
        self.act.0 >= GROW
    }

    /// Go on by `dt` seconds at `level`. Tells what plays, and whether it has another look now.
    fn tick(&mut self, level: usize, kind: &Kind, dt: f32) -> (Vec<Played>, bool) {
        let mut changed = false;
        let settled = self.act.0 < DECAY;
        let over = {
            let body = if self.grows() { kind.grow.as_ref() } else { Some(&kind.main) };
            self.act.1 >= body.map_or(0.0, |b| b.lasts(self.act.0))
        };
        if settled && level != self.level {
            // a level at a time (up, down)
            let up = level > self.level;
            self.act = (if up { GROW + self.level } else { DECAY + self.level - 1 }, BEFORE);
            self.level = if up { self.level + 1 } else { self.level - 1 };
            changed = true;
        } else if !settled && over {
            self.act = (self.level, BEFORE);
            changed = true;
        }
        for (k, side) in self.side.iter_mut().enumerate() {
            if let Some((act, at)) = side
                && *at >= kind.main.lasts(*act)
            {
                let (first, n) = SIDE[k];
                let has = (first..first + n).filter(|&k| kind.main.acts[k].is_some()).count();
                *side = Some((first + rand::gen_range(0, has), BEFORE));
            }
        }
        let layers = std::iter::once(&mut self.act).chain(self.side.iter_mut().flatten());
        let mut out: Vec<Played> = layers.map(|(act, at)| Played::on(*act, at, dt)).collect();
        if self.grows() {
            // the model it grows with has no more
            out.truncate(1);
        }
        (out, changed)
    }
}

#[derive(Default)]
pub struct Works {
    kinds: HashMap<usize, Option<Kind>>,
    /// Per industry; None of one that its city has not laid out yet.
    works: Vec<Option<Work>>,
    /// The model of each on the map, and whether that is its growing one.
    actors: Vec<Option<(bool, Actor)>>,
    /// Goes up whenever what stands there changes its shape for good.
    pub version: usize,
}

impl Works {
    /// Forget it all (another game was loaded).
    pub fn clear(&mut self) {
        *self = Self { kinds: std::mem::take(&mut self.kinds), version: self.version + 1, ..Default::default() };
    }

    fn kind(&mut self, assets: &Assets, game: &Game, ty: usize) -> Option<&Kind> {
        let load = || {
            let t = &game.world.industry_types[ty];
            Kind::load(assets, &t.kfm, t.grow.as_deref())
        };
        self.kinds.entry(ty).or_insert_with(load).as_ref()
    }

    /// They stand in a new game: those of a kind are at work one after another, spread over the
    /// length of their animation, give or take 0.3 s.
    pub fn begin(&mut self, assets: &Assets, game: &Game) {
        let all = &game.world.industries;
        self.works.resize(all.len(), None);
        for (i, ind) in all.iter().enumerate() {
            let alike = |some: &[Industry]| some.iter().filter(|o| o.ty == ind.ty).count() as f32;
            let part = alike(&all[..i]) / alike(all);
            let Some(kind) = self.kind(assets, game, ind.ty) else { continue };
            let mut work = Work::new((ind.level as usize).min(2), &kind.main);
            for (act, at) in work.side.iter_mut().flatten() {
                *at = part * kind.main.lasts(*act) + rand::gen_range(-0.3, 0.3);
            }
            self.works[i] = Some(work);
        }
    }

    fn stand(world: &World, ind: &Industry) -> Option<Mat4> {
        let (p, yaw) = ind.stands()?;
        // fisheries stand on the water
        let z = crate::structures::surface(world, p).0;
        Some(
            Mat4::from_translation(vec3(p[0], p[1], z))
                * Mat4::from_rotation_z(yaw)
                * Mat4::from_scale(Vec3::splat(world.industry_types[ind.ty].scale)),
        )
    }

    /// Go on by `dt` seconds, seen in `view`: levels, movement and smoke.
    pub fn update(&mut self, cache: &mut ModelCache, assets: &Assets, game: &Game, fx: &mut Effects, view: Mat4, dt: f32) {
        let sees = Frustum::new(view);
        self.works.resize(game.world.industries.len(), None);
        self.actors.resize_with(game.world.industries.len(), || None);
        for (i, ind) in game.world.industries.iter().enumerate() {
            let Some(root) = Self::stand(&game.world, ind) else {
                (self.works[i], self.actors[i]) = (None, None);
                continue;
            };
            let level = (ind.level as usize).min(2);
            if self.kind(assets, game, ind.ty).is_none() {
                continue;
            }
            let Some(Some(kind)) = self.kinds.get(&ind.ty) else { continue };
            let work = self.works[i].get_or_insert_with(|| Work::new(level, &kind.main));
            let (played, changed) = work.tick(level, kind, dt);
            if changed {
                self.version += 1;
            }
            let body = if work.grows() { kind.grow.as_ref().unwrap_or(&kind.main) } else { &kind.main };
            let actor = self.actors[i].take().filter(|(grows, _)| *grows == work.grows());
            if actor.as_ref().is_none_or(|(_, a)| a.root != root) {
                self.version += 1;
            }
            let (_, actor) = self.actors[i].insert(actor.unwrap_or_else(|| (work.grows(), Actor::new(cache, assets, body.clone(), root))));
            actor.root = root;
            actor.play(fx, &played, Some(&game.world), &sees, dt);
        }
    }

    /// The first industry on the ray from `o` along `d`, by the box of its main model, and how many times `d` away it is.
    pub fn under_ray(&self, world: &World, o: Vec3, d: Vec3) -> Option<(usize, f32)> {
        self.actors.iter().zip(&world.industries).enumerate().find_map(|(i, (a, ind))| {
            let kind = self.kinds.get(&ind.ty)?.as_ref()?;
            Some((i, kind.solid.met(a.as_ref()?.1.root, o, d)?))
        })
    }

    /// `chosen`: the industry lit up.
    pub fn drawn(&self, chosen: Option<usize>) -> impl Iterator<Item = Drawn<'_>> {
        self.actors.iter().enumerate().filter_map(move |(k, a)| a.as_ref()?.1.shown(chosen == Some(k)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Those of a kind begin a new game one after another.
    #[test]
    #[ignore = "needs the original game"]
    fn a_kind_works_in_turn() {
        let install = crate::world::install_dir();
        if !install.exists() {
            return;
        }
        let game = Game::new(World::load_us_east(&install).unwrap());
        let mut works = Works::default();
        works.begin(&Assets::open(&install).unwrap(), &game);
        let all = &game.world.industries;
        let mut several = 0;
        for (i, ind) in all.iter().enumerate() {
            let (Some(work), Some(Some(kind))) = (&works.works[i], works.kinds.get(&ind.ty)) else { continue };
            let count = |some: &[Industry]| some.iter().filter(|o| o.ty == ind.ty).count() as f32;
            several += usize::from(count(all) > 1.0);
            for (act, at) in work.side.iter().flatten() {
                let due = kind.main.lasts(*act) * count(&all[..i]) / count(all);
                assert!((at - due).abs() < 0.301, "{at} {due}");
            }
        }
        assert!(several > 3, "{several}");
    }

    /// Every industry has the look of its size, gets the next one after being built up and falls
    /// back after decay.
    #[test]
    #[ignore = "needs the original game"]
    fn industries_look_their_size() {
        let install = crate::world::install_dir();
        if !install.exists() {
            return;
        }
        let assets = Assets::open(&install).unwrap();
        // (not a scenario of its own list: all the common types)
        let types = crate::industries::load_types(&install, &install.join("Assets/XML/RRT_Industries.xml"), true).unwrap();
        let mut n = 0;
        for t in &types {
            // (the fort is a type without files)
            let Some(kind) = Kind::load(&assets, &t.kfm, t.grow.as_deref()) else { continue };
            n += 1;
            assert!((0..5).all(|k| kind.main.acts[k].is_some()), "{}", t.name);
            let grow = kind.grow.as_ref().unwrap_or_else(|| panic!("{} has nothing to grow with", t.name));
            assert!(grow.lasts(GROW) > 0.5 && grow.lasts(GROW + 1) > 0.5, "{}", t.name);
            let mut w = Work::new(0, &kind.main);
            let mut reach = |level: usize| {
                let mut acts = vec![w.act.0];
                for _ in 0..3000 {
                    w.tick(level, &kind, 0.05);
                    if acts.last() != Some(&w.act.0) {
                        acts.push(w.act.0);
                    }
                }
                acts
            };
            assert_eq!(reach(0), [0]);
            assert_eq!(reach(2), [0, GROW, 1, GROW + 1, 2], "{}", t.name);
            assert_eq!(reach(0), [2, DECAY + 1, 1, DECAY, 0], "{}", t.name);
        }
        assert!(n > 25, "{n}");
        // a lumber mill starts without its second and third building
        let mill = Body::load(&assets, "Lumbermill.kfm", &EVENTS).unwrap();
        let shown = |k: usize| {
            mill.model.parts.iter().filter(|p| mill.acts[k].as_ref().unwrap().solid(&mill.model, p, 0.1).unwrap_or(1.0) > 0.5).count()
        };
        assert_eq!([shown(0) + 2, shown(1) + 2], [shown(1), shown(2)]);
    }
}
