//! Cities as files that players keep where they like. The page reads and writes them.

use prism_city::city::City;

use crate::panels::escape;
use crate::slots::{AUTOSAVE, About, told};

/// Larger files are not read at all, in bytes.
pub const LARGEST_FILE: f64 = 32.0 * 1024.0 * 1024.0;
/// What is in a file must not be larger than this once it is unpacked.
pub const LARGEST_CITY: usize = 128 * 1024 * 1024;
/// How packed bytes begin.
const PACKED: [u8; 2] = [0x1f, 0x8b];
pub const TOO_LARGE: &str = "This file is too large for a city.";

/// Where a city that becomes a file comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source<'a> {
    Map,
    Slot(&'a str),
    /// What the player did.
    Recording,
}

/// Whether bytes are packed, whatever the file is called.
pub fn is_packed(bytes: &[u8]) -> bool {
    bytes.starts_with(&PACKED)
}

/// What the file is called. `tick` is that of the city, if it is known.
pub fn name(source: Source, tick: Option<u64>, is_packed: bool) -> String {
    let place = match source {
        Source::Map => String::new(),
        Source::Recording => "-recording".to_owned(),
        Source::Slot(AUTOSAVE) => "-autosave".to_owned(),
        Source::Slot(slot) => format!("-slot-{slot}"),
    };
    let tick = tick.map(|it| format!("-tick-{it}")).unwrap_or_default();
    let end = if is_packed { ".gz" } else { "" };
    format!("civic-foundry{place}{tick}.json{end}")
}

/// Asks whether a city from a file replaces one with progress that was not saved.
pub fn question(file: &str, city: &City) -> String {
    let button = |id: &str, label: &str| {
        format!(r#"<button type="button" data-file-do="{id}">{label}</button>"#)
    };
    format!(
        "<p><strong>{}</strong> {}</p><p><em>Open this city? What you have not saved is lost.</em></p>{}{}",
        escape(file),
        escape(&told(About::of(city, 0.0))),
        button("open", "Open it"),
        button("keep", "Keep playing")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_say_where_a_city_comes_from() {
        assert_eq!(
            name(Source::Map, Some(2_692), true),
            "civic-foundry-tick-2692.json.gz"
        );
        assert_eq!(
            name(Source::Slot("2"), Some(70), true),
            "civic-foundry-slot-2-tick-70.json.gz"
        );
        assert_eq!(
            name(Source::Slot(AUTOSAVE), Some(70), false),
            "civic-foundry-autosave-tick-70.json"
        );
        // Nobody knows what is in it, but it may still open.
        assert_eq!(
            name(Source::Slot("3"), None, true),
            "civic-foundry-slot-3.json.gz"
        );
    }

    #[test]
    fn packed_files_are_known_by_what_is_in_them() {
        assert!(is_packed(&[0x1f, 0x8b, 8]));
        for other in [&b"{\"format\""[..], &[0x1f], &[]] {
            assert!(!is_packed(other));
        }
    }

    #[test]
    fn players_see_the_city_before_it_replaces_theirs() {
        let city = City::living().ok().unwrap();
        let html = question("<b>my city</b>.json", &city);
        assert!(html.contains("&lt;b&gt;my city&lt;/b&gt;.json"), "{html}");
        assert!(html.contains(" citizens · $"), "{html}");
        assert!(html.contains("What you have not saved is lost."), "{html}");
        assert_eq!(html.matches("<button").count(), 2);
        assert!(html.contains(r#"data-file-do="open""#));
        assert!(html.contains(r#"data-file-do="keep""#));
    }
}
