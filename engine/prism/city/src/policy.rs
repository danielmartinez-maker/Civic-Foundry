//! What the city asks of builders, from `DevelopmentPolicySystem.ts`.

use prism_domain::compat::city_save::SavedPolicy;

use crate::building_types::Intensity;
use crate::zones::ZoneKind;

/// A share out of its range.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidPolicy;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Policy {
    state: SavedPolicy,
}

impl Policy {
    pub fn new(state: SavedPolicy) -> Result<Self, InvalidPolicy> {
        let is_valid = (state.density_bonus == 0.0 || state.density_bonus == 1.0)
            && (0.0..=0.3).contains(&state.affordable_housing_share)
            && (0.0..=0.2).contains(&state.development_fee_rate)
            && (0.0..=0.5).contains(&state.permitting_cost_reduction)
            && (0.75..=1.0).contains(&state.redevelopment_affordable_floor)
            && (0.5..=1.0).contains(&state.lower_income_relocation_protection);
        is_valid.then_some(Self { state }).ok_or(InvalidPolicy)
    }

    pub fn state(&self) -> &SavedPolicy {
        &self.state
    }

    /// The bonus lets homes be one step denser.
    pub fn max_intensity(&self, zone: ZoneKind, base: Intensity) -> Intensity {
        if zone != ZoneKind::Residential || self.state.density_bonus == 0.0 {
            return base;
        }
        match base {
            Intensity::Low => Intensity::Medium,
            Intensity::Medium | Intensity::High => Intensity::High,
        }
    }

    /// What affordable homes do to the rent of all.
    pub fn rent_factor(&self) -> f64 {
        1.0 - self.state.affordable_housing_share * 0.35
    }
}

impl Default for Policy {
    fn default() -> Self {
        Self {
            state: SavedPolicy {
                density_bonus: 0.0,
                affordable_housing_share: 0.0,
                development_fee_rate: 0.0,
                permitting_cost_reduction: 0.0,
                redevelopment_affordable_floor: 0.85,
                lower_income_relocation_protection: 0.9,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_density_bonus_is_for_homes() {
        let bonus = Policy::new(SavedPolicy {
            density_bonus: 1.0,
            ..*Policy::default().state()
        })
        .unwrap();
        let most = |policy: &Policy, zone, base| policy.max_intensity(zone, base);
        let homes = ZoneKind::Residential;
        assert_eq!(most(&bonus, homes, Intensity::Low), Intensity::Medium);
        assert_eq!(most(&bonus, homes, Intensity::High), Intensity::High);
        let shops = ZoneKind::Commercial;
        assert_eq!(most(&bonus, shops, Intensity::Low), Intensity::Low);
        assert_eq!(
            most(&Policy::default(), homes, Intensity::Low),
            Intensity::Low
        );
    }

    #[test]
    fn shares_have_limits() {
        let with = |affordable_housing_share| {
            Policy::new(SavedPolicy {
                affordable_housing_share,
                ..*Policy::default().state()
            })
        };
        assert_eq!(with(0.2).unwrap().rent_factor(), 1.0 - 0.2 * 0.35);
        assert_eq!(with(0.31), Err(InvalidPolicy));
        assert_eq!(with(f64::NAN), Err(InvalidPolicy));
    }
}
