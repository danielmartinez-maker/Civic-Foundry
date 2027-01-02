//! Actual City challenge authoring, monthly measures, deterministic save/replay.
use prism_city::city::City;
use prism_city::goals::{ChallengeMetric, CharterStatus};

fn living() -> City {
    City::living().map_err(|error| error.0).unwrap()
}

fn next_review(tick: u64) -> u64 {
    // Existing EarlyMonth goals review at tick 16 after the next future settlement.
    (tick / 50 + 1) * 50 + 16
}

fn value(city: &City) -> serde_json::Value {
    serde_json::to_value(city.saved()).unwrap()
}

fn without_challenge(city: &City) -> serde_json::Value {
    let mut saved = value(city);
    saved.as_object_mut().unwrap().remove("customChallenge");
    saved
}

#[test]
fn future_review_wins_and_never_changes_ordinary_simulation() {
    let mut city = living();
    let mut control = city.clone();
    assert!(city.population() > 1.0 && city.population() < 250.0);
    assert!(value(&city).get("customChallenge").is_none());
    let started = city.tick;
    let review = next_review(started);
    city.start_custom_challenge(ChallengeMetric::Residents, 1, 1)
        .unwrap();
    assert_eq!(city.custom_challenge_status(), Some(CharterStatus::Open));
    assert_eq!(value(&city)["customChallenge"]["startedAt"], started);
    assert_eq!(value(&city)["customChallenge"]["target"], 1);
    assert_eq!(without_challenge(&city), value(&control));
    assert_eq!(city.journal().entries().len(), 1);
    let entry = city.journal().entries()[0].edit.clone();
    let mut replay = City::load(city.journal().first_save().unwrap()).unwrap();
    assert!(replay.redo(&entry));
    assert_eq!(city.save_file(), replay.save_file());

    let mut resumed = City::load(&city.save_file().unwrap()).unwrap();
    while city.tick < review - 1 {
        city.step().unwrap();
        resumed.step().unwrap();
        control.step().unwrap();
        assert_eq!(city.custom_challenge_status(), Some(CharterStatus::Open));
    }
    city.step().unwrap();
    resumed.step().unwrap();
    control.step().unwrap();
    assert_eq!(
        city.custom_challenge_status(),
        Some(CharterStatus::Won(review))
    );
    assert_eq!(city.save_file(), resumed.save_file());
    assert_eq!(without_challenge(&city), value(&control));
    city.clear_custom_challenge().unwrap();
    assert_eq!(city.custom_challenge_status(), None);
    assert_eq!(city.save_file(), control.save_file());
}

#[test]
fn impossible_target_misses_inclusively_and_balance_uses_real_settlement() {
    let mut city = living();
    let review = next_review(city.tick);
    city.start_custom_challenge(ChallengeMetric::Residents, 1_000_000, 1)
        .unwrap();
    while city.tick < review - 1 {
        city.step().unwrap();
    }
    assert_eq!(city.custom_challenge_status(), Some(CharterStatus::Open));
    city.step().unwrap();
    assert_eq!(city.custom_challenge_status(), Some(CharterStatus::Missed));
    city.step().unwrap();
    assert_eq!(city.custom_challenge_status(), Some(CharterStatus::Missed));
    city.clear_custom_challenge().unwrap();

    city.start_custom_challenge(ChallengeMetric::RecurringBalance, 1, 1)
        .unwrap();
    let review = next_review(city.tick);
    while city.tick < review {
        city.step().unwrap();
    }
    let expected = if city.goal_measures().balance >= 1.0 {
        CharterStatus::Won(review)
    } else {
        CharterStatus::Missed
    };
    assert_eq!(city.custom_challenge_status(), Some(expected));
    assert_eq!(
        City::load(&city.save_file().unwrap())
            .unwrap()
            .custom_challenge_status(),
        Some(expected)
    );
}

#[test]
fn invalid_parameters_and_legacy_or_future_results_are_rejected() {
    let mut city = living();
    let before = city.save_file();
    for (target, months) in [(0, 1), (u32::MAX, 1), (1, 0), (1, 13)] {
        assert!(
            city.start_custom_challenge(ChallengeMetric::Residents, target, months)
                .is_err()
        );
        assert_eq!(city.save_file(), before);
        assert!(city.journal().entries().is_empty());
    }
    assert!(city.clear_custom_challenge().is_err());
    city.start_custom_challenge(ChallengeMetric::Residents, 1, 1)
        .unwrap();
    let active = city.save_file();
    assert!(
        city.start_custom_challenge(ChallengeMetric::RecurringBalance, 1, 1)
            .is_err()
    );
    assert_eq!(city.save_file(), active);
    assert_eq!(city.journal().entries().len(), 1);

    let saved = value(&city);
    let mut old = saved.clone();
    old["saveFormat"] = 1.into();
    assert!(City::load(&serde_json::to_vec(&old).unwrap()).is_err());
    for (field, invalid) in [
        ("startedAt", serde_json::json!(city.tick + 1)),
        ("months", serde_json::json!(13)),
        ("wonAt", serde_json::json!(next_review(city.tick))),
    ] {
        let mut changed = saved.clone();
        changed["customChallenge"][field] = invalid;
        assert!(
            City::load(&serde_json::to_vec(&changed).unwrap()).is_err(),
            "{field}"
        );
    }
}
