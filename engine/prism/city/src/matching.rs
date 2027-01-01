//! Matches those who look for something with places that have limited room: people with
//! facilities, and firms with people who look for work.
//!
//! Of all pairs that are still possible, the one that costs the least comes first. So nobody gets
//! more than there is, and no two could change with each other so that both are better off: whoever
//! wants to change finds that the other side already has somebody who costs no more. Without
//! ties there is just one such result, whatever the order in which everyone is asked.

use std::cmp::Ordering;
use std::collections::BinaryHeap;

/// What a seeker turns to next.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Pair {
    cost: f64,
    place: usize,
    seeker: usize,
}

impl Eq for Pair {}

impl Ord for Pair {
    /// The pair that costs the least is the greatest, for a heap. Among equal ones, the first
    /// place comes first, then the first seeker.
    fn cmp(&self, other: &Self) -> Ordering {
        let places = |it: &Self| (it.place, it.seeker);
        let by_cost = other.cost.total_cmp(&self.cost);
        by_cost.then_with(|| places(other).cmp(&places(self)))
    }
}

impl PartialOrd for Pair {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Lets seekers have what they need, the pairs that cost the least first.
///
/// `next` tells the cost and the number of the place that a seeker turns to next, or nothing if
/// they are done or no place is left. It must cost no less than the one before. Among pairs that
/// cost the same, small numbers come first; a caller who knows the place anyway can use any
/// number for that. `settle` gets the seeker and that number, and lets the seeker have what is
/// left there.
pub(crate) fn match_all<T>(
    state: &mut T,
    seekers: impl Iterator<Item = usize>,
    next: impl Fn(&mut T, usize) -> Option<(f64, usize)>,
    settle: impl Fn(&mut T, usize, usize),
) {
    let first = seekers.filter_map(|seeker| Some((seeker, next(state, seeker)?)));
    let first = first.collect();
    match_from(state, first, next, settle);
}

/// The same when it is known what each seeker turns to first.
pub(crate) fn match_from<T>(
    state: &mut T,
    first: Vec<(usize, (f64, usize))>,
    next: impl Fn(&mut T, usize) -> Option<(f64, usize)>,
    settle: impl Fn(&mut T, usize, usize),
) {
    let pair = |(seeker, (cost, place))| Pair {
        cost,
        place,
        seeker,
    };
    let mut pairs: BinaryHeap<_> = first.into_iter().map(pair).collect();
    while let Some(Pair { place, seeker, .. }) = pairs.pop() {
        settle(state, seeker, place);
        pairs.extend(next(state, seeker).map(|found| pair((seeker, found))));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use prism_world::random::SeededRandom;

    struct Town {
        /// By seeker, the places by cost.
        lists: Vec<Vec<(f64, usize)>>,
        asked: Vec<usize>,
        wants: Vec<u32>,
        room: Vec<u32>,
        /// By seeker and place.
        given: Vec<Vec<u32>>,
    }

    fn town(random: &mut SeededRandom, seekers: usize, places: usize) -> Town {
        let list = |random: &mut SeededRandom| {
            let mut list = Vec::new();
            for place in 0..places {
                if random.next_below(4) > 0 {
                    list.push((random.next_f64(), place));
                }
            }
            list.sort_by(|a, b| a.0.total_cmp(&b.0));
            list
        };
        Town {
            lists: (0..seekers).map(|_| list(random)).collect(),
            asked: vec![0; seekers],
            wants: (0..seekers).map(|_| random.next_below(6) as u32).collect(),
            room: (0..places).map(|_| random.next_below(9) as u32).collect(),
            given: vec![vec![0; places]; seekers],
        }
    }

    fn play(town: &mut Town, order: impl Iterator<Item = usize>) {
        match_all(
            town,
            order,
            |town, seeker| {
                let found = town.lists[seeker].get(town.asked[seeker]).copied();
                town.asked[seeker] += 1;
                found.filter(|_| town.wants[seeker] > 0)
            },
            |town, seeker, place| {
                let count = town.wants[seeker].min(town.room[place]);
                town.wants[seeker] -= count;
                town.room[place] -= count;
                town.given[seeker][place] += count;
            },
        );
    }

    #[test]
    fn nobody_gets_too_much_or_could_change_so_that_both_gain() {
        let mut random = SeededRandom::new(7);
        let mut short = 0;
        for _ in 0..300 {
            let seekers = 1 + random.next_below(8);
            let places = 1 + random.next_below(6);
            let mut town = town(&mut random, seekers, places);
            let (wants, room) = (town.wants.clone(), town.room.clone());
            play(&mut town, 0..seekers);
            for place in 0..places {
                let given: u32 = town.given.iter().map(|it| it[place]).sum();
                assert_eq!(given + town.room[place], room[place]);
            }
            let got = town.given.iter().map(|it| it.iter().sum::<u32>());
            let all: Vec<_> = got.zip(&town.wants).map(|(got, left)| got + left).collect();
            assert_eq!(all, wants);
            let cost = |seeker: usize, place: usize| {
                let mut list = town.lists[seeker].iter();
                list.find(|it| it.1 == place).map(|it| it.0)
            };
            // The most that a seeker or a place puts up with now.
            let of_seeker = |seeker: usize| {
                if town.wants[seeker] > 0 {
                    return f64::INFINITY;
                }
                let has = (0..places).filter(|&place| town.given[seeker][place] > 0);
                has.filter_map(|place| cost(seeker, place))
                    .fold(0.0, f64::max)
            };
            let of_place = |place: usize| {
                if town.room[place] > 0 {
                    return f64::INFINITY;
                }
                let has = (0..seekers).filter(|&seeker| town.given[seeker][place] > 0);
                has.filter_map(|seeker| cost(seeker, place))
                    .fold(0.0, f64::max)
            };
            short += town.wants.iter().filter(|&&it| it > 0).count();
            for seeker in 0..seekers {
                for place in 0..places {
                    if let Some(cost) = cost(seeker, place) {
                        let both_gain = cost < of_seeker(seeker) && cost < of_place(place);
                        assert!(!both_gain, "{seeker} and {place}");
                    }
                }
            }
        }
        assert!(short > 100, "some places must be full");
    }

    #[test]
    fn the_order_in_which_seekers_are_asked_does_not_matter() {
        let mut random = SeededRandom::new(8);
        for _ in 0..100 {
            let mut a = town(&mut random, 7, 5);
            let mut b = Town {
                lists: a.lists.clone(),
                asked: a.asked.clone(),
                wants: a.wants.clone(),
                room: a.room.clone(),
                given: a.given.clone(),
            };
            play(&mut a, 0..7);
            play(&mut b, (0..7).rev());
            assert_eq!(a.given, b.given);
        }
    }
}
