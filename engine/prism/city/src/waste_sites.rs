//! Waste at landfills and recycling centers, from `CivicInstitutionSystem` in
//! `ServiceFacilitySystem.ts`.

use std::collections::BTreeSet;

use prism_domain::cadastre::id_order::id_key;
use prism_domain::compat::city_save::{SavedWaste, SavedWasteSite};

use crate::services::{Department, InvalidServices, ServiceKind, Services, moved_up};

/// What a landfill holds before it is full.
pub const LANDFILL_VOLUME: f64 = 150_000.0;
const RECYCLED_SHARE: f64 = 0.6;
/// What trucks take from one site to another in a tick.
const HAUL_PER_TICK: f64 = 6.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WasteSite {
    /// Not processed yet.
    pub intake: f64,
    /// Left over from recycling, to be buried elsewhere.
    pub residue: f64,
    pub buried: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct WasteSites {
    /// By position in `Services::list`, in the order they first got waste.
    /// Sums are taken in this order, which can change their last digit.
    sites: Vec<(usize, WasteSite)>,
    /// Both count since the city began.
    recycled: f64,
    landfilled: f64,
}

impl WasteSites {
    /// `position` finds landfills and recycling centers by name.
    pub(crate) fn load(
        saved: SavedWaste,
        position: impl Fn(&str) -> Result<usize, InvalidServices>,
    ) -> Result<Self, InvalidServices> {
        let mut found = BTreeSet::new();
        let sites = saved.facilities.iter().map(|site| {
            let at = position(&site.facility_id)?;
            let amounts = [site.intake, site.residue, site.landfill_used];
            let is_valid = found.insert(at)
                && amounts.iter().all(|&amount| is_amount(amount))
                && site.landfill_used <= LANDFILL_VOLUME;
            if !is_valid {
                return Err(InvalidServices);
            }
            let [intake, residue, buried] = amounts;
            Ok((
                at,
                WasteSite {
                    intake,
                    residue,
                    buried,
                },
            ))
        });
        let sites = sites.collect::<Result<_, _>>()?;
        if !is_amount(saved.recycled) || !is_amount(saved.landfilled) {
            return Err(InvalidServices);
        }
        Ok(Self {
            sites,
            recycled: saved.recycled,
            landfilled: saved.landfilled,
        })
    }

    pub(crate) fn saved(&self, id: impl Fn(usize) -> String) -> SavedWaste {
        let mut facilities: Vec<_> = self
            .sites
            .iter()
            .map(|(at, site)| SavedWasteSite {
                facility_id: id(*at),
                intake: site.intake,
                residue: site.residue,
                landfill_used: site.buried,
            })
            .collect();
        facilities.sort_by_cached_key(|site| id_key(&site.facility_id));
        SavedWaste {
            facilities,
            recycled: self.recycled,
            landfilled: self.landfilled,
        }
    }

    pub fn site(&self, facility: usize) -> Option<&WasteSite> {
        let mut sites = self.sites.iter();
        sites.find(|(at, _)| *at == facility).map(|(_, site)| site)
    }

    pub(crate) fn forget_facility(&mut self, gone: usize) {
        self.sites.retain(|(at, _)| *at != gone);
        for (at, _) in &mut self.sites {
            *at = moved_up(*at, gone);
        }
    }

    fn site_mut(&mut self, facility: usize) -> Option<&mut WasteSite> {
        let mut sites = self.sites.iter_mut();
        sites.find(|(at, _)| *at == facility).map(|(_, site)| site)
    }

    fn receive(&mut self, facility: usize, amount: f64) {
        if let Some(site) = self.site_mut(facility) {
            site.intake += amount;
        } else {
            let site = WasteSite {
                intake: amount,
                ..WasteSite::default()
            };
            self.sites.push((facility, site));
        }
    }

    /// Waste at all sites that is not recycled or buried yet.
    pub fn queued(&self) -> f64 {
        self.sites
            .iter()
            .fold(0.0, |sum, (_, site)| sum + (site.intake + site.residue))
    }
}

fn is_amount(value: f64) -> bool {
    value.is_finite() && value >= 0.0
}

impl Services {
    /// A truck unloads at a landfill or recycling center. Returns whether the
    /// facility took the waste.
    pub fn deliver_waste(&mut self, facility: usize, amount: f64) -> bool {
        let is_accepted = self.list[facility].definition.department == Department::Garbage
            && amount.is_finite()
            && amount > 0.0;
        if is_accepted {
            self.waste.receive(facility, amount);
        }
        is_accepted
    }

    /// Every site works through its waste for a tick. What recycling leaves over,
    /// and what a full landfill has waiting, goes to the landfill with the most
    /// room. Returns how much waste is gone for good.
    pub fn process_waste(&mut self) -> f64 {
        let facilities = self.of(Department::Garbage);
        let mut disposed = 0.0;
        for &at in &facilities {
            let service = &self.list[at];
            let definition = service.definition;
            let rate = service.operation().effective_capacity * definition.processing_efficiency;
            let Some(site) = self.waste.site_mut(at).filter(|site| site.intake > 0.0) else {
                continue;
            };
            if definition.kind == ServiceKind::RecyclingCenter {
                let taken = site.intake.min(rate);
                site.intake -= taken;
                site.residue += taken * (1.0 - RECYCLED_SHARE);
                self.waste.recycled += taken * RECYCLED_SHARE;
                disposed += taken * RECYCLED_SHARE;
            } else {
                let taken = site.intake.min(rate).min(LANDFILL_VOLUME - site.buried);
                site.intake -= taken;
                site.buried += taken;
                self.waste.landfilled += taken;
                disposed += taken;
            }
        }
        for &at in &facilities {
            let Some(&site) = self.waste.site(at) else {
                continue;
            };
            let is_full = self.list[at].definition.kind == ServiceKind::Landfill
                && site.buried >= LANDFILL_VOLUME;
            let outbound = site.residue + if is_full { site.intake } else { 0.0 };
            if outbound <= 0.0 {
                continue;
            }
            let Some(destination) = self.landfill_with_most_room(&facilities, at) else {
                continue;
            };
            let haul = outbound.min(HAUL_PER_TICK);
            let from_residue = haul.min(site.residue);
            let from_intake = haul - from_residue;
            if let Some(site) = self.waste.site_mut(at) {
                site.residue -= from_residue;
                site.intake -= from_intake;
            }
            self.waste.receive(destination, from_residue + from_intake);
        }
        disposed
    }

    fn landfill_with_most_room(&self, facilities: &[usize], except: usize) -> Option<usize> {
        let mut best = None;
        let mut most = 0.0;
        for &at in facilities {
            if at == except || self.list[at].definition.kind != ServiceKind::Landfill {
                continue;
            }
            let site = self.waste.site(at).copied().unwrap_or_default();
            let room = LANDFILL_VOLUME - site.buried - site.intake;
            if room > most {
                best = Some(at);
                most = room;
            }
        }
        best
    }

    pub fn waste(&self) -> &WasteSites {
        &self.waste
    }
}
