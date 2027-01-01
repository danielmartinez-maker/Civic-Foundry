//! What it means how hard a city is.

use crate::Invalid;
use crate::droughts::Drought;
use crate::earthquakes::Earthquake;
use crate::floods::Flood;
use crate::flu;
use crate::heat_waves::HeatWave;
use crate::shortages::Shortage;
use crate::slumps::Slump;
use crate::storms::Storm;
use crate::weather::Fate;

pub use prism_domain::difficulty::Difficulty;

/// What a city in the sandbox has at the start and gets again when much of it is spent.
pub const SANDBOX_FUNDS: f64 = 100_000_000.0;
pub(crate) const SANDBOX_REFILL: f64 = SANDBOX_FUNDS / 2.0;

/// What a new city has, as a multiple of the usual. The sandbox has its own amount.
pub(crate) fn funds_share(difficulty: Difficulty) -> f64 {
    match difficulty {
        Difficulty::Easy => 2.0,
        Difficulty::Usual | Difficulty::Sandbox => 1.0,
        Difficulty::Hard => 0.5,
    }
}

/// How often things go wrong, as a multiple of the usual.
pub fn trouble(difficulty: Difficulty) -> f64 {
    match difficulty {
        Difficulty::Sandbox => 0.0,
        Difficulty::Easy => 0.5,
        Difficulty::Usual => 1.0,
        Difficulty::Hard => 1.4,
    }
}

/// Whether nothing is underway and nobody knows of anything to come, for each of these. Floods
/// only matter by the water.
pub(crate) fn is_quiet(fates: &[Fate], tick: u64, by_water: bool, flu_notice: u64) -> bool {
    fates.iter().all(|&fate| {
        let flood = Flood::at(fate, tick).or(Flood::coming(fate, tick));
        HeatWave::at(fate, tick).is_none()
            && HeatWave::coming(fate, tick).is_none()
            && Drought::at(fate, tick).is_none()
            && Drought::coming(fate, tick).is_none()
            && Storm::at(fate, tick).is_none()
            && Storm::coming(fate, tick).is_none()
            && !(by_water && flood.is_some())
            && Earthquake::recent(fate, tick).is_none()
            && Slump::at(fate, tick).is_none()
            && Slump::coming(fate, tick).is_none()
            && Shortage::at(fate, tick).is_none()
            && Shortage::coming(fate, tick).is_none()
            && flu::coming(fate, tick, flu_notice).is_none()
    })
}

/// The sandbox has money that other cities never had, so no city gets into it or out of it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SandboxStays;

/// The level that a player chose for later, as a save has it.
pub(crate) fn next(
    now: Difficulty,
    next: Option<Difficulty>,
) -> Result<Option<Difficulty>, Invalid> {
    let is_valid = next.is_none_or(|it| it != now && is_change(now, it));
    is_valid.then_some(next).ok_or(Invalid("difficulty"))
}

