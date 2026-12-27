//! The newspaper as the original shows it: a whole page over the stopped game,
//! until a click, Esc, Enter, Space or Backspace.
use crate::is_mouse_button_pressed;
use crate::ui::UiTex;
use macroquad::prelude::*;

use crate::pace::next_frame;
use crate::ui::Face;
use smr_game::events::Page;

/// RR_Newspaper_Font of RailroadTheme_Common.thm: masthead 56, headline 42, text 22.
pub struct Paper;

impl Paper {
    /// Positions are the original's, for a screen of 1024×768: the page is as wide and high as the
    /// screen makes it, the letters keep their size (ours are smaller on a smaller screen).
    pub fn draw(&self, page: &Page, tex: &mut UiTex) {
        let wide = vec2(screen_width() / 1024.0, screen_height() / 768.0);
        let s = wide.min_element().min(1.0);
        let at = |x: f32, y: f32, w: f32, h: f32| Rect::new(x * wide.x, y * wide.y, w * wide.x, h * wide.y);
        let image = |t: &Texture2D, source: Rect, r: Rect| {
            draw_texture_ex(
                t,
                r.x,
                r.y,
                WHITE,
                DrawTextureParams { source: Some(source), dest_size: Some(vec2(r.w, r.h)), ..Default::default() },
            );
        };
        let sheet = at(65.0, 10.0, 894.0, 726.0);
        match tex.get("Newspaper_blank.dds") {
            Some(t) => image(&t, Rect::new(0.0, 0.0, 893.0, 725.0), sheet),
            None => draw_rectangle(sheet.x, sheet.y, sheet.w, sheet.h, Color::from_rgba(200, 198, 188, 255)),
        }
        // the upper left 742×300 of the picture, unscaled (512×325 of a texture that wide)
        if let Some(t) = page.image.as_deref().and_then(|n| tex.get(n)) {
            let (w, h) = if t.width() == 512.0 { (512.0, 325.0) } else { (742.0, 300.0) };
            image(&t, Rect::new(0.0, 0.0, t.width().min(w) - 1.0, t.height().min(h) - 1.0), at(136.0, 311.0, 742.0, 300.0));
        }
        lines(&page.title, Face::Mast, 56.0 * s, 780.0 * wide.x, at(109.0, 30.0, 806.0, 140.0));
        lines(&page.head, Face::Headline, 42.0 * s, 796.0 * wide.x, at(109.0, 156.0, 806.0, 152.0));
        lines(&page.sub, Face::Bold, 22.0 * s, 796.0 * wide.x, at(109.0, 614.0, 806.0, 74.0));
    }

    /// Show the page over what is on the screen now.
    pub async fn show(&self, page: &Page, tex: &mut UiTex) {
        let back = crate::Behind::new();
        next_frame().await;
        let keys = [KeyCode::Escape, KeyCode::Enter, KeyCode::KpEnter, KeyCode::Space, KeyCode::Backspace];
        while !is_mouse_button_pressed(MouseButton::Left) && !keys.into_iter().any(is_key_pressed) {
            back.draw();
            self.draw(page, tex);
            next_frame().await;
        }
        back.draw();
    }
}

/// Black text in the middle of `r`, broken at `wide`.
fn lines(text: &str, face: Face, size: f32, wide: f32, r: Rect) {
    let width = |t: &str| crate::ui::typed_width(t, size, face);
    let out = crate::ui::broken(text, |l| width(l) <= wide);
    let step = size * 1.2;
    let top = r.y + (r.h - step * out.len() as f32) * 0.5;
    for (i, l) in out.iter().enumerate() {
        crate::ui::typed(l, r.x + (r.w - width(l)) * 0.5, top + step * i as f32 + size * 0.92, size, face, BLACK);
    }
}
