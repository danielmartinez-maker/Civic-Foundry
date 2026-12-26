//! What weighs on a household, and how much. Nothing here is saved, as all of it follows
//! from what the city measures.

use prism_world::js_math::clamp01;

/// Something that puts households under stress.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Strain {
    /// Little is left after paying for the home.
    Money,
    /// They owe for their home.
    Debt,
    /// Many look for work.
    Work,
    /// It is hard to get around.
    Travel,
    /// Help, doctors or schools are missing.
    Services,
    /// Power or water fail.
    Supply,
    /// Streets nearby are loud.
    Noise,
    /// The air is dirty.
    Air,
}

/// In the order in which they are declared.
pub const STRAINS: [Strain; 8] = [
    Strain::Money,
    Strain::Debt,
    Strain::Work,
    Strain::Travel,
    Strain::Services,
    Strain::Supply,
    Strain::Noise,
    Strain::Air,
];

/// How much of the highest level each can cause. All together are 1.
const WEIGHTS: [f64; 8] = [0.3, 0.15, 0.15, 0.1, 0.1, 0.1, 0.05, 0.05];
/// Below this level nobody is under stress, and from `UNBEARABLE` on everyone is.
const BEARABLE: f64 = 0.2;
const UNBEARABLE: f64 = 0.6;
/// What the best parks and an open library nearby take away.
pub const PARKS_HELP: f64 = 0.2;
pub const LIBRARY_HELPS: f64 = 0.1;
/// Households worry half as much about money with savings for this many months.
const MONTHS_SAVED: f64 = 3.0;
/// More debt than for this many months at home is not worse.
const MONTHS_OWED: f64 = 3.0;

/// How much more often those under stress need a doctor.
pub const MORE_PATIENTS: f64 = 0.5;
/// The share of children whom those under stress do not have.
pub const FEWER_BIRTHS: f64 = 0.5;

/// Households under stress, and why.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stress {
    pub households: f64,
    pub people: f64,
    pub stressed_households: f64,
    pub stressed_people: f64,
    /// How much each strain adds to the levels of all households, as in `STRAINS`.
    causes: [f64; 8],
}

impl Stress {
    /// The share of the households, from 0 to 1.
    pub fn share(&self) -> f64 {
        if self.households > 0.0 {
            self.stressed_households / self.households
        } else {
            0.0
        }
    }

    /// The strains and their part in the stress, the worst first. All parts are 1 together.
    pub fn causes(&self) -> Vec<(Strain, f64)> {
        let total = self.causes.iter().fold(0.0, |sum, it| sum + it);
        let causes = STRAINS.into_iter().zip(self.causes);
        let mut causes: Vec<_> = causes
            .filter(|it| it.1 > 0.0)
            .map(|(strain, it)| (strain, it / total))
            .collect();
        causes.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        causes
    }

    /// The share of the usual births.
    pub(crate) fn births(&self) -> f64 {
        1.0 - FEWER_BIRTHS * self.share()
    }

    pub(crate) fn include(&mut self, other: &Self) {
        self.households += other.households;
        self.people += other.people;
        self.stressed_households += other.stressed_households;
        self.stressed_people += other.stressed_people;
        for (sum, it) in self.causes.iter_mut().zip(other.causes) {
            *sum += it;
        }
    }

    /// Adds households with so many people each. `strains` go from 0 to 1, as in `STRAINS`,
    /// and `relief` is the share that places nearby take away.
    pub(crate) fn add(&mut self, households: f64, size: f64, strains: [f64; 8], relief: f64) {
        let parts = strains.iter().zip(WEIGHTS);
        let parts = parts.map(|(strain, weight)| clamp01(*strain) * weight * (1.0 - relief));
        let mut level = 0.0;
        for (sum, part) in self.causes.iter_mut().zip(parts) {
            level += part;
            *sum += households * part;
        }
        let stressed = households * share_at(level);
        self.households += households;
        self.people += households * size;
        self.stressed_households += stressed;
        self.stressed_people += stressed * size;
    }
}

/// The share of households with this level who are under stress.
fn share_at(level: f64) -> f64 {
    clamp01((level - BEARABLE) / (UNBEARABLE - BEARABLE))
}

/// How much money weighs on a household that has `left` in a month after paying `cost` for
/// its home, and that needs `needs`.
pub(crate) fn money(left: f64, needs: f64, savings: f64, cost: f64) -> f64 {
    let cushion = clamp01(savings / (MONTHS_SAVED * (cost + needs)));
    clamp01(1.0 - left / (2.0 * needs)) * (1.0 - cushion / 2.0)
}

/// How much a debt weighs on a household that pays `cost` for its home.
pub(crate) fn debt(owed: f64, cost: f64) -> f64 {
    if owed > 0.0 && cost > 0.0 {
        clamp01(owed / (MONTHS_OWED * cost))
    } else {
        0.0
    }
}

/// What places nearby take away. Both go from 0 to 1.
pub(crate) fn relief(parks: f64, library: f64) -> f64 {
    PARKS_HELP * clamp01(parks) + LIBRARY_HELPS * clamp01(library)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(strains: [f64; 8], relief: f64) -> Stress {
        let mut stress = Stress::default();
        stress.add(10.0, 2.0, strains, relief);
        stress
    }

    #[test]
    fn small_worries_are_bearable_and_many_are_not() {
        assert_eq!(of([0.0; 8], 0.0).share(), 0.0);
        assert_eq!(of([0.19; 8], 0.0).share(), 0.0);
        assert!(of([1.0; 8], 0.3).share() == 1.0);
        let some = of([0.4; 8], 0.0);
        assert!((some.share() - 0.5).abs() < 1e-9);
        assert_eq!(some.stressed_people, some.stressed_households * 2.0);
        assert!(of([0.4; 8], relief(1.0, 1.0)).share() < some.share());
        assert_eq!(Stress::default().share(), 0.0);
    }

    #[test]
    fn the_worst_cause_comes_first() {
        let causes = of([0.1, 0.0, 1.0, 0.0, 0.0, 0.0, 0.2, 0.0], 0.0).causes();
        let order: Vec<_> = causes.iter().map(|it| it.0).collect();
        assert_eq!(order, [Strain::Work, Strain::Money, Strain::Noise]);
        let sum = causes.iter().fold(0.0, |sum, it| sum + it.1);
        assert!((sum - 1.0).abs() < 1e-9);
        assert!(Stress::default().causes().is_empty());
    }

    #[test]
    fn savings_calm_and_debts_do_not() {
        assert_eq!(money(600.0, 300.0, 0.0, 500.0), 0.0);
        assert_eq!(money(-50.0, 300.0, 0.0, 500.0), 1.0);
        assert_eq!(money(300.0, 300.0, 0.0, 500.0), 0.5);
        assert_eq!(money(300.0, 300.0, 1e6, 500.0), 0.25);
        assert_eq!(debt(0.0, 500.0), 0.0);
        assert_eq!(debt(750.0, 500.0), 0.5);
        assert_eq!(debt(9_000.0, 500.0), 1.0);
        assert_eq!(debt(100.0, 0.0), 0.0);
    }
}
