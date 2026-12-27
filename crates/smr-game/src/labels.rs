//! What the map says about its places: the names of the cities, what the place pointed at gives
//! and takes, and the pointers to those it trades with.

use crate::project;
use crate::toolui::city;
use crate::ui::{self, Face, UiTex, said, say};
use macroquad::prelude::*;
use smr_game::game::{Deal, Game, Partner};
use smr_game::players::{grouped, kilometers, meters};
use smr_game::producers::Owner;

/// A line of icons: their 32 px stand on the line of the 22 px figures.
const ICONS: f32 = 38.0;
/// A place's name in 22 px, everything else in 12.
const NAME: f32 = 24.0;
const LINE: f32 = 12.0;
/// How many pointers may stand at the edge of the screen, the place itself among them.
const AT_EDGE: usize = 4;
/// A pointer: its icon with room for an arrow on every side.
const ICON: f32 = 64.0;
const ROOM: f32 = 20.0;
const POINTER: f32 = ICON + 2.0 * ROOM;
/// How long a place is pointed at before the pointers show, in seconds.
pub const PATIENCE: f64 = 1.5;

/// The camera as the pointers need it.
pub struct Eye<'a> {
    pub matrix: &'a Mat4,
    pub at: Vec3,
    pub ahead: Vec3,
}

impl Eye<'_> {
    /// `p` on the screen, if it is there.
    fn sees(&self, p: Vec3) -> Option<Vec2> {
        project(self.matrix, p).filter(|s| s.x >= 0.0 && s.y >= 0.0 && s.x <= screen_width() && s.y <= screen_height())
    }
}

/// How high the place lies, or how much higher than the one chosen before.
fn altitude(game: &Game, p: usize, chosen: Option<usize>) -> String {
    let z = |p: usize| game.seen_at(p)[2] as i64;
    let size = |d: i64| if game.metric { format!("{} meters", grouped(meters(d))) } else { format!("{} ft.", grouped(d)) };
    let Some(o) = chosen.filter(|&o| o != p) else { return format!("Altitude: {}", size(z(p))) };
    let name = &game.producers[o].name;
    match z(p) - z(o) {
        0 => format!("Same altitude as {name}"),
        d if d > 0 => format!("{} uphill from {name}", size(d)),
        d => format!("{} downhill from {name}", size(-d)),
    }
}

/// Pieces of a line of icons.
enum Bit {
    Good(usize),
    Text(String),
}

fn icon(game: &Game, tex: &mut UiTex, good: usize, size: usize) -> Option<Texture2D> {
    tex.get(&format!("icon_{}_{size}.tga", ui::icon_file(&game.world.goods[good].name)?))
}

/// Icons and figures centred on `x`, their line starting at `y`.
fn bits(game: &Game, tex: &mut UiTex, line: &[Bit], x: f32, y: f32, figures: f32) {
    let wide = |b: &Bit| match b {
        Bit::Good(_) => 32.0,
        Bit::Text(t) => said(t, figures, Face::City),
    };
    let mut x = (x - line.iter().map(wide).sum::<f32>() * 0.5).round();
    for b in line {
        match b {
            Bit::Good(g) => {
                if let Some(t) = icon(game, tex, *g, 32) {
                    draw_texture(&t, x, y, WHITE);
                }
            }
            Bit::Text(t) => {
                say(t, x + 1.0, y + 33.0, figures, Face::City, Color::new(0.0, 0.0, 0.0, 0.8));
                say(t, x, y + 32.0, figures, Face::City, WHITE);
            }
        }
        x += wide(b);
    }
}

