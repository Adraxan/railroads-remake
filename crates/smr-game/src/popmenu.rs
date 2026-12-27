//! The small menu that the right mouse button opens on a line of text and on a scroll bar
//! (`GFC_Control_StandardMenu_Style`). While it is open the clicks and the keys are its own.

use crate::ui::{self, Face, Fill, UiTex};
use crate::{mouse_position, mouse_struck};
use macroquad::prelude::*;
use std::cell::Cell;

/// Height of a row and of the line between the parts.
const ROW: [f32; 2] = [24.0, 2.0];

/// What a menu is of; only that gets its answer.
#[derive(Clone, Copy, PartialEq)]
pub enum Of {
    Text,
    Bar(Rect),
}

#[derive(Clone, Copy)]
struct Menu {
    of: Of,
    at: Vec2,
    /// "" is a line.
    rows: &'static [&'static str],
    /// Which rows can be chosen, by bits.
    can: u32,
    /// Shown in this frame. One that is not is gone with its window.
    seen: bool,
}

thread_local! {
    static OPEN: Cell<Option<Menu>> = const { Cell::new(None) };
    /// The row that was chosen, and where the menu had opened.
    static CHOSEN: Cell<Option<(Of, usize, Vec2)>> = const { Cell::new(None) };
}

pub fn open(of: Of, at: Vec2, rows: &'static [&'static str]) {
    OPEN.set(Some(Menu { of, at, rows, can: u32::MAX, seen: true }));
}

pub fn is_open() -> bool {
    OPEN.get().is_some()
}

/// Which rows of the open menu can be chosen.
pub fn allow(can: &[bool]) {
    let bits = can.iter().enumerate().fold(0, |all, (k, &c)| all | u32::from(c) << k);
    OPEN.set(OPEN.get().map(|m| Menu { can: bits, ..m }));
}

/// The row chosen in the menu of `of`, once, and where that had opened.
pub fn chosen(of: Of) -> Option<(usize, Vec2)> {
    let (_, k, at) = CHOSEN.get().filter(|c| c.0 == of)?;
    CHOSEN.set(None);
    Some((k, at))
}

pub fn close() {
    (OPEN.set(None), CHOSEN.set(None));
}

/// The next frame begins.
pub fn next() {
    OPEN.set(OPEN.get().filter(|m| m.seen).map(|m| Menu { seen: false, ..m }));
}

impl Menu {
    /// Row `k`, and the menu's border around them all.
    fn row(&self, k: usize) -> Rect {
        let wide = self.rows.iter().map(|s| ui::said(s, 14.0, Face::Normal)).fold(0.0, f32::max).ceil() + 65.0;
        let high = |n: usize| self.rows[..n].iter().map(|s| ROW[usize::from(s.is_empty())]).sum::<f32>();
        let size = vec2(wide + 16.0, high(self.rows.len()) + 18.0);
        let end = vec2(screen_width(), screen_height()) - size;
        let c = self.at.min(end).max(Vec2::ZERO).round();
        match self.rows.get(k) {
            None => Rect::new(c.x, c.y, size.x, size.y),
            Some(s) => Rect::new(c.x + 8.0, c.y + 9.0 + high(k), wide, ROW[usize::from(s.is_empty())]),
        }
    }
}

/// The open menu, over all that the window shows; a click anywhere closes it.
pub fn show(tex: &mut UiTex) {
    let Some(menu) = OPEN.get() else { return };
    OPEN.set(Some(Menu { seen: true, ..menu }));
    crate::tips::none();
    let m = Vec2::from(mouse_position());
    ui::menu_ground(tex, menu.row(menu.rows.len()));
    let can = |k: usize| menu.can >> k & 1 == 1 && !menu.rows[k].is_empty();
    for (k, s) in menu.rows.iter().enumerate() {
        let r = menu.row(k);
        if s.is_empty() {
            if let Some(t) = tex.tga("separator_h.tga") {
                ui::nine(&t, Rect::new(0.0, 0.0, t.width(), t.height()), r, [48.0, 0.0, 48.0, 0.0], Fill::Stretch, WHITE);
            }
            continue;
        }
        crate::monkey::spot(r);
        let over = r.contains(m);
        if over {
            ui::bar(tex, r, 2);
        }
        let ink = if !can(k) {
            Color::from_rgba(90, 90, 90, 255)
        } else if over {
            ui::CHOSEN
        } else {
            WHITE
        };
        ui::soft(s, r.x + 29.0, r.y + 17.0, Face::Normal, ink, ui::SHADE);
    }
    // the click or key that closes it is its own to the end of the frame
    let shut = || OPEN.set(Some(Menu { seen: false, ..menu }));
    let press = mouse_struck(MouseButton::Left);
    let row = (0..menu.rows.len()).find(|&k| menu.row(k).contains(m));
    if press && let Some(k) = row.filter(|&k| can(k)) {
        CHOSEN.set(Some((menu.of, k, menu.at)));
        shut();
    } else if press && row.is_none()
        || crate::key_itself(KeyCode::Escape, macroquad::input::is_key_pressed)
        || mouse_struck(MouseButton::Right) && !menu.row(menu.rows.len()).contains(m) && menu.at != m
    {
        shut();
    }
}
