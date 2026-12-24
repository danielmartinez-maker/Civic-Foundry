//! The panel that finds things.

use prism_game::search::{Target, search};

use crate::app::App;
use crate::page;

const FIELD: &str = "#search";

impl App {
    /// Looks for what is in the field and shows it.
    pub fn search(&mut self) {
        let typed = page::value(FIELD);
        self.results = search(&self.city, self.messages.news(), &typed);
        page::write("[data-search-summary]", &self.results.summary());
        page::write_html("[data-search-results]", &self.results.html());
    }

    /// Goes to one of those that the list shows.
    pub fn go_to_found(&mut self, at: usize) {
        let Some(found) = self.results.shown.get(at) else {
            return;
        };
        match found.target {
            Target::Tool(id) => {
                self.pick_tool(id);
                page::focus_quietly(&self.canvas);
            }
            Target::Go(to) => self.go(to),
        }
    }
}
