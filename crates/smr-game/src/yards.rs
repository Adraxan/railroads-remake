//! Yards of the rural industries: one pile, herd or derrick
//! for every whole carload in stock. The first empty one fills when a carload is made, the first
//! full one empties when one is taken away, each with its own animation. Animals,
//! hay, vines and stumps stand on the ground each by itself.
use crate::actors::{Act, Actor, Body};
use crate::assets::Assets;
use crate::cues::{BEFORE, Played};
use crate::frustum::Frustum;
use crate::fx::Effects;
use crate::game::Game;
use crate::industries::SITE_SCALE;
use crate::meshes::Drawn;
use crate::render_model::ModelCache;
use macroquad::prelude::*;
use std::collections::HashMap;
use std::rc::Rc;

/// EventCodes of a yard's model. (A sheep farm's has more, for nitrates, which the original never plays.)
const EVENTS: [i32; 4] = [101, 201, 301, 401];
const EMPTY: usize = 0;
const FILLING: usize = 1;
const FULL: usize = 2;
const EMPTYING: usize = 3;

struct Thing {
    act: Act,
    actor: Option<Actor>,
}

impl Thing {
    fn new(act: usize) -> Self {
        Self { act: (act, BEFORE), actor: None }
    }

    fn full(&self) -> bool {
        matches!(self.act.0, FILLING | FULL)
    }

    /// Go on by `dt` seconds; it fills in `filling`. Emptied it stays as that left it.
    fn tick(&mut self, dt: f32, filling: f32) -> Played {
        if self.act.0 == FILLING && self.act.1 > filling {
            self.act = (FULL, BEFORE);
        }
        Played::on(self.act.0, &mut self.act.1, dt)
    }
}

#[derive(Default)]
pub struct Yards {
    kinds: HashMap<usize, Option<Rc<Body>>>,
    /// Per industry.
    things: Vec<Vec<Thing>>,
    /// Goes up whenever one in view moves or changes its shape for good.
    pub version: usize,
}

/// Fill or empty things until `n` of them are full: always the first that can.
fn follow(things: &mut [Thing], n: usize) {
    let full = things.iter().filter(|t| t.full()).count();
    for t in things.iter_mut().filter(|t| t.full() == (full > n)).take(full.abs_diff(n)) {
        t.act = (if t.full() { EMPTYING } else { FILLING }, BEFORE);
    }
}

impl Yards {
    /// Forget it all (another game was loaded).
    pub fn clear(&mut self) {
        *self = Self { kinds: std::mem::take(&mut self.kinds), version: self.version + 1, ..Default::default() };
    }

    /// Go on by `dt` seconds with the stocks of the industries and the places of their things, seen
    /// in `view`.
    pub fn update(&mut self, cache: &mut ModelCache, assets: &Assets, game: &Game, fx: &mut Effects, view: Mat4, dt: f32) {
        let sees = Frustum::new(view);
        let world = &game.world;
        self.things.resize_with(world.industries.len(), Vec::new);
        for (i, ind) in world.industries.iter().enumerate().filter(|(_, i)| !i.site.is_empty()) {
            let Some(pr) = game.producers.get(world.cities.len() + i) else { continue };
            let kind = self
                .kinds
                .entry(ind.ty)
                .or_insert_with(|| Body::load(assets, world.industry_types[ind.ty].secondary.as_deref()?, &EVENTS).map(Rc::new));
            let Some(body) = kind else { continue };
            let things = &mut self.things[i];
            let n = (pr.recipes.iter().map(|r| r.stock_out).sum::<f32>() as usize).min(ind.site.len());
            // in a new game the first stock is seen to come; a loaded one is as it was left
            let left = if things.is_empty() && game.ticks > 0 { n } else { 0 };
            things.truncate(ind.site.len());
            things.extend((things.len()..ind.site.len()).map(|k| Thing::new(if k < left { FULL } else { EMPTY })));
            follow(things, n);
            for (t, e) in things.iter_mut().zip(&ind.site) {
                let was = t.act.0;
                let played = t.tick(dt, body.lasts(FILLING));
                let z = crate::structures::surface(world, e.pos).0;
                let root = Mat4::from_translation(vec3(e.pos[0], e.pos[1], z))
                    * Mat4::from_rotation_z(e.yaw)
                    * Mat4::from_scale(Vec3::splat(SITE_SCALE));
                let actor = t.actor.get_or_insert_with(|| Actor::new(cache, assets, body.clone(), root));
                let changed = actor.root != root || t.act.0 != was;
                actor.root = root;
                if changed && actor.seen(&sees) {
                    self.version += 1;
                }
                actor.play(fx, &[played], Some(world), &sees, dt);
            }
        }
    }

