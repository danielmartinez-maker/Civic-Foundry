//! Illnesses that stay, such as asthma, diabetes or a weak heart: who gets them and why, and
//! who has them under control.

use std::collections::BTreeMap;

use prism_domain::long_illness::{SavedLongIllness, SavedPatients};
use prism_world::js_math::clamp01;
use prism_world::world::World;

/// The share of residents who have one in buildings that nobody counted yet.
pub const USUAL: f64 = 0.05;

/// The share of healthy people who get one in a month in clean air and without stress.
const FALL_ILL: f64 = 0.001;
// How much is added to that for these reasons, as multiples of it.
const AGE: f64 = 2.0;
const BAD_AIR: f64 = 3.0;
const STRESS: f64 = 2.0;
/// What the best parks nearby take away of all of it.
pub const PARKS_HELP: f64 = 0.25;
/// What check-ups take away of all of it, for those whom clinics reach.
pub const CHECKUPS_HELP: f64 = 0.4;
/// The share of the ill who get well, move away or die in a month.
const LEAVE: f64 = 0.02;

/// The share of the ill who know of it without check-ups. The others get no care.
const KNOWN: f64 = 0.6;
/// How much less the ill work if they get no care.
pub const LOST_WORK: f64 = 0.3;
/// How many more visits to a doctor each of the ill needs, compared to others.
pub const MORE_VISITS: f64 = 1.0;
/// What check-ups cost in a month for each resident whom clinics reach.
pub const COST_PER_HEAD: f64 = 0.5;

/// The share of the ill without care who have it under control with free medicines.
pub const MEDICINES_HELP: f64 = 0.4;
/// How many fewer of the additional visits the ill need with free medicines.
pub const FEWER_VISITS: f64 = 0.3;
/// What medicines cost in a month for each of the ill.
pub const MEDICINES_PRICE: f64 = 8.0;

/// Saved illness that cannot be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidLongIllness;

/// Why people fall ill.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    /// What nobody can change.
    Chance,
    Age,
    Air,
    Stress,
}

const REASONS: [Reason; 4] = [Reason::Chance, Reason::Age, Reason::Air, Reason::Stress];

/// Those who live in a building, and what makes them ill. All but the numbers of people are
/// from 0 to 1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Home {
    pub cell: usize,
    pub people: f64,
    pub workers: f64,
    pub seniors: f64,
    pub bad_air: f64,
    pub stress: f64,
    pub parks: f64,
    /// How well healthcare reaches them.
    pub care: f64,
}

impl Home {
    /// The share of the healthy who fall ill in a month, for each of the reasons.
    fn risks(&self, has_checkups: bool) -> [f64; 4] {
        let checked = if has_checkups {
            clamp01(self.care)
        } else {
            0.0
        };
        let left = (1.0 - PARKS_HELP * self.parks) * (1.0 - CHECKUPS_HELP * checked);
        let seniors = clamp01(self.seniors / self.people);
        let risks = [
            1.0,
            AGE * seniors,
            BAD_AIR * self.bad_air,
            STRESS * self.stress,
        ];
        risks.map(|it| FALL_ILL * it * left)
    }

    /// What check-ups cost there in a month.
    pub(crate) fn checkups_cost(&self) -> f64 {
        self.people * clamp01(self.care) * COST_PER_HEAD
    }

