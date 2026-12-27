//! Which control of the window on top the keys go to: Tab and Shift + Tab take the
//! next and the one before, the arrows the one that lies that way. Space and Enter press a button, a slider and a row of tabs have keys of their own. A press is the mouse's: for
//! the rest of the game it struck there.

use crate::{caught, is_mouse_button_down, key_itself, mouse_position, mouse_struck, scripted, shift_held};
use crate::{field, hold, pace};
use macroquad::prelude::{KeyCode, MouseButton, Rect, Vec2, is_key_down, is_key_pressed, vec2};
use std::cell::{Cell, RefCell};

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    /// It cannot be used now.
    Off,
    Button,
    /// A slider's way and where it stands on it.
    Slider(Rect, f32),
    /// A tab, and whether its section is open; Tab stops only at that one.
    Tab(bool),
    /// It does something else with Left, Right, Up and Down, where so marked.
    Own([bool; 4]),
}

pub const COMBO: Kind = Kind::Own([false, false, true, true]);
/// A line of text or a list.
pub const LINE: Kind = Kind::Own([true; 4]);

/// What a frame showed.
#[derive(Default)]
struct Frame {
    /// A window without any control yet, which need not get one.
    bare: Option<(String, Rect)>,
    windows: Vec<String>,
    /// The one on top and what can be used in it.
    r: Rect,
    controls: Vec<(Rect, Kind)>,
    /// Something has all the keys: a list let down, a key that is waited for.
    busy: bool,
    /// The one that has the keys when no other does.
    first: Option<Rect>,
    /// The game behind has the keys until a control is clicked.
    shy: bool,
    /// The mouse is on a list, which the wheel rolls.
    on_list: bool,
}

/// A window, the number of its control the keys go to, and whether it need not be there yet.
type Focus = (String, usize, bool);

thread_local! {
    static LAST: RefCell<Frame> = RefCell::new(Frame::default());
    static NOW: RefCell<Frame> = RefCell::new(Frame::default());
    static FOCUS: RefCell<Vec<Focus>> = const { RefCell::new(Vec::new()) };
    /// Keys used up in this frame.
    static EATEN: RefCell<Vec<KeyCode>> = const { RefCell::new(Vec::new()) };
    /// Space holds the button down.
    static HELD: Cell<bool> = const { Cell::new(false) };
    /// The mouse that presses in place of a key, and whether its button is down.
    static HAND: Cell<Option<(Vec2, bool)>> = const { Cell::new(None) };
    /// A slider's way and where a key or the wheel puts it.
    static SLID: Cell<Option<(Rect, f32)>> = const { Cell::new(None) };
}

/// A window called `name` is drawn in `r`, over all others.
pub fn window(r: Rect, name: &str) {
    NOW.with_borrow_mut(|f| f.bare = Some((name.into(), r)));
}

/// A control of the window on top stands in `r`. Do the keys go to it?
pub fn add(r: Rect, kind: Kind) -> bool {
    NOW.with_borrow_mut(|f| {
        if let Some((name, r)) = f.bare.take_if(|w| w.1.contains(r.center())) {
            f.windows.push(name);
            (f.r, f.busy, f.shy, f.first) = (r, false, false, None);
            f.controls.clear();
        }
        if let Some(c) = f.controls.iter_mut().find(|c| c.0 == r) {
            c.1 = kind;
        } else if f.r.contains(r.center()) {
            f.controls.push((r, kind));
        }
    });
    kind != Kind::Off && on(r)
}

/// The control in `r` has the keys from the start.
pub fn first(r: Rect) {
    NOW.with_borrow_mut(|f| f.first = Some(r));
}

/// The window on top leaves the keys to the game until one of its controls is clicked.
pub fn shy() {
    NOW.with_borrow_mut(|f| f.shy = true);
}

/// The wheel rolls the list the mouse is on, whatever has the keys (ours: the original rolls only
/// the one that has them).
pub fn list_under_mouse() {
    NOW.with_borrow_mut(|f| f.on_list = true);
}