    pub fn drawn(&self) -> impl Iterator<Item = Drawn<'_>> {
        self.things.iter().flatten().filter_map(|t| t.actor.as_ref()?.drawn())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pile_for_every_carload() {
        let mut p: Vec<Thing> = (0..4).map(|_| Thing::new(EMPTY)).collect();
        let acts = |p: &[Thing]| p.iter().map(|p| p.act.0).collect::<Vec<_>>();
        follow(&mut p, 2);
        assert_eq!(acts(&p), [FILLING, FILLING, EMPTY, EMPTY]);
        for t in &mut p {
            t.tick(3.0, 2.0);
        }
        assert_eq!(p[0].tick(0.5, 2.0), Played { file: FULL, from: BEFORE, to: 0.5 + BEFORE, pace: 1.0 });
        assert_eq!(acts(&p), [FULL, FILLING, EMPTY, EMPTY]);
        // the first full one goes, and the first free place fills again
        follow(&mut p, 1);
        assert_eq!(acts(&p), [EMPTYING, FILLING, EMPTY, EMPTY]);
        p[0].tick(9.0, 2.0);
        assert_eq!(acts(&p)[0], EMPTYING, "it stays as that left it");
        follow(&mut p, 3);
        assert_eq!(acts(&p), [FILLING, FILLING, FILLING, EMPTY]);
        assert_eq!([p[0].act.1, p[1].act.1], [BEFORE, 3.0 + BEFORE]);
    }

    #[test]
    #[ignore = "needs the original game"]
    fn yard_models_show_their_stock() {
        let install = crate::world::install_dir();
        if !install.exists() {
            return;
        }
        let a = Assets::open(&install).unwrap();
        let types = crate::industries::load_types(&install, &install.join("Assets/XML/RRT_Industries.xml"), true).unwrap();
        let yards: Vec<&str> = types.iter().filter_map(|t| t.secondary.as_deref()).collect();
        assert!(yards.len() > 8, "{yards:?}");
        for y in yards {
            let b = Body::load(&a, y, &EVENTS).unwrap();
            assert!((0..4).all(|k| b.lasts(k) > 0.0), "{y}");
        }
        let coal = Body::load(&a, "coal_pile.kfm", &EVENTS).unwrap();
        let top = |act: usize| {
            let model = &coal.model;
            let mut locals = model.rest_locals();
            coal.acts[act].as_ref().unwrap().sample(model, 0.0, &mut locals);
            model.pose(&locals).iter().flat_map(|p| p.0.iter().map(|v| v[2])).fold(f32::MIN, f32::max)
        };
        assert!(top(FULL) > top(EMPTY) + 30.0, "a pile of coal rises from the ground");
        let cow = Body::load(&a, "cow.kfm", &EVENTS).unwrap();
        let cows = |act, t| cow.pose(&[(act, t)]).0.iter().map(|p| p.solid).fold(1.0, f32::min);
        assert_eq!((cows(EMPTY, 0.0), cows(FULL, 0.0), cows(EMPTYING, 99.0)), (0.0, 1.0, 0.0), "the herd is only there with stock");
    }

    /// Hay and cows stand on the ground each at its own height, and the hay lies along the slope.
    #[test]
    #[ignore = "needs the original game"]
    fn a_herd_stands_on_a_slope() {
        let install = crate::world::install_dir();
        if !install.exists() {
            return;
        }
        let a = Assets::open(&install).unwrap();
        let mut world = crate::world::World::load_us_east(&install).unwrap();
        // ground that rises by a quarter to the east
        for (i, h) in world.heights.iter_mut().enumerate() {
            *h = (i % crate::world::GRID) as f32 * 16.0;
        }
        world.water.iter_mut().for_each(|w| *w = 0);
        let cow = Body::load(&a, "cow.kfm", &EVENTS).unwrap();
        let model = &cow.model;
        let at = [300.0, 200.0];
        let z = world.surface_at(at).0;
        let root = Mat4::from_translation(vec3(at[0], at[1], z)) * Mat4::from_rotation_z(0.7) * Mat4::from_scale(Vec3::splat(SITE_SCALE));
        let marked: Vec<usize> = (0..model.nodes.len()).filter(|&n| model.nodes[n].ground.is_some()).collect();
        assert!(marked.len() >= 4, "{marked:?}");
        let places = model.settled(root, &world);
        for n in marked {
            let p = places[n].w_axis;
            assert!((p.z - world.surface_at([p.x, p.y]).0).abs() < 0.1, "{} at {p}", model.nodes[n].name);
        }
    }
}
