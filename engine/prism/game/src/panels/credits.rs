//! What the game is made of: who made its pictures, and the libraries and code of others.

use super::escape;

/// The pictures in the first line, then code of others, and libraries by their terms.
/// `tests/asset_register.test.mjs` compares it with the register.
const CREDITS: &str = include_str!("credits.txt");

pub fn html() -> String {
    let mut lines = CREDITS.lines().map(escape);
    let pictures = lines.next().unwrap_or_default();
    let others = lines.map(|it| format!("<li>{it}</li>"));
    format!(
        r#"<p class="legend">{pictures}</p><p class="legend">It is built with code of others:</p><ul class="legend">{}</ul>"#,
        others.collect::<String>()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn players_read_whose_work_is_in_the_game() {
        let text = html();
        assert!(text.contains("were made for it"), "{text}");
        assert!(text.contains("Angus Johnson and Jeremy Tribby (BSL-1.0)</li>"));
        assert!(text.contains("<li>MIT OR Apache-2.0: ") && text.contains("serde_json"));
    }
}