/// Does the wheel go where the keys go?
pub fn has_wheel() -> bool {
    !caught() && !LAST.with_borrow(|f| f.on_list)
}

/// Is it left for the map, as no control has the keys?
pub fn wheel_free() -> bool {
    has_wheel() && LAST.with_borrow(|f| !f.busy && number(f).is_none())
}

/// All keys are something's own in this frame.
pub fn busy() {
    NOW.with_borrow_mut(|f| f.busy = true);
}

fn number(f: &Frame) -> Option<usize> {
    let name = f.windows.last()?;
    FOCUS.with_borrow(|all| all.iter().find(|x| x.0 == *name).map(|x| x.1))
}

/// Do the keys go to the control that stood in `r`?
pub fn on(r: Rect) -> bool {
    LAST.with_borrow(|f| number(f).and_then(|k| f.controls.get(k)).is_some_and(|c| c.0 == r))
}

/// They go to the one in `r`.
pub fn to(r: Rect) {
    LAST.with_borrow(|f| {
        if let Some(k) = f.controls.iter().position(|c| c.0 == r) {
            set(f, k);
        }
    });
}

/// They go to none.
pub fn none() {
    LAST.with_borrow(|f| {
        if let Some(name) = f.windows.last() {
            FOCUS.with_borrow_mut(|all| all.retain(|x| x.0 != *name));
        }
    });
}

fn set(f: &Frame, k: usize) {
    none();
    if let Some(name) = f.windows.last() {
        FOCUS.with_borrow_mut(|all| all.push((name.clone(), k, false)));
    }
}

/// Is key `k` used up in this frame? The two Enter keys are one.
pub fn eaten(k: KeyCode) -> bool {
    let k = if k == KeyCode::KpEnter { KeyCode::Enter } else { k };
    EATEN.with_borrow(|all| all.contains(&k))
}

/// Does what has the keys use `k` itself? Such a one does not come to the map behind (gets only those that no control takes).
pub fn takes(k: KeyCode) -> bool {
    LAST.with_borrow(|f| f.busy || number(f).and_then(|n| f.controls.get(n)).is_some_and(|c| its(c.1, k)))
}

/// Is `k` a key of such a control's own?
fn its(kind: Kind, k: KeyCode) -> bool {
    use KeyCode::*;
    let ways = [Left, Right, Up, Down];
    let far = [Home, End, PageUp, PageDown];
    match kind {
        Kind::Off | Kind::Button => false,
        Kind::Slider(..) => far.contains(&k),
        Kind::Tab(_) => far[..2].contains(&k),
        Kind::Own(own) => ways.iter().zip(own).any(|(&w, own)| own && w == k) || kind == LINE && far.contains(&k),
    }
}

fn eat(k: KeyCode) {
    EATEN.with_borrow_mut(|all| all.push(k));
}

/// The mouse of a pressed key: its place and whether its button is down.
pub fn hand() -> Option<(Vec2, bool)> {
    HAND.get()
}

/// Is the control in `r` held down by Space?
pub fn held(r: Rect) -> bool {
    HELD.get() && on(r)
}

/// The next frame begins.
pub fn next() {
    LAST.set(NOW.take());
    EATEN.take();
    SLID.set(None);
    HAND.set(HAND.get().filter(|h| h.1).map(|h| (h.0, false)));
    LAST.with_borrow(|f| {
        FOCUS.with_borrow_mut(|all| {
            all.retain(|x| x.2 || f.windows.contains(&x.0));
            all.iter_mut().for_each(|x| x.2 = false);
        });
        if number(f).is_none()
            && let Some(k) = f.first.and_then(|r| f.controls.iter().position(|c| c.0 == r))
        {
            set(f, k);
        }
        if f.busy || f.controls.is_empty() || caught() || HAND.get().is_some() {
            HELD.set(false);
        } else {
            keys(f);
        }
    });
}

/// Where this frame's key or wheel puts the slider along `way`, once.
pub fn slid(way: Rect) -> Option<f32> {
    let to = SLID.get().filter(|s| s.0 == way)?.1;
    SLID.set(None);
    Some(to)
}

