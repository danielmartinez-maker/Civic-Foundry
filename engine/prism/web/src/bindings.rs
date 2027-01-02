//! A native-control shortcut editor. All dispatch still goes through the existing game actions.
use prism_game::keys::{
    self,
    bindings::{Bindings, alternatives, commands},
};
use prism_game::panels::escape;
use prism_game::tools::TOOLS;
use web_sys::Element;

use crate::{app::App, binding_language, page, storage, tutorial_language::Language};

fn option(value: &str, label: &str) -> String {
    format!(
        r#"<option value="{}">{}</option>"#,
        escape(value),
        escape(label)
    )
}

impl App {
    pub fn show_binding_language(&self) {
        let language = self.binding_language;
        let entry = r#"#city-menu [data-do="keys"]"#;
        if let Some(button) = page::find::<Element>(entry) {
            page::set_attribute(&button, "lang", language.id());
        }
        page::write(
            entry,
            language.pick("Show all keys", "Mostrar todos los atajos"),
        );
        if let Some(dialog) = page::find::<Element>("#keys") {
            page::set_attribute(&dialog, "lang", language.id());
        }
        page::set_value("#binding-language", language.id());
        for (selector, english, spanish) in [
            ("#keys-title", "Keys", "Atajos de teclado"),
            (r#"#keys [data-do="close-keys"]"#, "Close", "Cerrar"),
            (
                "#keys summary",
                "Change keyboard shortcuts",
                "Cambiar atajos de teclado",
            ),
            (
                "#keys .binding-editor > p:first-of-type",
                "Choose an action and a shortcut. Free an occupied key by changing its current action first. Tab, Enter, Esc, Shift + arrows and system shortcuts stay fixed.",
                "Elige una acción y un atajo. Para liberar una tecla ocupada, cambia primero su acción actual. Tab, Intro, Esc, Mayús + flechas y los atajos del sistema no cambian.",
            ),
            (r#"#keys label[for="binding-action"]"#, "Action", "Acción"),
            (r#"#keys label[for="binding-key"]"#, "Shortcut", "Atajo"),
            (
                r#"#keys [data-do="apply-binding"]"#,
                "Apply shortcut",
                "Aplicar atajo",
            ),
            (
                r#"#keys [data-do="reset-bindings"]"#,
                "Restore all defaults",
                "Restaurar todos los valores predeterminados",
            ),
        ] {
            page::write(selector, language.pick(english, spanish));
        }
    }

    pub fn choose_binding_language(&mut self, id: &str) {
        let action = page::value("#binding-action");
        let chord = page::value("#binding-key");
        self.binding_language = Language::from_id(id);
        storage::keep_binding_language(self.binding_language);
        if let Some(actions) = page::find::<Element>("#binding-action") {
            actions.set_inner_html("");
        }
        self.write_bindings();
        page::set_value("#binding-action", &action);
        self.show_current_binding();
        if !chord.is_empty() {
            page::set_value("#binding-key", &chord);
        }
        page::write("#binding-result", "");
    }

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
            page::write(
                "#binding-result",
                binding_language::label(self.binding_language, message),
            );
            return;
        }
        let saved = storage::keep_bindings(&self.bindings);
        self.write_bindings();
        self.show_binding_hints();
        let language = self.binding_language;
        page::write(
            "#binding-result",
            if !saved {
                language.pick(
                    "Applied for this session only: browser storage is unavailable.",
                    "Aplicado solo en esta sesión: el almacenamiento del navegador no está disponible.",
                )
            } else if reset {
                language.pick(
                    "Default shortcuts restored.",
                    "Atajos predeterminados restaurados.",
                )
            } else {
                language.pick("Shortcut saved.", "Atajo guardado.")
            },
        );
    }

    pub fn write_bindings(&self) {
        self.show_binding_language();
        let language = self.binding_language;
        let Some(actions) = page::find::<Element>("#binding-action") else {
            return;
        };
        if actions.child_element_count() == 0 {
            actions.set_inner_html(
                &commands()
                    .map(|(id, label)| option(id, binding_language::label(language, label)))
                    .collect::<String>(),
            );
            if let Some(select) = page::find::<Element>("#binding-key") {
                let mut html = option(
                    "Default",
                    language.pick("Default shortcut", "Atajo predeterminado"),
                );
                html += &option("Unassigned", language.pick("No shortcut", "Sin atajo"));
                for key in alternatives() {
                    html += &option(&key, &binding_language::chord(language, &key));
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
            html += &format!(
                "<section><h3>{}</h3><dl>",
                escape(binding_language::label(language, section.title))
            );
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
                        escape(&binding_language::chord(language, key)),
                        escape(binding_language::label(language, label))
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
