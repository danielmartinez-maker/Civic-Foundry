//! Which pupils stay away from school, and why. Those who miss school learn less.

use prism_domain::attendance::SavedAttendance;
use prism_world::js_math::clamp01;

/// The share of pupils who stay at home on a usual day without any of the other reasons.
const CHANCE: f64 = 0.03;
/// How many of the pupils in poor households do besides.
const POOR: f64 = 0.2;
/// How many of those in families under stress do besides.
const STRESSED: f64 = 0.15;
/// How many poor pupils come back for a meal, of those who stay away as they are poor.
pub const MEALS_HELP: f64 = 0.6;
/// What meals for a pupil cost in a month.
pub const MEALS_COST: f64 = 40.0;

/// What school buses cost in a month for a pupil.
pub const BUSES_COST: f64 = 15.0;
/// How long the way to school takes with a bus, of what it does without.
pub const BY_BUS: f64 = 0.5;

/// How much pupils learn at home while schools are closed, of what they would at school.
pub const AT_HOME: f64 = 0.5;

/// Saved attendance that cannot be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidAttendance;

/// Why pupils stay at home.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    Chance,
    Poverty,
    Stress,
    Flu,
}

const REASONS: [Reason; 4] = [Reason::Chance, Reason::Poverty, Reason::Stress, Reason::Flu];

/// Those who live in a building. All but the pupils are shares from 0 to 1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Home {
    pub cell: usize,
    pub pupils: f64,
    pub poor: f64,
    pub stressed: f64,
    pub sick: f64,
}

/// How the city or a building does on a usual day.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Absence {
    pub pupils: f64,
    /// How many stay at home, for each of the reasons.
    away: [f64; 4],
}

impl Absence {
    fn include(&mut self, home: &Home, has_meals: bool) {
        let left = if has_meals { 1.0 - MEALS_HELP } else { 1.0 };
        let shares = [
            CHANCE,
            POOR * home.poor * left,
            STRESSED * home.stressed,
            home.sick,
        ];
        self.pupils += home.pupils;
        // Those with the flu would stay away for nothing else.
        let well = 1.0 - clamp01(home.sick);
        for (at, (sum, share)) in self.away.iter_mut().zip(shares).enumerate() {
            let among = if at == 3 { 1.0 } else { well };
            *sum += home.pupils * among * clamp01(share);
        }
    }

    /// How many stay at home.
    pub fn away(&self) -> f64 {
        self.away.iter().fold(0.0, |sum, it| sum + it)
    }

    /// The share of all pupils who are at school.
    pub fn present(&self) -> f64 {
        if self.pupils > 0.0 {
            clamp01(1.0 - self.away() / self.pupils)
        } else {
            1.0
        }
    }

