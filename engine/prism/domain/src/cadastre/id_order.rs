//! The order the game puts identifiers in.
//!
//! The game sorts them with JavaScript's `localeCompare`, which is not byte
//! order: `|` comes before `1`, and case only breaks ties. The order decides
//! which parcel is on the left of a shared edge, so it has to be the same here.

use std::cmp::Ordering;

/// Printable ASCII in root-collation order. The two cases of a letter share a rank.
const RANKED: &[u8] = b" _-,;:!?.'\"()[]{}@*/\\&#%`^+<=>|~$0123456789abcdefghijklmnopqrstuvwxyz";

/// How much is added to a rank, so that no rank is the end of a name.
const FIRST_RANK: u32 = 1;

/// The rank of each ASCII character that has one.
const RANKS: [Option<u32>; 128] = {
    let mut ranks = [None; 128];
    let mut rank = 0;
    while rank < RANKED.len() {
        let character = RANKED[rank];
        ranks[character as usize] = Some(rank as u32);
        ranks[character.to_ascii_uppercase() as usize] = Some(rank as u32);
        rank += 1;
    }
    ranks
};

/// Sorts identifiers as `compare_ids` does.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct IdKey(Vec<u32>);

/// A sort key that puts ASCII identifiers in `localeCompare` order.
///
/// Characters outside ASCII sort after it by code point. The game never makes
/// such identifiers.
#[must_use]
pub fn id_key(id: &str) -> IdKey {
    let ranks = ranks(id).map(|rank| rank + FIRST_RANK);
    let cases = cases(id).map(u32::from);
    let mut key = Vec::with_capacity(2 * id.len() + 1);
    key.extend(ranks.chain([0]).chain(cases));
    IdKey(key)
}

/// Orders two identifiers as `left.localeCompare(right)` does.
#[must_use]
pub fn compare_ids(left: &str, right: &str) -> Ordering {
    ranks(left)
        .cmp(ranks(right))
        .then_with(|| cases(left).cmp(cases(right)))
}

/// The distinct identifiers in game order.
#[must_use]
pub fn distinct_ids<'a>(ids: impl IntoIterator<Item = &'a String>) -> Vec<String> {
    let mut ids: Vec<String> = ids.into_iter().cloned().collect();
    ids.sort_unstable();
    ids.dedup();
    ids.sort_by_cached_key(|id| id_key(id));
    ids
}

fn ranks(id: &str) -> impl Iterator<Item = u32> {
    id.chars().filter_map(rank)
}

/// Whether each character that counts is a capital.
fn cases(id: &str) -> impl Iterator<Item = bool> {
    let counted = id.chars().filter(|&character| rank(character).is_some());
    counted.map(|character| character.is_ascii_uppercase())
}

fn rank(character: char) -> Option<u32> {
    let code = u32::from(character);
    RANKS.get(code as usize).copied().unwrap_or(Some(code))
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
                assert_eq!(id_key(left).cmp(&id_key(right)), index.cmp(&other));
            }
        }
    }
}
