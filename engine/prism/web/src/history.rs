//! A read-only list of available city checkpoints. The Undo owner handles restoration.

use std::fmt::Write as _;

use prism_game::panels::escape;
use prism_game::undo::{Direction, Undo};

use crate::{app::App, page};

impl App {
    pub fn open_history(&self) {
        if self.history_dialog.open() {
            return;
        }
        let items = [("Undo", Direction::Undo), ("Redo", Direction::Redo)]
            .into_iter()
            .map(|(verb, direction)| history_group(&self.undo, direction, verb, self.city.tick))
            .collect::<String>();
        page::write_html("[data-action-history-entries]", &items);
        // A native dialog restores the element that was focused before it opened.
        page::focus(r#"[data-do="action-history"]"#);
        let _ = self.history_dialog.show_modal();
    }

    pub fn close_history(&self) {
        if self.history_dialog.open() {
            self.history_dialog.close();
            page::focus(r#"[data-do="action-history"]"#);
        }
    }

    pub fn select_history(&mut self, action: &str) {
        let Some((kind, depth)) = action.split_once(':') else {
            return;
        };
        let direction = match kind {
            "history-undo" => Direction::Undo,
            "history-redo" => Direction::Redo,
            _ => return,
        };
        let Ok(depth) = depth.parse() else { return };
        if self.history_dialog.open() {
            let result = self.undo.restore(&self.city, direction, depth);
            self.close_history();
            self.go_back_to(result);
        }
    }
}

fn history_group(undo: &Undo, direction: Direction, verb: &str, tick: u64) -> String {
    let mut html = format!("<section><h3>{verb}</h3>");
    let actions = undo.history(direction, tick);
    if actions.is_empty() {
        let _ = write!(
            html,
            "<p>No {}able edits.</p></section>",
            verb.to_ascii_lowercase()
        );
        return html;
    }
    let kind = verb.to_ascii_lowercase();
    html.push_str("<ol>");
    for (index, step) in actions.iter().enumerate() {
        let count = index + 1;
        let noun = if count == 1 { "edit" } else { "edits" };
        let time = if step.ticks_lost == 0 {
            "No play discarded.".to_owned()
        } else {
            format!("Discard {} of play.", step.play_lost())
        };
        let _ = write!(
            html,
            r#"<li><button type="button" class="plate-btn" data-do="history-{kind}:{count}"><strong>{verb} through {}</strong><small>{count} {noun} · Restore tick {} · {time}</small></button></li>"#,
            escape(step.label),
            step.tick,
        );
    }
    html.push_str("</ol></section>");
    html
}