fn keys(f: &Frame) {
    use KeyCode::*;
    if mouse_struck(MouseButton::Left) {
        let m = Vec2::from(mouse_position());
        match f.controls.iter().position(|c| c.1 != Kind::Off && c.0.contains(m)) {
            Some(k) => set(f, k),
            None if f.shy || f.r.contains(m) => none(),
            None => {}
        }
        HELD.set(false);
        return;
    }
    if is_mouse_button_down(MouseButton::Left) || f.shy && number(f).is_none() {
        return;
    }
    if is_key_down(Tab) || scripted(Tab) {
        eat(Tab);
    }
    if field::struck(Tab) {
        HELD.set(false);
        if let Some(k) = round(&f.controls, number(f), shift_held()) {
            set(f, k);
        }
        return;
    }
    let Some((k, &(r, kind))) = number(f).and_then(|k| Some((k, f.controls.get(k)?))) else { return };
    let press = |at: Vec2| HAND.set(Some((at, true)));
    let tabs = |k: &usize| matches!(f.controls[*k].1, Kind::Tab(_));
    // forward the wheel gives a slider one more and opens the tab before
    let turn = if has_wheel() && matches!(kind, Kind::Slider(..) | Kind::Tab(_)) { pace::wheel_steps(1) } else { 0 };
    if turn != 0 {
        match kind {
            Kind::Slider(way, v) => SLID.set(Some((way, hold::slid(v, turn as f32)))),
            _ => {
                let to = if turn > 0 { k.checked_sub(1) } else { Some(k + 1).filter(|k| *k < f.controls.len()) };
                if let Some(k) = to.filter(tabs) {
                    set(f, k);
                    press(f.controls[k].0.center());
                }
            }
        }
        return;
    }
    if matches!(kind, Kind::Button | Kind::Tab(_)) {
        if HELD.get() && key_itself(Escape, is_key_pressed) {
            eat(Escape);
            HELD.set(false);
        }
        let down = key_itself(Space, is_key_down);
        if key_itself(Space, is_key_pressed) {
            HELD.set(true);
        } else if HELD.get() && !down {
            HELD.set(false);
            press(r.center());
        }
        if down {
            eat(Space);
        }
        if kind == Kind::Button && key_itself(Enter, is_key_pressed) {
            eat(Enter);
            press(r.center());
        }
    }
    let ways = [(Left, vec2(-1.0, 0.0)), (Right, vec2(1.0, 0.0)), (Up, vec2(0.0, -1.0)), (Down, vec2(0.0, 1.0))];
    let its = if let Kind::Own(its) = kind { its } else { [false; 4] };
    let free = || ways.iter().zip(its).filter(|w| !w.1).map(|w| w.0);
    let ways = free().find(|w| field::struck(w.0));
    // (the game must not see one that is held)
    free().filter(|w| is_key_down(w.0) || scripted(w.0)).for_each(|w| eat(w.0));
    match kind {
        Kind::Slider(way, v) => {
            let by = ways.map(|w| w.1.x + w.1.y);
            let far =
                [(PageUp, -10.0), (PageDown, 10.0), (Home, -100.0), (End, 100.0)].into_iter().find(|w| field::struck(w.0)).map(|w| w.1);
            if let Some(by) = by.or(far) {
                SLID.set(Some((way, hold::slid(v, by))));
            }
        }
        Kind::Tab(_) => {
            let to = match ways {
                Some(w) if w.1.x < 0.0 => k.checked_sub(1).filter(tabs),
                Some(w) if w.1.x > 0.0 => Some(k + 1).filter(|k| *k < f.controls.len()).filter(tabs),
                Some(w) => beside(&f.controls, k, w.1),
                None if field::struck(Home) => (0..f.controls.len()).find(tabs),
                None if field::struck(End) => (0..f.controls.len()).rev().find(tabs),
                None => None,
            };
            if let Some(k) = to {
                set(f, k);
                if tabs(&k) {
                    press(f.controls[k].0.center());
                }
            }
        }
        _ => {
            if let Some(k) = ways.and_then(|w| beside(&f.controls, k, w.1)) {
                HELD.set(false);
                set(f, k);
            }
        }
    }
}

