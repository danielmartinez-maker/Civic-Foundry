//! The order the game puts identifiers in.
//!
//! The game sorts them with JavaScript's `localeCompare`, which is not byte
//! order: `|` comes before `1`, and case only breaks ties. The order decides
//! which parcel is on the left of a shared edge, so it has to be the same here.

use std::cmp::Ordering;

/// Printable ASCII in root-collation order. The two cases of a letter share a rank.
const RANKED: &[u8] = b" _-,;:!?.'\"()[]{}@*/\\&#%`^+<=>|~$0123456789abcdefghijklmnopqrstuvwxyz";

/// Orders two identifiers as `left.localeCompare(right)` does for ASCII text.
///
/// Characters outside ASCII sort after it by code point. The game never makes
/// such identifiers.
#[must_use]
pub fn compare_ids(left: &str, right: &str) -> Ordering {
    let ranks = |text: &str| text.chars().filter_map(rank).collect::<Vec<_>>();
    let (left, right) = (ranks(left), ranks(right));
    left.iter()
        .map(|(letter, _)| letter)
        .cmp(right.iter().map(|(letter, _)| letter))
        .then_with(|| {
            left.iter()
                .map(|(_, upper)| upper)
                .cmp(right.iter().map(|(_, upper)| upper))
        })
}

/// The distinct identifiers in game order.
#[must_use]
pub fn distinct_ids<'a>(ids: impl IntoIterator<Item = &'a String>) -> Vec<String> {
    let mut ids: Vec<String> = ids.into_iter().cloned().collect();
    ids.sort_unstable();
    ids.dedup();
    ids.sort_by(|left, right| compare_ids(left, right));
    ids
}

fn rank(character: char) -> Option<(u32, bool)> {
    if !character.is_ascii() {
        return Some((u32::from(character), false));
    }
    let lower = character.to_ascii_lowercase();
    let position = RANKED
        .iter()
        .position(|&ranked| char::from(ranked) == lower)?;
    Some((
        u32::try_from(position).ok()?,
        character.is_ascii_uppercase(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follows_the_order_node_gives_for_locale_compare() {
        let sorted = [
            "", "_", "-", ",", ":", ":1", ".", "+", "|", "1", "10", "2", "a", "A", "ab", "aB",
            "Ab", "AB", "ac", "b", "B", "é",
        ];
        for (index, left) in sorted.iter().enumerate() {
            for (other, right) in sorted.iter().enumerate() {
                assert_eq!(
                    compare_ids(left, right),
                    index.cmp(&other),
                    "{left} {right}"
                );
            }
        }
    }
}
