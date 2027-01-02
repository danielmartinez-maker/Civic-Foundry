//! Ephemeral Inspector ruler state. The city and its undo journal do not change.

use prism_game::planning;

use crate::{app::App, page};
use web_sys::Element;

const RULER: &str = r#"[data-testid="planning-ruler"]"#;

impl App {
    pub fn planning_ruler(&self) -> String {
        self.selected.map_or_else(String::new, |target| {
            planning::ruler(self.city.world.terrain(), self.ruler_origin, target)
        })
    }

    /// A presentation-only action; do not route through city edit/undo snapshots.
    pub fn ruler_click(&mut self, action: &str) {
        let Some(target) = self.selected else {
            return;
        };
        let (origin, focus) = match action {
            "start" => (Some(target), r#"[data-ruler-action="start"]"#),
            "clear" => (None, r#"[data-testid="planning-ruler"] summary"#),
            _ => return,
        };
        let Some(host) = page::find::<Element>(RULER) else {
            return;
        };
        self.ruler_origin = origin;
        // Replace only the ruler so neighboring Inspector drafts are not discarded.
        host.set_outer_html(&self.planning_ruler());
        page::focus(focus);
    }
}