/// The names of the cities, and all about the place pointed at or chosen.
pub fn names(game: &Game, tex: &mut UiTex, eye: &Eye, pointed: Option<usize>, chosen: Option<usize>) {
    let city_of = |p: usize| match game.producers[p].owner {
        Owner::Industry(i) => game.world.industries[i].city,
        _ => None,
    };
    let offer = game.events.mayor.as_ref();
    for p in 0..game.producers.len() {
        let is_city = matches!(game.producers[p].owner, Owner::City(_));
        if city_of(p).is_some() {
            continue;
        }
        let mine = |q: &usize| *q == p || city_of(*q) == Some(p) && is_city;
        let about = pointed.filter(mine).or(chosen.filter(mine));
        if !is_city && about.is_none() {
            continue;
        }
        let Some(s) = eye.sees(Vec3::from(game.seen_at(p)) + Vec3::Z * 500.0) else { continue };
        // the original sets the top of the label this far down
        let mut y = (s.y * 1.2).round();
        let offer = offer.filter(|m| mine(&m.target));
        let color = if offer.is_some() && about.is_none() { YELLOW } else { WHITE };
        city(&game.producers[p].name, s.x, y + 17.0, 22.0, color);
        y += NAME;
        let Some(about) = about else {
            continue;
        };
        let line = |t: &str, y: &mut f32| {
            city(t, s.x, *y + 9.0, 12.0, WHITE);
            *y += LINE;
        };
        line(&altitude(game, p, chosen), &mut y);
        let trade = Trade::of(game, &game.with_works(p));
        if !trade.gives.is_empty() {
            line("Supply", &mut y);
            let mut row = Vec::new();
            for (k, &(g, n)) in trade.gives.iter().enumerate() {
                if k > 0 {
                    row.push(Bit::Text(" ".into()));
                }
                row.extend([Bit::Good(g), Bit::Text(n.to_string())]);
            }
            bits(game, tex, &row, s.x, y, 22.0);
            y += ICONS;
        }
        let takes = |goods: &[usize]| goods.iter().map(|&g| Bit::Good(g)).collect::<Vec<_>>();
        if !trade.takes.is_empty() {
            line("Demand", &mut y);
            bits(game, tex, &takes(&trade.takes), s.x, y, 22.0);
            y += ICONS;
        }
        // an industry of the city pointed at tells of itself
        let own = (about != p).then(|| Trade::of(game, &[about]));
        let turns = own.as_ref().map_or(&trade.turns, |o| &o.turns);
        let row = match &own {
            Some(o) if o.turns.is_empty() => {
                if !o.takes.is_empty() {
                    line(&format!("{} Demands", game.producers[about].name), &mut y);
                }
                takes(&o.takes)
            }
            _ => {
                if !turns.is_empty() {
                    line(&own.as_ref().map_or("Processes".to_string(), |_| format!("{} Processes", game.producers[about].name)), &mut y);
                }
                let mut row = Vec::new();
                for (k, &(from, to)) in turns.iter().enumerate() {
                    if k > 0 {
                        row.push(Bit::Text(", ".into()));
                    }
                    row.extend([Bit::Good(from), Bit::Text("->".into()), Bit::Good(to)]);
                }
                row
            }
        };
        if !row.is_empty() {
            bits(game, tex, &row, s.x, y, 22.0);
            y += ICONS;
        }
        if let Some(m) = offer {
            line("Mission", &mut y);
            let left = (m.carloads as f32 - m.brought.first().copied().unwrap_or(0.0)).max(1.0).round();
            bits(game, tex, &[Bit::Text("Deliver ".into()), Bit::Good(m.good), Bit::Text(format!("{left}"))], s.x, y, 12.0);
        }
    }
}

const YELLOW: Color = Color::new(1.0, 1.0, 0.0, 1.0);

/// What places give (with the loads waiting), take, and turn into what.
struct Trade {
    gives: Vec<(usize, u32)>,
    takes: Vec<usize>,
    turns: Vec<(usize, usize)>,
}

impl Trade {
    fn of(game: &Game, places: &[usize]) -> Self {
        let recipes = || places.iter().flat_map(|&p| &game.producers[p].recipes);
        let goods = 0..game.world.goods.len();
        let mut turns = Vec::new();
        for r in recipes() {
            if let (Some(i), Some(o)) = (r.input, r.output)
                && !turns.contains(&(i, o))
            {
                turns.push((i, o));
            }
        }
        Self {
            gives: goods
                .clone()
                .map(|g| (g, recipes().filter(|r| r.output == Some(g)).map(|r| r.stock_out).sum::<f32>()))
                .filter(|x| x.1 > 0.0)
                .map(|(g, n)| (g, n as u32))
                .collect(),
            takes: goods.filter(|&g| recipes().any(|r| r.input == Some(g))).collect(),
            turns,
        }
    }
}

