//! The report pages as smoked glass (ours, an option): the map is seen through them, less of it and
//! darker the later in the day. Light plates become dark ones, dark letters light ones; pictures,
//! faces and the colours of the railroads stay.

use macroquad::prelude::*;
use std::cell::Cell;

thread_local!(static NIGHT: Cell<Option<f32>> = const { Cell::new(None) });

/// What is drawn from here on is glass, `Some` with 0 at day to 1 at night, or as it always was.
pub fn set(night: Option<f32>) {
    NIGHT.set(night);
}

pub fn on() -> bool {
    NIGHT.get().is_some()
}

fn mixed(a: [f32; 4], b: [f32; 4], t: f32) -> Color {
    let [r, g, b, a] = std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t);
    Color::new(r, g, b, a)
}

fn times(a: Color, b: Color) -> Color {
    Color::new(a.r * b.r, a.g * b.g, a.b * b.b, a.a * b.a)
}

/// The tint for a picture of the pages, by its name.
pub fn metal(name: &str, tint: Color) -> Color {
    let Some(night) = NIGHT.get() else { return tint };
    let (day, dark) = match name {
        // what fills the window
        "panel_tile01.tga" => ([0.44, 0.48, 0.54, 0.34], [0.16, 0.18, 0.24, 0.52]),
        // the columns the plates stand in
        "panel_dark.tga" => ([0.2, 0.22, 0.27, 0.3], [0.08, 0.09, 0.13, 0.34]),
        // the plates themselves
        "panel_bevel.tga" | "panel_clean.tga" | "report/competition/CS_light_frame.tga" => ([0.26, 0.29, 0.34, 0.46], [0.12, 0.14, 0.19, 0.58]),
        "report/competition/CS_dark_plate.tga" | "report/competition/CS_darker_plate.tga" => ([0.24, 0.27, 0.32, 0.4], [0.12, 0.14, 0.19, 0.44]),
        "panel_bevel_highlighted.tga" | "panel_button.tga" => ([0.36, 0.39, 0.44, 0.6], [0.2, 0.22, 0.28, 0.64]),
        // the field under a train's buttons, and the lines between the rows
        "panel_color.tga" => ([0.55, 0.55, 0.55, 0.75], [0.36, 0.36, 0.36, 0.75]),
        "report_separator.tga" | "report_separator_thin.tga" => ([0.7, 0.74, 0.8, 0.5], [0.5, 0.54, 0.62, 0.45]),
        // frames, tabs and the title's plate: steel
        _ => ([0.5, 0.53, 0.58, 0.92], [0.3, 0.33, 0.39, 0.92]),
    };
    times(tint, mixed(day, dark, night))
}

/// Buttons, scroll bars and pointers: steel in place of white.
pub fn steel(tint: Color) -> Color {
    NIGHT.get().map_or(tint, |n| times(tint, mixed([0.46, 0.49, 0.55, 0.95], [0.32, 0.35, 0.42, 0.95], n)))
}

/// The strip of picture at the head of a page: calmer.
pub fn head(tint: Color) -> Color {
    NIGHT.get().map_or(tint, |n| times(tint, mixed([0.72, 0.72, 0.74, 0.9], [0.45, 0.46, 0.52, 0.9], n)))
}

/// White paper: a veil that keeps the map from the letters.
pub fn paper(c: Color) -> Color {
    let light = (c.r + c.g + c.b) / 3.0;
    NIGHT.get().map_or(c, |n| if light > 0.98 { mixed([0.06, 0.07, 0.09, 0.44], [0.02, 0.025, 0.04, 0.46], n) } else { Color::new(1.0, 1.0, 1.0, 0.035) })
}

/// Letters: the dark ones light, a little less so at night.
pub fn ink(c: Color) -> Color {
    let Some(night) = NIGHT.get() else { return c };
    let light = 0.3 * c.r + 0.59 * c.g + 0.11 * c.b;
    if c.r.max(c.g).max(c.b) < 0.2 {
        let v = 0.95 - 0.1 * night;
        return Color::new(v, v, v * 1.01, c.a);
    }
    // the colour of a railroad, bright enough on dark
    let k = ((0.64 - light) / (1.0 - light)).max(0.0);
    Color::new(c.r + (1.0 - c.r) * k, c.g + (1.0 - c.g) * k, c.b + (1.0 - c.b) * k, c.a)
}

/// What lies under the letters: light no more.
pub fn shade(c: Color) -> Color {
    if on() { Color::new(0.0, 0.0, 0.0, 0.8 * c.a) } else { c }
}