/// Can the keys come to it from another control?
fn stops(c: &(Rect, Kind)) -> bool {
    !matches!(c.1, Kind::Off | Kind::Tab(false))
}

/// The control after number `now`, or the one before it, round the window.
fn round(all: &[(Rect, Kind)], now: Option<usize>, back: bool) -> Option<usize> {
    let n = all.len();
    let from = now.filter(|&k| k < n).unwrap_or(if back { 0 } else { n.wrapping_sub(1) });
    (1..=n).map(|k| (from + if back { n - k } else { k }) % n).find(|&k| stops(&all[k]))
}

/// The control nearest to number `k` on the side `way` points to.
fn beside(all: &[(Rect, Kind)], k: usize, way: Vec2) -> Option<usize> {
    let from = all[k].0;
    let far = |r: Rect| {
        // from the middle of that edge to the nearest point of the other
        let at = from.center() + way * from.size() * 0.5;
        (at.clamp(r.point(), r.point() + r.size()) - at).length_squared()
    };
    let there = |r: Rect| (r.center() - from.center()).dot(way) > 0.5 * (from.size() * way).abs().element_sum();
    let on = all.iter().enumerate().filter(|(_, c)| stops(c) && there(c.0));
    on.min_by(|a, b| far(a.1.0).total_cmp(&far(b.1.0))).map(|(i, _)| i)
}

/// Where the keys went in the windows that stand still behind another one.
pub struct Kept(Vec<Focus>);

impl Kept {
    pub fn new() -> Self {
        Self(FOCUS.with_borrow(|all| all.iter().map(|x| (x.0.clone(), x.1, true)).collect()))
    }
}

impl Drop for Kept {
    fn drop(&mut self) {
        FOCUS.set(std::mem::take(&mut self.0));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_press_by_one_enter_key_uses_up_both() {
        eat(KeyCode::Enter);
        assert!(eaten(KeyCode::Enter) && eaten(KeyCode::KpEnter) && !eaten(KeyCode::Space));
    }

    #[test]
    fn tab_goes_round_and_the_arrows_to_what_lies_that_way() {
        let r = |x: f32, y: f32| Rect::new(x, y, 50.0, 20.0);
        // two rows of buttons, one of them grey, and one in the middle below
        let all = [
            (r(0.0, 0.0), Kind::Button),
            (r(100.0, 0.0), Kind::Button),
            (r(0.0, 40.0), Kind::Button),
            (r(100.0, 40.0), Kind::Off),
            (r(60.0, 80.0), Kind::Button),
        ];
        assert_eq!([round(&all, None, false), round(&all, Some(2), false), round(&all, Some(4), false)], [Some(0), Some(4), Some(0)]);
        assert_eq!([round(&all, None, true), round(&all, Some(4), true), round(&[], None, false)], [Some(4), Some(2), None]);
        let go = |k, x, y| beside(&all, k, vec2(x, y));
        assert_eq!([go(0, 1.0, 0.0), go(0, 0.0, 1.0), go(1, 0.0, 1.0), go(4, 0.0, -1.0)], [Some(1), Some(2), Some(4), Some(2)]);
        assert_eq!([go(0, -1.0, 0.0), go(4, 0.0, 1.0)], [None, None]);
    }

    #[test]
    fn a_control_keeps_the_keys_it_uses_from_the_map() {
        use KeyCode::*;
        let all = [Left, Up, Home, PageUp];
        let slider = Kind::Slider(Rect::default(), 0.5);
        assert_eq!(
            [Kind::Button, slider, Kind::Tab(true), COMBO, LINE].map(|kind| all.map(|k| its(kind, k))),
            [[false; 4], [false, false, true, true], [false, false, true, false], [false, true, false, false], [true; 4],]
        );
    }
}