    /// Why pupils stay at home and which part each reason has. The most comes first.
    pub fn reasons(&self) -> Vec<(Reason, f64)> {
        let all = self.away();
        let parts = REASONS.into_iter().zip(self.away);
        let mut parts: Vec<_> = parts.filter(|it| it.1 > 0.0).collect();
        parts.sort_by(|a, b| b.1.total_cmp(&a.1));
        parts.into_iter().map(|it| (it.0, it.1 / all)).collect()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Attendance {
    has_meals: bool,
    has_buses: bool,
    present: f64,
    owed: f64,
}

impl Default for Attendance {
    /// Before anybody counted.
    fn default() -> Self {
        Self {
            has_meals: false,
            has_buses: false,
            present: 1.0,
            owed: 0.0,
        }
    }
}

impl Attendance {
    pub(crate) fn load(saved: Option<SavedAttendance>) -> Result<Self, InvalidAttendance> {
        let Some(saved) = saved else {
            return Ok(Self::default());
        };
        let is_valid =
            (0.0..=1.0).contains(&saved.present) && saved.owed.is_finite() && saved.owed >= 0.0;
        is_valid
            .then_some(Self {
                has_meals: saved.meals,
                has_buses: saved.buses,
                present: saved.present,
                owed: saved.owed,
            })
            .ok_or(InvalidAttendance)
    }

    pub(crate) fn saved(&self) -> Option<SavedAttendance> {
        (*self != Self::default()).then_some(SavedAttendance {
            meals: self.has_meals,
            buses: self.has_buses,
            present: self.present,
            owed: self.owed,
        })
    }

    pub fn has_meals(&self) -> bool {
        self.has_meals
    }

    pub(crate) fn offer_meals(&mut self, offered: bool) {
        self.has_meals = offered;
    }

    pub fn has_buses(&self) -> bool {
        self.has_buses
    }

    pub(crate) fn run_buses(&mut self, has_buses: bool) {
        self.has_buses = has_buses;
    }

    /// How long the way to school takes, of what it does without buses.
    pub(crate) fn way_to_school(&self) -> f64 {
        if self.has_buses { BY_BUS } else { 1.0 }
    }

    /// The share of the pupils who were at school in the last month.
    pub fn present(&self) -> f64 {
        self.present
    }

    /// What the treasury has not paid yet.
    pub fn owed(&self) -> f64 {
        self.owed
    }

    /// Hands over the bill.
    pub(crate) fn settle(&mut self) -> f64 {
        std::mem::take(&mut self.owed)
    }

    pub(crate) fn report<'a>(&self, homes: impl IntoIterator<Item = &'a Home>) -> Absence {
        let mut all = Absence::default();
        for home in homes {
            all.include(home, self.has_meals);
        }
        all
    }

    /// The end of a month. So many pupils have a seat at a school. If schools are closed,
    /// they learn at home, and there are no meals and buses.
    pub(crate) fn advance(&mut self, homes: &[Home], enrolled: f64, is_closed: bool) {
        self.present = self.report(homes).present();
        if is_closed {
            self.present *= AT_HOME;
            return;
        }
        if self.has_meals {
            self.owed += enrolled * MEALS_COST;
        }
        if self.has_buses {
            self.owed += enrolled * BUSES_COST;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn home() -> Home {
        Home {
            cell: 3,
            pupils: 10.0,
            ..Home::default()
        }
    }

    #[test]
    fn poverty_stress_and_flu_keep_pupils_at_home() {
        let schools = Attendance::default();
        let present = |home: Home| schools.report([&home]).present();
        let usual = present(home());
        assert!((usual - (1.0 - CHANCE)).abs() < 1e-12);
        for worse in [
            Home {
                poor: 0.5,
                ..home()
            },
            Home {
                stressed: 0.5,
                ..home()
            },
            Home {
                sick: 0.5,
                ..home()
            },
        ] {
            assert!(present(worse) < usual - 0.05);
        }
        let worst = Home {
            poor: 1.0,
            stressed: 1.0,
            sick: 1.0,
            ..home()
        };
        assert_eq!(present(worst), 0.0);
        assert_eq!(schools.report([]).present(), 1.0);
    }

    #[test]
    fn meals_bring_poor_pupils_back_for_money() {
        let homes = [Home {
            poor: 1.0,
            ..home()
        }];
        let mut without = Attendance::default();
        let mut with = Attendance::default();
        with.offer_meals(true);
        for schools in [&mut without, &mut with] {
            schools.advance(&homes, 8.0, false);
        }
        let back = with.present() - without.present();
        assert!((back - POOR * MEALS_HELP).abs() < 1e-12);
        assert_eq!(without.owed(), 0.0);
        assert_eq!(with.settle(), 8.0 * MEALS_COST);
        assert_eq!(with.owed(), 0.0);
        let open = with.present();
        with.advance(&homes, 8.0, true);
        assert_eq!((with.present(), with.owed()), (open * AT_HOME, 0.0));
    }

    #[test]
    fn reasons_add_up_and_the_worst_is_first() {
        let home = Home {
            poor: 1.0,
            stressed: 0.1,
            ..home()
        };
        let reasons = Attendance::default().report([&home]).reasons();
        assert_eq!(reasons[0].0, Reason::Poverty);
        assert_eq!(reasons.len(), 3);
        let all = reasons.iter().fold(0.0, |sum, it| sum + it.1);
        assert!((all - 1.0).abs() < 1e-12);
        assert!(Absence::default().reasons().is_empty());
    }
}
