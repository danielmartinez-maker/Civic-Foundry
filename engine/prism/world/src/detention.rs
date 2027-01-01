//! One hypothetical stormwater inlet and dry basin, without changing ground or water.

use crate::flood::{FloodTotals, Storm, run_detention_in_order};
use crate::survey::OutletKind;
use crate::terrain::SurfaceWater;
use crate::world::World;

const MAX_TILES: usize = 20_000;

#[derive(Clone, Copy, Debug)]
pub struct DetentionTest {
    pub rainfall_mm: f64,
    pub hours: f64,
    pub capacity_m3: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DetentionPreview {
    pub contributing_area_m2: f64,
    pub outlet: (usize, usize),
    pub outlet_kind: OutletKind,
    pub inflow_m3: f64,
    pub captured_m3: f64,
    pub bypass_m3: f64,
    pub unused_m3: f64,
    pub outlet_m3: [f64; 2],
    pub outlet_depth_m: [f64; 2],
    pub totals: [FloodTotals; 2],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DetentionRefusal {
    OutsideMap,
    MapTooLarge,
    OpenWater,
    Channel,
    Sealed,
    Input,
    Drainage,
}

impl World {
    /// Design-storm volumes, not a forecast or a building permit.
    pub fn preview_detention(
        &self,
        x: f64,
        y: f64,
        test: DetentionTest,
        is_sealed: impl Fn(usize) -> bool,
    ) -> Result<DetentionPreview, DetentionRefusal> {
        use DetentionRefusal::{
            Channel, Drainage, Input, MapTooLarge, OpenWater, OutsideMap, Sealed,
        };

        let terrain = self.terrain();
        let grid = terrain.grid;
        let cell = grid.cell_at(x, y).ok_or(OutsideMap)?;
        if grid.len() > MAX_TILES {
            return Err(MapTooLarge);
        }
        let whole =
            |value: f64, low: f64, high: f64| value.fract() == 0.0 && (low..=high).contains(&value);
        if !whole(test.rainfall_mm, 0.0, 300.0)
            || !whole(test.hours, 1.0, 24.0)
            || !whole(test.capacity_m3, 0.0, 100_000.0)
        {
            return Err(Input);
        }
        if terrain.surface_water[cell] != SurfaceWater::None as u8 {
            return Err(OpenWater);
        }
        let hydrology = self.hydrology();
        if !hydrology.channel_capacity[cell].is_nan() {
            return Err(Channel);
        }
        if is_sealed(cell) {
            return Err(Sealed);
        }
        let outlet = *hydrology
            .watersheds
            .outlet
            .get(hydrology.watershed[cell] as usize)
            .ok_or(Drainage)? as usize;
        if outlet >= grid.len() {
            return Err(Drainage);
        }
        let contributing_area_m2 = hydrology.accumulation[cell] * self.cell_area();
        if !contributing_area_m2.is_finite() {
            return Err(Drainage);
        }
        let storm = Storm {
            rainfall_mm: test.rainfall_mm,
            duration_hours: test.hours,
            saturation_factor: 1.0,
        };
        let sealed: Vec<_> = (0..grid.len())
            .map(|other| f64::from(u8::from(is_sealed(other))))
            .collect();
        let input = self.flood_input(Some(&sealed));
        let run = |capacity| {
            run_detention_in_order(storm, input, &hydrology.order, cell, outlet, capacity)
                .map_err(|_| Drainage)
        };
        let (before, baseline) = run(0.0)?;
        let (after, proposed) = if test.capacity_m3 == 0.0 {
            (None, baseline)
        } else {
            let (result, flow) = run(test.capacity_m3)?;
            (Some(result), flow)
        };
        let after = after.as_ref().unwrap_or(&before);
        Ok(DetentionPreview {
            contributing_area_m2,
            outlet: (outlet % grid.width, outlet / grid.width),
            outlet_kind: self.outlet_kind(outlet),
            inflow_m3: proposed.inflow_m3,
            captured_m3: proposed.captured_m3,
            bypass_m3: proposed.bypass_m3,
            unused_m3: test.capacity_m3 - proposed.captured_m3,
            outlet_m3: [baseline.outlet_m3, proposed.outlet_m3],
            outlet_depth_m: [before.depth_meters[outlet], after.depth_meters[outlet]],
            totals: [before.totals, after.totals],
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terrain_generator::Preset;

    const TEST: DetentionTest = DetentionTest {
        rainfall_mm: 160.0,
        hours: 1.0,
        capacity_m3: 250.0,
    };

    #[test]
    fn detention_uses_generated_drainage_and_rejects_invalid_sites_and_inputs() {
        let world = World::generate(42, 40, 24, 30.0, Preset::RiverValley).unwrap();
        let terrain = world.terrain();
        let hydro = world.hydrology();
        let valid = (0..terrain.grid.len())
            .find(|&it| {
                terrain.surface_water[it] == SurfaceWater::None as u8
                    && hydro.channel_capacity[it].is_nan()
                    && hydro.accumulation[it] > 1.0
            })
            .unwrap();
        let xy = |cell| {
            (
                (cell % terrain.grid.width) as f64,
                (cell / terrain.grid.width) as f64,
            )
        };
        let (x, y) = xy(valid);
        let proposal = world
            .preview_detention(x, y, TEST, |it| it == valid + 1)
            .unwrap();
        assert!(proposal.contributing_area_m2 > 900.0);
        assert!(proposal.captured_m3 > 0.0);
        assert!(proposal.outlet_m3[1] <= proposal.outlet_m3[0]);
        assert!((proposal.inflow_m3 - proposal.captured_m3 - proposal.bypass_m3).abs() < 1e-8);
        assert!(
            proposal
                .totals
                .iter()
                .all(|it| it.balance_error.abs() < 1e-6)
        );
        assert_eq!(
            proposal.totals[0].infiltration,
            proposal.totals[1].infiltration
        );
        assert_eq!(proposal.totals[0].rainfall, proposal.totals[1].rainfall);
        assert_eq!(
            world.preview_detention(-1.0, y, TEST, |_| false),
            Err(DetentionRefusal::OutsideMap)
        );
        assert_eq!(
            world.preview_detention(x, y, TEST, |it| it == valid),
            Err(DetentionRefusal::Sealed)
        );
        for invalid in [f64::NAN, -1.0, 0.5, 100_001.0] {
            assert_eq!(
                world.preview_detention(
                    x,
                    y,
                    DetentionTest {
                        capacity_m3: invalid,
                        ..TEST
                    },
                    |_| false
                ),
                Err(DetentionRefusal::Input)
            );
        }
        let channel = hydro
            .channel_capacity
            .iter()
            .position(|capacity| capacity.is_finite())
            .unwrap();
        let (x, y) = xy(channel);
        assert_eq!(
            world.preview_detention(x, y, TEST, |_| false),
            Err(DetentionRefusal::Channel)
        );

        let coast = World::generate(42, 40, 24, 30.0, Preset::CoastalLowland).unwrap();
        assert_eq!(
            coast.preview_detention(39.0, 0.0, TEST, |_| false),
            Err(DetentionRefusal::OpenWater)
        );
    }
}
