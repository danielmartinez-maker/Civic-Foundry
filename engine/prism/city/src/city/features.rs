//! The list of all features, and what the city does with each of them.

use prism_domain::compat::city_save::ImportedCity;

use super::City;
use crate::Invalid;
use crate::features::Feature;

/// Where a feature gets what it has to know.
pub(super) trait InCity: Feature {
    fn read(&self, city: &City) -> Self::Reads;
}

/// What the list says of each feature.
pub(super) trait Listed: InCity {
    fn of(city: &City) -> &Self;
    fn of_mut(city: &mut City) -> &mut Self;
}

/// Each line has the name that the feature has in `City` and in `ImportedCity`. The city pays for them
/// in this order, which matters: one can depend on what another did to the month, and so do sums
/// of fractions.
macro_rules! features {
    ($($name:ident: $kind:ty,)+) => {
        #[derive(Clone, Debug, Default)]
        pub(super) struct Features {
            $(pub(super) $name: $kind,)+
        }

        impl Features {
            /// Takes what a save has of them.
            pub(super) fn load(saved: &mut ImportedCity, now: u64) -> Result<Self, Invalid> {
                Ok(Self {
                    $($name: <$kind>::load(saved.$name.take(), now)
                        .ok_or(Invalid(stringify!($name)))?,)+
                })
            }

            /// The first one that cannot be as it is.
            pub(super) fn impossible(&self, now: u64) -> Option<&'static str> {
                $(if !self.$name.can_be(now) {
                    return Some(stringify!($name));
                })+
                None
            }
        }

        $(impl Listed for $kind {
            fn of(city: &City) -> &Self {
                &city.features.$name
            }

            fn of_mut(city: &mut City) -> &mut Self {
                &mut city.features.$name
            }
        })+

        impl City {
            /// Adds what all of them cost this month to the bill of services.
            pub(super) fn settle_features(&mut self, mut bill: f64) -> f64 {
                $(bill += self.pass_month_of::<$kind>();)+
                bill
            }
        }
    };
}

features! {
    counselors: crate::counselors::Counselors,
    hearings: crate::hearings::Hearings,
    street_trees: crate::street_trees::StreetTrees,
    family_doctors: crate::family_doctors::FamilyDoctors,
    community: crate::community::Community,
    step_free: crate::step_free::StepFree,
    groundwater: crate::groundwater::Groundwater,
    deadlines: crate::deadlines::Deadlines,
    internet: crate::internet::Internet,
    taxis: crate::taxis::Taxis,
    ground_cleaning: crate::ground_cleaning::GroundCleaning,
    research_licences: crate::research_licences::ResearchLicences,
    service_tunnels: crate::service_tunnels::ServiceTunnels,
    woods: crate::woods::Woods,
    fields: crate::fields::Fields,
    debt_advice: crate::debt_advice::DebtAdvice,
    debt_rule: crate::debt_rule::DebtRule,
    image_campaign: crate::image_campaign::ImageCampaign,
    apprentice_wages: crate::apprentice_wages::ApprenticeWages,
    wage_tax: crate::wage_tax::WageTax,
    loan_guarantees: crate::loan_guarantees::LoanGuarantees,
    fire_aid: crate::fire_aid::FireAid,
    car_tax: crate::car_tax::CarTax,
    city_radio: crate::city_radio::CityRadio,
    park_programs: crate::park_programs::ParkPrograms,
    warnings: crate::warnings::Warnings,
    electric_cars: crate::electric_cars::ElectricCars,
}

impl City {
    /// A month of one feature. Returns what the city pays for it.
    pub(super) fn pass_month_of<F: Listed>(&mut self) -> f64 {
        let reads = F::of(self).read(self);
        F::of_mut(self).pass_month(reads)
    }

    /// A feature that cannot be as it is, if there is one. For tests.
    pub fn impossible_feature(&self) -> Option<&'static str> {
        self.features.impossible(self.tick)
    }
}

#[cfg(test)]
mod tests {
    use prism_domain::hearings::SavedHearings;

    use super::*;
    use crate::hearings::Hearings;

    #[test]
    fn a_feature_that_cannot_be_is_found_by_name() {
        let mut city = City::living().ok().unwrap();
        assert_eq!(city.impossible_feature(), None);
        let since = Some(city.tick + 1);
        let saved = SavedHearings { since, owed: 0.0 };
        city.features.hearings = Hearings::of_saved(saved);
        assert_eq!(city.impossible_feature(), Some("hearings"));
    }

    /// The order and the way of adding decide about the last digits of the bill.
    #[test]
    fn the_bill_goes_on_from_what_is_there() {
        let mut city = City::living().ok().unwrap();
        city.pay_family_doctors(true);
        city.build_step_free(true);
        let mut same = city.clone();
        let doctors = same.pass_month_of::<crate::family_doctors::FamilyDoctors>();
        let ramps = same.pass_month_of::<crate::step_free::StepFree>();
        assert!(doctors > 0.0 && ramps > 0.0);
        assert_eq!(city.settle_features(0.1), 0.1 + doctors + ramps);
    }
}
