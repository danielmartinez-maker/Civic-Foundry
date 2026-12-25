//! Sets how large texts and panels are, and how much they stand out.

use prism_game::reading::{Contrast, Size, room};

use crate::{page, storage};

/// What the player chose for the page.
#[derive(Clone, Copy)]
pub struct Reading {
    pub size: Size,
    pub contrast: Contrast,
}

impl Reading {
    pub fn kept() -> Self {
        let query = page::window().match_media("(prefers-contrast: more)");
        let wants_more = query.ok().flatten().is_some_and(|it| it.matches());
        Self {
            size: storage::text_size(),
            contrast: storage::contrast(wants_more),
        }
    }

    /// Tells the styles. The window may have another size than before.
    pub fn show(self) {
        let window = page::window();
        let side = |it: Result<wasm_bindgen::JsValue, _>| it.ok()?.as_f64();
        let sides = side(window.inner_width()).zip(side(window.inner_height()));
        let Some(((width, height), root)) = sides.zip(page::find::<web_sys::HtmlElement>("html"))
        else {
            return;
        };
        let factor = self.size.factor().to_string();
        // Only fails for names that are not allowed.
        let _ = root.style().set_property("--size", &factor);
        page::set_attribute(&root, "data-room", &room(width, height, self.size));
        page::set_attribute(&root, "data-contrast", self.contrast.id());
    }

    /// Sets the lists of choices to what holds.
    pub fn show_choices(self) {
        page::set_value("#text-size", self.size.id());
        page::set_value("#contrast", self.contrast.id());
    }
}