/// Cells of arrows.dds, from the one pointing up on round by the clock.
const ARROWS: [[f32; 4]; 8] = [
    [17.0, 21.0, 30.0, 19.0],
    [80.0, 87.0, 24.0, 25.0],
    [88.0, 18.0, 20.0, 29.0],
    [144.0, 80.0, 24.0, 25.0],
    [145.0, 26.0, 30.0, 18.0],
    [216.0, 80.0, 24.0, 25.0],
    [212.0, 17.0, 19.0, 28.0],
    [24.0, 88.0, 24.0, 25.0],
];

/// Which of the arrows points along `d`.
fn arrow(d: Vec2) -> usize {
    let (x, y) = (d.x.abs(), d.y.abs());
    if d.x == 0.0 || y > 2.0 * x {
        if d.y < 0.0 { 0 } else { 4 }
    } else if x > 2.0 * y {
        if d.x > 0.0 { 2 } else { 6 }
    } else if d.x > 0.0 {
        if d.y > 0.0 { 3 } else { 1 }
    } else if d.y < 0.0 {
        7
    } else {
        5
    }
}

fn boxed(p: Vec2) -> Rect {
    Rect::new(p.x, p.y, POINTER, POINTER)
}

/// To the edge of the screen, on the line from its middle.
fn to_edge(p: Vec2, w: f32, h: f32) -> Vec2 {
    let mid = vec2(w, h) * 0.5;
    let d = p - mid;
    if d.x == 0.0 {
        vec2(mid.x - POINTER * 0.5, if d.y < 0.0 { 0.0 } else { h - POINTER })
    } else if d.y == 0.0 {
        vec2(if d.x < 0.0 { 0.0 } else { w - POINTER }, mid.y - POINTER * 0.5)
    } else if d.x.abs() / d.y.abs() <= w / h {
        vec2(mid.x + d.x / d.y.abs() * mid.y, if d.y < 0.0 { 0.0 } else { h - POINTER })
    } else {
        vec2(if d.x < 0.0 { 0.0 } else { w - POINTER }, mid.y + d.y / d.x.abs() * mid.x)
    }
}

/// Out from under the game's own panels, towards the middle.
fn out_from(p: Vec2, panels: &[Rect], w: f32, h: f32) -> Vec2 {
    let mid = vec2(w, h) * 0.5;
    let mut p = p;
    for r in panels {
        if !r.overlaps(&boxed(p)) {
            continue;
        }
        let r = Rect::new(r.x - mid.x, r.y - mid.y, r.w, r.h);
        let q = p - mid;
        // the corner farthest out leads
        let far = vec2(if q.x < 0.0 { q.x } else { q.x + POINTER }, if q.y <= 0.0 { q.y } else { q.y + POINTER });
        let x = r.x.abs().min((r.x + r.w).abs());
        let y = r.y.abs().min((r.y + r.h).abs());
        let at_side = far.y / far.x.abs() * x;
        let at_end = far.x / far.y.abs() * y;
        let mut to = far;
        if (r.x..=r.x + r.w).contains(&far.x) && (r.y..=r.y + r.h).contains(&at_side) {
            to.x = x.copysign(far.x);
        } else if (r.y..=r.y + r.h).contains(&far.y) && (r.x..=r.x + r.w).contains(&at_end) {
            to.y = y.copysign(far.y);
        }
        p += to - far;
    }
    p
}