    /// The share of the ill who have it under control.
    fn controlled(&self, has_checkups: bool, has_medicines: bool) -> f64 {
        let treated = clamp01(self.care) * if has_checkups { 1.0 } else { KNOWN };
        if has_medicines {
            treated + (1.0 - treated) * MEDICINES_HELP
        } else {
            treated
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct LongIllness {
    has_checkups: bool,
    has_medicines: bool,
    owed: f64,
    lost_work: f64,
    /// The share of the ill, by cell.
    buildings: BTreeMap<usize, f64>,
}

/// How the city or a building does.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Patients {
    pub people: f64,
    pub ill: f64,
    pub controlled: f64,
    /// How many fall ill in a month, for each of the reasons.
    fall_ill: [f64; 4],
}

impl Patients {
    pub fn share(&self) -> f64 {
        if self.people > 0.0 {
            self.ill / self.people
        } else {
            0.0
        }
    }

    pub fn fall_ill(&self) -> f64 {
        self.fall_ill.iter().fold(0.0, |sum, it| sum + it)
    }

    /// Why people fall ill and which part each reason has. The most comes first.
    pub fn reasons(&self) -> Vec<(Reason, f64)> {
        let all = self.fall_ill();
        let parts = REASONS.into_iter().zip(self.fall_ill);
        let mut parts: Vec<_> = parts.filter(|it| it.1 > 0.0).collect();
        parts.sort_by(|a, b| b.1.total_cmp(&a.1));
        parts.into_iter().map(|it| (it.0, it.1 / all)).collect()
    }
}

impl LongIllness {
    pub(crate) fn load(
        saved: Option<SavedLongIllness>,
        world: &World,
    ) -> Result<Self, InvalidLongIllness> {
        let Some(saved) = saved else {
            return Ok(Self::default());
        };
        let is_share = |value: f64| (0.0..=1.0).contains(&value);
        if !(saved.owed.is_finite() && saved.owed >= 0.0 && is_share(saved.lost_work)) {
            return Err(InvalidLongIllness);
        }
        let mut buildings = BTreeMap::new();
        for SavedPatients { x, y, ill } in saved.buildings {
            let cell = world.buildable_cell(x, y).ok_or(InvalidLongIllness)?;
            if !is_share(ill) || buildings.insert(cell, ill).is_some() {
                return Err(InvalidLongIllness);
            }
        }
        Ok(Self {
            has_checkups: saved.checkups,
            has_medicines: saved.medicines,
            owed: saved.owed,
            lost_work: saved.lost_work,
            buildings,
        })
    }

    pub(crate) fn saved(&self, width: usize) -> Option<SavedLongIllness> {
        if *self == Self::default() {
            return None;
        }
        let buildings = self.buildings.iter().map(|(&cell, &ill)| SavedPatients {
            x: (cell % width) as f64,
            y: (cell / width) as f64,
            ill,
        });
        Some(SavedLongIllness {
            checkups: self.has_checkups,
            medicines: self.has_medicines,
            owed: self.owed,
            lost_work: self.lost_work,
            buildings: buildings.collect(),
        })
    }

    pub fn has_checkups(&self) -> bool {
        self.has_checkups
    }

    pub(crate) fn offer_checkups(&mut self, offered: bool) {
        self.has_checkups = offered;
    }

    pub fn has_medicines(&self) -> bool {
        self.has_medicines
    }

    pub(crate) fn pay_medicines(&mut self, are_paid: bool) {
        self.has_medicines = are_paid;
    }

    /// How many more visits to a doctor each of the ill needs, compared to others.
    pub(crate) fn more_visits(&self) -> f64 {
        if self.has_medicines {
            MORE_VISITS * (1.0 - FEWER_VISITS)
        } else {
            MORE_VISITS
        }
    }

    /// The share of all work that is not done because of it, from 0 to 1.
    pub fn lost_work(&self) -> f64 {
        self.lost_work
    }

    /// What the treasury has not paid yet.
    pub fn owed(&self) -> f64 {
        self.owed
    }

    /// Hands over the bill.
    pub(crate) fn settle(&mut self) -> f64 {
        std::mem::take(&mut self.owed)
    }

    fn at(&self, cell: usize) -> f64 {
        self.buildings.get(&cell).copied().unwrap_or(USUAL)
    }

    pub(crate) fn report<'a>(&self, homes: impl IntoIterator<Item = &'a Home>) -> Patients {
        let mut all = Patients::default();
        for home in homes {
            let ill = self.at(home.cell);
            all.people += home.people;
            all.ill += home.people * ill;
            all.controlled += home.people * ill * self.controlled_in(home);
            let risks = home.risks(self.has_checkups);
            for (sum, risk) in all.fall_ill.iter_mut().zip(risks) {
                *sum += home.people * (1.0 - ill) * risk;
            }
        }
        all
    }

    fn controlled_in(&self, home: &Home) -> f64 {
        home.controlled(self.has_checkups, self.has_medicines)
    }

    /// The end of a month. Some fall ill and others are not there any more.
    pub(crate) fn advance(&mut self, homes: &[Home]) {
        let (mut workers, mut lost) = (0.0, 0.0);
        let mut buildings = BTreeMap::new();
        for home in homes {
            let ill = self.at(home.cell);
            let risks = home.risks(self.has_checkups);
            let risk = risks.iter().fold(0.0, |sum, it| sum + it);
            let ill = clamp01(ill + (1.0 - ill) * risk - ill * LEAVE);
            buildings.insert(home.cell, ill);
            workers += home.workers;
            lost += home.workers * ill * (1.0 - self.controlled_in(home)) * LOST_WORK;
            if self.has_checkups {
                self.owed += home.checkups_cost();
            }
            if self.has_medicines {
                self.owed += home.people * ill * MEDICINES_PRICE;
            }
        }
        self.buildings = buildings;
        self.lost_work = if workers > 0.0 { lost / workers } else { 0.0 };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn home() -> Home {
        Home {
            cell: 3,
            people: 100.0,
            workers: 50.0,
            seniors: 10.0,
            care: 0.8,
            ..Home::default()
        }
    }

    /// The share of the ill after twenty years.
    fn settled(home: Home, has_checkups: bool) -> LongIllness {
        let mut illness = LongIllness {
            has_checkups,
            ..LongIllness::default()
        };
        for _ in 0..240 {
            illness.advance(&[home]);
        }
        illness
    }

    #[test]
    fn dirty_air_stress_and_age_make_people_ill_and_parks_help() {
        let usual = settled(home(), false).at(3);
        assert!(usual > 0.03 && usual < 0.1, "{usual}");
        let worse = [
            Home {
                bad_air: 1.0,
                ..home()
            },
            Home {
                stress: 1.0,
                ..home()
            },
            Home {
                seniors: 100.0,
                ..home()
            },
        ];
        for home in worse {
            let ill = settled(home, false).at(3);
            assert!(ill > usual * 1.5 && ill < 0.3, "{ill}");
        }
        let green = Home {
            parks: 1.0,
            ..home()
        };
        assert!(settled(green, false).at(3) < usual * 0.9);
    }

    #[test]
    fn reasons_add_up_and_the_worst_is_first() {
        let home = Home {
            bad_air: 1.0,
            stress: 0.2,
            ..home()
        };
        let report = LongIllness::default().report([&home]);
        let reasons = report.reasons();
        assert_eq!(reasons[0].0, Reason::Air);
        let all = reasons.iter().fold(0.0, |sum, it| sum + it.1);
        assert!((all - 1.0).abs() < 1e-9);
        assert_eq!(report.share(), USUAL);
        assert!(Patients::default().reasons().is_empty());
    }

    #[test]
    fn checkups_prevent_illness_and_find_it_for_money() {
        let (without, with) = (settled(home(), false), settled(home(), true));
        assert!(with.at(3) < without.at(3) * 0.8);
        assert!(with.lost_work() < without.lost_work() * 0.6);
        assert_eq!(without.owed(), 0.0);
        let expected = 240.0 * 100.0 * 0.8 * COST_PER_HEAD;
        assert!((with.owed() - expected).abs() < 1e-6);
    }

    #[test]
    fn checkups_do_nothing_where_there_is_no_doctor() {
        let far = Home {
            care: 0.0,
            ..home()
        };
        let (without, with) = (settled(far, false), settled(far, true));
        assert_eq!(without.at(3), with.at(3));
        assert_eq!(with.owed(), 0.0);
        assert!((with.lost_work() - with.at(3) * LOST_WORK).abs() < 1e-12);
    }

    #[test]
    fn empty_buildings_are_forgotten() {
        let mut illness = settled(
            Home {
                bad_air: 1.0,
                ..home()
            },
            false,
        );
        illness.advance(&[]);
        assert_eq!(illness, LongIllness::default());
    }

    #[test]
    fn medicines_help_those_whom_no_doctor_reaches() {
        let home = |care| Home {
            people: 100.0,
            workers: 50.0,
            care,
            ..Home::default()
        };
        let mut illness = LongIllness::default();
        let share = |illness: &LongIllness, care| {
            let all = illness.report([&home(care)]);
            all.controlled / all.ill
        };
        assert_eq!([0.0, 1.0].map(|it| share(&illness, it)), [0.0, 0.6]);
        assert_eq!(illness.more_visits(), 1.0);
        illness.pay_medicines(true);
        let close = |a: f64, b: f64| (a - b).abs() < 1e-12;
        assert!(close(share(&illness, 0.0), 0.4) && close(share(&illness, 1.0), 0.76));
        assert!(close(illness.more_visits(), 0.7));
        illness.advance(&[home(0.0)]);
        let ill = illness.report([&home(0.0)]).ill;
        assert!(close(illness.owed(), ill * MEDICINES_PRICE));
        assert!(close(illness.lost_work(), ill / 100.0 * 0.6 * LOST_WORK));
    }
}