/// Whether a city can get from one level to another.
pub(crate) fn is_change(from: Difficulty, to: Difficulty) -> bool {
    from != Difficulty::Sandbox && to != Difficulty::Sandbox
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::City;
    use crate::weather::WARMING;

    fn new(difficulty: Difficulty) -> City {
        let mut city = City::living().ok().unwrap();
        city.begin(difficulty);
        city
    }

    fn json(city: &City) -> serde_json::Value {
        serde_json::to_value(city.saved()).unwrap()
    }

    /// In how many ticks of a hundred years there is each kind of trouble.
    fn troubles(difficulty: Difficulty) -> [usize; 8] {
        let mut city = new(difficulty);
        let mut count = [0; 8];
        for tick in 0..60_000 {
            city.tick = tick;
            count[0] += usize::from(city.heat_wave().is_some());
            count[1] += usize::from(city.drought().is_some());
            count[2] += usize::from(city.storm().is_some());
            count[3] += usize::from(city.coming_flu().is_some());
            // On this map, nothing can rise.
            count[4] += usize::from(Flood::at(city.fate(), tick).is_some());
            count[5] += usize::from(city.recent_earthquake().is_some());
            count[6] += usize::from(city.slump().is_some());
            count[7] += usize::from(city.shortage().is_some());
        }
        count
    }

    #[test]
    fn harder_cities_start_with_less_money() {
        let funds = Difficulty::ALL.map(|it| new(it).treasury.balance());
        assert!(funds.windows(2).all(|pair| pair[0] > pair[1]), "{funds:?}");
        assert_eq!(funds[0], SANDBOX_FUNDS);
        let city = new(Difficulty::Hard);
        assert_eq!(city.treasury.audit().mistakes(), 0);
        assert!(city.treasury.audit().is_current());
    }

    #[test]
    fn harder_cities_have_trouble_more_often() {
        let [sandbox, easy, usual, hard] = Difficulty::ALL.map(troubles);
        assert_eq!(sandbox, [0; 8]);
        for kind in 0..8 {
            assert!(0 < easy[kind], "{kind}");
            assert!(easy[kind] < usual[kind], "{kind}: {easy:?} {usual:?}");
            assert!(usual[kind] < hard[kind], "{kind}: {usual:?} {hard:?}");
        }
    }

    #[test]
    fn nothing_wears_down_in_the_sandbox() {
        let run = |difficulty| {
            let mut city = new(difficulty);
            for _ in 0..60 {
                city.step().unwrap();
            }
            city
        };
        assert!(
            json(&run(Difficulty::Usual))
                .get("utilityCondition")
                .is_some()
        );
        assert!(
            json(&run(Difficulty::Sandbox))
                .get("utilityCondition")
                .is_none()
        );

        // What was broken before is still repaired.
        let city = new(Difficulty::Sandbox);
        let mut all = city.utilities().list().iter();
        let station = all.find(|it| it.kind.can_break()).unwrap();
        let mut save = json(&city);
        let ready = (city.tick + 20).next_multiple_of(10);
        save["utilityCondition"] = serde_json::json!([
            { "facilityId": station.id, "condition": 40.0, "repairedTick": ready }
        ]);
        let mut city = City::load(save.to_string().as_bytes()).unwrap();
        for _ in 0..40 {
            city.step().unwrap();
        }
        assert!(
            city.utilities()
                .list()
                .iter()
                .all(|it| !it.health.is_broken())
        );
    }

    #[test]
    fn money_does_not_run_out_in_the_sandbox() {
        let spend = |difficulty| {
            let mut city = new(difficulty);
            let all = city.treasury.balance();
            city.treasury.try_debit(all, "Test".into()).unwrap();
            for _ in 0..10 {
                city.step().unwrap();
            }
            city.treasury.balance()
        };
        assert!(spend(Difficulty::Sandbox) > SANDBOX_REFILL);
        assert!(spend(Difficulty::Easy) < 100_000.0);
    }

    #[test]
    fn saves_keep_how_hard_a_city_is() {
        let usual = City::living().ok().unwrap();
        assert!(json(&usual).get("difficulty").is_none());
        assert_eq!(json(&new(Difficulty::Usual)), json(&usual));
        for (difficulty, name) in Difficulty::ALL
            .into_iter()
            .zip(["sandbox", "easy", "", "hard"])
        {
            let mut city = new(difficulty);
            if !name.is_empty() {
                assert_eq!(json(&city)["difficulty"], name);
            }
            let mut loaded = City::load(&city.save_file().unwrap()).unwrap();
            assert_eq!(loaded.difficulty(), difficulty);
            for _ in 0..60 {
                city.step().unwrap();
                loaded.step().unwrap();
            }
            assert_eq!(json(&loaded), json(&city));
        }
        let mut wrong = json(&usual);
        wrong["difficulty"] = "impossible".into();
        assert!(City::load(wrong.to_string().as_bytes()).is_err());
    }

    #[test]
    fn a_new_level_waits_until_nothing_goes_wrong() {
        for (from, to) in [
            (Difficulty::Easy, Difficulty::Hard),
            (Difficulty::Hard, Difficulty::Easy),
        ] {
            let mut city = new(from);
            let funds = city.treasury.balance();
            city.change_level(to).unwrap();
            assert_eq!((city.difficulty(), city.next_level()), (from, Some(to)));
            assert_eq!(city.treasury.balance(), funds);
            // A storm of the old or the new level holds it back.
            let fate = |trouble| Fate {
                trouble,
                ..city.fate()
            };
            let fates = [fate(trouble(from)), fate(trouble(to))];
            let storms = (0..60_000)
                .filter(|&it| fates.map(|fate| Storm::at(fate, it).is_some()) == [true; 2]);
            let storm = storms.into_iter().next().unwrap();
            city.start_next_level(storm);
            assert_eq!(city.difficulty(), from);
            let quiet = (1_200..60_000).step_by(50).find(|&tick| {
                city.start_next_level(tick);
                city.next_level().is_none()
            });
            assert!(quiet.unwrap() < 2_400);
            assert_eq!(city.difficulty(), to);
        }
    }

    #[test]
    fn no_trouble_of_the_new_level_is_cut_short() {
        for seed in 0..40 {
            for year in 1..30 {
                let fates = [0.5, 1.4].map(|trouble| Fate {
                    seed,
                    trouble,
                    warming: WARMING,
                });
                let mut months = (0..12).map(|it| year * 600 + it * 50);
                let Some(month) = months.find(|&it| is_quiet(&fates, it, true, 180)) else {
                    continue;
                };
                for fate in fates {
                    assert!(Storm::at(fate, month + 1).is_none());
                    assert!(HeatWave::at(fate, month + 1).is_none());
                    assert!(Flood::at(fate, month + 1).is_none());
                    assert!(Slump::at(fate, month + 1).is_none());
                }
            }
        }
    }

    #[test]
    fn the_sandbox_has_no_way_in_or_out() {
        let mut sandbox = new(Difficulty::Sandbox);
        assert_eq!(sandbox.change_level(Difficulty::Easy), Err(SandboxStays));
        let mut city = new(Difficulty::Easy);
        assert_eq!(city.change_level(Difficulty::Sandbox), Err(SandboxStays));
        assert_eq!(city.next_level(), None);
        // Who chooses the level of now stays at it.
        city.change_level(Difficulty::Hard).unwrap();
        let mut save = json(&city);
        assert_eq!(save["nextDifficulty"], "hard");
        let loaded = City::load(save.to_string().as_bytes()).unwrap();
        assert_eq!(loaded.next_level(), Some(Difficulty::Hard));
        city.change_level(Difficulty::Easy).unwrap();
        assert!(json(&city).get("nextDifficulty").is_none());
        for wrong in ["easy", "sandbox", "impossible"] {
            save["nextDifficulty"] = wrong.into();
            assert!(City::load(save.to_string().as_bytes()).is_err(), "{wrong}");
        }
        save["nextDifficulty"] = "hard".into();
        save["difficulty"] = "sandbox".into();
        assert!(City::load(save.to_string().as_bytes()).is_err());
    }
}
