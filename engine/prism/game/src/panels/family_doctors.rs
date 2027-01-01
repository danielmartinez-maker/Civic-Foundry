//! Family doctors, clinic demand, and specialist referral policy.

use prism_city::city::City;
use prism_city::family_doctors::{FamilyDoctors, left};

use super::rows::{fine_percent, money, percent};

pub fn status(city: &City) -> String {
    let doctors = city.family_doctors();
    let most = FamilyDoctors::in_the_end();
    let (now, later) = (percent(doctors.share()), percent(most));
    let fewer = percent(1.0 - doctors.left());
    let fewer_later = percent(1.0 - left(most));
    let cost = money(city.family_doctors_cost(doctors.share()));
    let cost_later = money(city.family_doctors_cost(most));
    if doctors.are_paid() && doctors.share() >= most {
        format!(
            "{now} of the residents have a family doctor. {fewer} fewer patients need a clinic. It costs {cost} a month."
        )
    } else if doctors.are_paid() {
        format!(
            "{now} of the residents have a family doctor, and more each month up to {later}. {fewer} fewer patients need a clinic, and in the end {fewer_later}. It costs {cost} a month now and {cost_later} then."
        )
    } else if doctors.share() > 0.0 {
        format!(
            "{now} of the residents still have a family doctor, but these leave as the city no longer pays. {fewer} fewer patients need a clinic."
        )
    } else {
        format!(
            "Nobody has a family doctor. If the city paid, {later} of the residents would find one in time, and {fewer_later} fewer patients would need a clinic. It would cost {cost_later} a month then."
        )
    }
}

pub fn referral_status(city: &City) -> String {
    let doctors = city.family_doctors();
    if !doctors.specialist_referrals() {
        "Off. Walk-ins use the ordinary clinic and hospital queues.".to_owned()
    } else if doctors.share() == 0.0 {
        "On, but nobody has a family doctor yet. Walk-ins use the ordinary queues.".to_owned()
    } else {
        let fraction = fine_percent(doctors.referral_fraction());
        format!(
            "Up to {fraction} of walk-ins qualify. A referral needs a free staffed hospital bed. Other patients use the ordinary queues."
        )
    }
}

pub fn referrals_chosen(offered: bool) -> &'static str {
    if offered {
        "Family doctors can now refer patients to hospital specialists."
    } else {
        "Family doctors no longer refer patients to hospital specialists."
    }
}

/// What the player reads after a choice.
pub fn chosen(are_paid: bool) -> &'static str {
    if are_paid {
        "The city pays family doctors."
    } else {
        "The city no longer pays family doctors."
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn players_read_how_many_have_one_and_what_it_costs() {
        let mut city = City::living().ok().unwrap();
        let text = status(&city);
        assert!(
            text.contains("90% of the residents would find one"),
            "{text}"
        );
        assert!(text.contains("36% fewer patients"), "{text}");
        city.pay_family_doctors(true);
        for _ in 0..100 {
            city.step().ok().unwrap();
        }
        let text = status(&city);
        assert!(text.contains("and more each month up to 90%"), "{text}");
        city.pay_family_doctors(false);
        assert!(status(&city).contains("these leave"));
        assert_ne!(chosen(true), chosen(false));
    }
}