/// The places `list` over the map, or an arrow to them from the edge of the screen: the good's
/// icon, the loads waiting there, who gives or takes it and how far it is from the middle of the
/// screen (`middle` = the ground there).
pub fn pointers(game: &Game, tex: &mut UiTex, eye: &Eye, list: &[Partner], panels: &[Rect], middle: Vec3) {
    let (w, h) = (screen_width(), screen_height());
    let right = eye.ahead.cross(Vec3::Z).normalize_or_zero();
    for (k, q) in list.iter().enumerate() {
        let at = Vec3::from(game.seen_at(q.place));
        let seen = eye.sees(at);
        let aim = seen.unwrap_or_else(|| {
            let d = (at - eye.at).normalize_or_zero();
            vec2(w * 0.5 * (1.0 + d.dot(right)), h * 0.5 * (1.0 - d.dot(eye.ahead)))
        });
        let aim = (aim - Vec2::splat(POINTER * 0.5)).round();
        let hidden = panels.iter().any(|r| r.overlaps(&boxed(aim)));
        let away = seen.is_none() || hidden;
        if if away { k >= AT_EDGE } else { q.deal == Deal::Itself } {
            continue;
        }
        let keep = |p: Vec2| p.min(vec2(w, h) - POINTER).max(Vec2::ZERO);
        let mut p = aim;
        if away {
            if seen.is_none() {
                p = to_edge(p, w, h);
            }
            p = keep(out_from(keep(p), panels, w, h)).round();
        }
        let way = away.then(|| arrow(if seen.is_none() { aim - vec2(w, h) * 0.5 } else { aim - p }));
        // the icon, with an arrow beside it
        match q.good {
            Some(g) => {
                if let Some(t) = icon(game, tex, g, 64) {
                    draw_texture(&t, p.x + ROOM, p.y + ROOM, WHITE);
                }
            }
            None => {
                if let Some(t) = tex.get("CargoIcons64.tga") {
                    draw_texture_ex(
                        &t,
                        p.x + ROOM,
                        p.y + ROOM,
                        WHITE,
                        DrawTextureParams { source: Some(Rect::new(192.0, 128.0, 63.0, 63.0)), ..Default::default() },
                    );
                }
            }
        }
        if let (Some(a), Some(t)) = (way, tex.get("arrows.dds")) {
            let [x, y, aw, ah] = ARROWS[a];
            let ax = [0.5, 1.0, 1.0, 1.0, 0.5, 0.0, 0.0, 0.0][a] * (POINTER - aw);
            let ay = [0.0, 0.0, 0.5, 1.0, 1.0, 1.0, 0.5, 0.0][a] * (POINTER - ah);
            draw_texture_ex(
                &t,
                (p.x + ax).round(),
                (p.y + ay).round(),
                WHITE,
                DrawTextureParams { source: Some(Rect::new(x, y, aw, ah)), ..Default::default() },
            );
        }
        let place = &game.producers[q.place];
        let waiting = q.good.filter(|_| q.deal == Deal::Supplies).map(|g| place.available(g) as u32);
        let color = if waiting == Some(0) { Color::new(0.753, 0.753, 0.753, 1.0) } else { WHITE };
        if let Some(n) = waiting {
            let n = n.to_string();
            let half = said(&n, 22.0, Face::City) * 0.5;
            city(&n, p.x + ROOM + ICON - half, p.y + ROOM + ICON - 7.0, 22.0, color);
        }
        // from afar an industry in a city goes by the city's name
        let home = match place.owner {
            Owner::Industry(i) if away => game.world.industries[i].city,
            _ => None,
        };
        let mut lines = vec![home.map_or(&place.name, |c| &game.world.cities[c].name).clone()];
        if let Some(g) = q.good {
            let good = &game.world.goods[g].name;
            match q.deal {
                Deal::Itself => {}
                Deal::Demands => lines.push(format!("demands {good}")),
                Deal::Supplies => lines.push(format!("supplies {good}")),
            }
        }
        if away {
            let miles = (at.distance(middle) * 0.0025) as i64;
            lines.push(if game.metric {
                format!("{} kilometers", grouped(kilometers(miles)))
            } else {
                format!("{} miles", grouped(miles))
            });
        }
        let top = if matches!(way, Some(3..=5)) { p.y + ROOM - LINE * lines.len() as f32 } else { p.y + POINTER - ROOM };
        for (k, l) in lines.iter().enumerate() {
            city(l, p.x + POINTER * 0.5, top + LINE * k as f32 + 9.0, 12.0, color);
        }
    }
}
