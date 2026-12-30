//! A native-control shortcut editor. All dispatch still goes through the existing game actions.
use prism_game::keys::{
    self,
    bindings::{Bindings, alternatives, commands},
};
use prism_game::panels::escape;
use prism_game::tools::TOOLS;
use web_sys::Element;

use crate::{app::App, page, storage};

fn option(value: &str, label: &str) -> String {
    format!(
        r#"<option value="{}">{}</option>"#,
        escape(value),
        escape(label)
    )
}

impl App {
    pub fn show_current_binding(&self) {
        let action = page::value("#binding-action");
        page::set_value(
            "#binding-key",
            self.bindings
                .choices()
                .get(&action)
                .map_or("Default", String::as_str),
        );
    }

    pub fn apply_binding(&mut self, reset: bool) {
        if reset {
            self.bindings = Bindings::default();
        } else if let Err(message) = self.bindings.assign(
            &page::value("#binding-action"),
            &page::value("#binding-key"),
        ) {
            page::write("#binding-result", message);
            return;
        }
        let saved = storage::keep_bindings(&self.bindings);
        self.write_bindings();
        self.show_binding_hints();
        page::write(
            "#binding-result",
            if !saved {
                "Applied for this session only: browser storage is unavailable."
            } else if reset {
                "Default shortcuts restored."
            } else {
                "Shortcut saved."
            },
        );
    }

    pub fn write_bindings(&self) {
        let Some(actions) = page::find::<Element>("#binding-action") else {
            return;
        };
        if actions.child_element_count() == 0 {
            actions.set_inner_html(
                &commands()
                    .map(|(id, label)| option(id, label))
                    .collect::<String>(),
            );
            if let Some(select) = page::find::<Element>("#binding-key") {
                let mut html = option("Default", "Default shortcut");
                html += &option("Unassigned", "No shortcut");
                for key in alternatives() {
                    html += &option(&key, &key);
                }
                select.set_inner_html(&html);
            }
        }
        self.show_current_binding();
        let Some(list) = page::find::<Element>("[data-keys]") else {
            return;
        };
        let mut html = String::new();
        for section in keys::list() {
            html += &format!("<section><h3>{}</h3><dl>", escape(section.title));
            for (key, label) in section.keys {
                let entries = match (section.title, label) {
                    ("Map", "Move")
                        if ["west", "east", "north", "south"]
                            .iter()
                            .any(|id| self.bindings.choices().contains_key(*id)) =>
                    {
                        vec![
                            ("west", "ArrowLeft", "Move left"),
                            ("east", "ArrowRight", "Move right"),
                            ("north", "ArrowUp", "Move up"),
                            ("south", "ArrowDown", "Move down"),
                        ]
                    }
                    ("Panels", _) => vec![(
                        keys::PANELS
                            .iter()
                            .find(|id| id.eq_ignore_ascii_case(label))
                            .copied()
                            .unwrap_or(""),
                        key.as_str(),
                        label,
                    )],
                    _ => vec![(
                        commands()
                            .find(|(_, name)| *name == label)
                            .map_or("", |(id, _)| id),
                        key.as_str(),
                        label,
                    )],
                };
                for (id, default, label) in entries {
                    let key = self
                        .bindings
                        .choices()
                        .get(id)
                        .map_or(default, String::as_str);
                    html += &format!(
                        "<div><dt><kbd>{}</kbd></dt><dd>{}</dd></div>",
                        escape(key),
                        escape(label)
                    );
                }
            }
            html += "</dl></section>";
        }
        list.set_inner_html(&html);
    }

    pub fn show_binding_hints(&self) {
        for (id, default) in [
            ("left-turn", "Q"),
            ("right-turn", "E"),
            ("pause", "Space"),
            ("help", "?"),
        ] {
            let value = self
                .bindings
                .choices()
                .get(id)
                .map_or(default, String::as_str);
            page::write(&format!(r#"[data-binding-hint="{id}"]"#), value);
        }
        let pause = self
            .bindings
            .choices()
            .get("pause")
            .map_or("Space", String::as_str);
        let pause_help = if pause == "Unassigned" {
            "Pause the simulation.".to_owned()
        } else {
            format!("Pause the simulation. {pause} toggles playback when no control has focus.")
        };
        page::write("#speed-help-0", &pause_help);
        if let Some(button) = page::find::<Element>(r#"button[data-speed="0"]"#) {
            let _ = button.set_attribute("data-tooltip", &format!("Pause. {pause_help}"));
        }
        if let Some(search) = page::find::<Element>(r#"button[data-dock-tab="search"]"#) {
            let key = self
                .bindings
                .choices()
                .get("search")
                .map_or("/", String::as_str);
            let prefix = "Search for tools, panels, map layers and what is on the map";
            let tooltip = if key == "Unassigned" {
                let _ = search.remove_attribute("aria-keyshortcuts");
                format!("{prefix}. Activate again to close it.")
            } else {
                let _ = search.set_attribute("aria-keyshortcuts", key);
                format!("{prefix} ({key}). Activate again to close it.")
            };
            let _ = search.set_attribute("data-tooltip", &tooltip);
        }
        for tool in TOOLS {
            let Some(button) =
                page::find::<Element>(&format!(r#"button[data-tool="{}"]"#, tool.id))
            else {
                continue;
            };
            let key = self
                .bindings
                .choices()
                .get(tool.id)
                .cloned()
                .unwrap_or_else(|| tool.key.to_string());
            let label = format!("{} ({key})", tool.label);
            if let Some(hint) = page::find_in::<Element>(&button, "kbd") {
                page::write_to(&hint, &key);
            }
            let _ = button.set_attribute("aria-label", &label);
            if let Some(old) = button.get_attribute("data-tooltip")
                && let Some((_, desc)) = old.split_once("). ")
            {
                let _ = button.set_attribute("data-tooltip", &format!("{label}. {desc}"));
            }
        }
    }
}
