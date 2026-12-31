//! Wastewater. Water plants also treat what comes back from the buildings.

use std::collections::HashMap;

use prism_world::js_math::round;
use serde::Serialize;

use crate::lines::{Feed, LastFlow, Load};
use crate::road_groups::{RoadGroups, largest};
use crate::roads::Roads;
use crate::utilities::{
    Consumer, SEWAGE_QUEUE, Utilities, Utility, UtilityKind, WATER_CAPACITY, by_name,
};
use crate::water::{WaterPass, apportion};

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SewagePass {
    /// In order of their names.
    pub buildings: Vec<BuildingSewage>,
    /// In order of their names.
    pub facilities: Vec<PlantSewage>,
    pub inflow_units: u64,
    pub collected_units: u64,
    pub treated_units: u64,
    /// Released without treatment.
    pub uncollected_units: u64,
    pub pending_units: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildingSewage {
    pub cell: usize,
    pub delivered_water_units: u64,
    pub inflow_units: u64,
    pub collected_units: u64,
    /// In this pass. Plants treat what was waiting first.
    pub treated_units: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlantSewage {
    pub facility_id: String,
    /// Part of treated_units stored locally once the pass commits, never fresh production.
    #[serde(skip)]
    pub reclaimed_units: u64,
    pub collected_units: u64,
    pub treated_units: u64,
    pub pending_units: u64,
    /// For its whole group of roads.
    pub zone_inflow_units: u64,
    pub zone_collected_units: u64,
    pub zone_treated_units: u64,
}

/// Half the treated effluent survives advanced treatment, rounded down. A full tank accepts none.
pub(crate) fn reclaim(treated: u64, stored: u64) -> u64 {
    (treated / 2).min(crate::utilities::WATER_STORAGE.saturating_sub(stored))
}

/// What plants collect, treat and keep waiting in one pass. Queues only change
/// when the caller commits them.
pub fn plan(
    utilities: &Utilities,
    (roads, groups): (&Roads, &RoadGroups),
    consumers: &[Consumer],
    water: &WaterPass,
    map_width: usize,
    last: &mut LastFlow,
) -> SewagePass {
    let plants: Vec<_> = utilities
        .of_kind(UtilityKind::Water)
        .into_iter()
        .map(|plant| (plant, groups.beside(plant.cell).first().copied()))
        .collect();
    // Broken plants only let it wait.
    let treats = |plant: &Utility| {
        if plant.health.is_broken() {
            0
        } else {
            WATER_CAPACITY
        }
    };
    let mut capacity = vec![0; groups.count()];
    for (plant, group) in &plants {
        if let Some(group) = *group {
            capacity[group] += treats(plant);
        }
    }

    let delivered: HashMap<_, _> = water
        .buildings
        .iter()
        .map(|building| (building.cell, building.delivered_units))
        .collect();
    let mut buildings: Vec<_> = by_name(consumers, map_width)
        .iter()
        .map(|consumer| {
            let water = delivered.get(&consumer.cell).copied().unwrap_or(0);
            let sewage = BuildingSewage {
                cell: consumer.cell,
                delivered_water_units: water,
                inflow_units: water * 4 / 5,
                collected_units: 0,
                treated_units: 0,
            };
            let group = largest(&groups.beside(consumer.cell), &capacity);
            (group, sewage)
        })
        .collect();

    let mut rows: Vec<_> = plants
        .iter()
        .map(|(plant, _)| PlantSewage {
            facility_id: plant.id.clone(),
            pending_units: plant.queued_sewage,
            ..PlantSewage::default()
        })
        .collect();
    // Sewers carry it the other way, which is all the same to them.
    let feeds: Vec<_> = plants
        .iter()
        .filter_map(|(plant, group)| {
            let room = (treats(plant) + SEWAGE_QUEUE).saturating_sub(plant.queued_sewage);
            Some(Feed {
                cell: plant.cell,
                group: (*group)?,
                units: room as f64,
            })
        })
        .collect();
    let loads: Vec<_> = buildings
        .iter()
        .map(|(group, sewage)| Load {
            cell: sewage.cell,
            group: *group,
            units: sewage.inflow_units as f64,
            rank: 0,
        })
        .collect();
    let arrives = last.carry((roads, groups), feeds, &loads).shares;
    let arrives: HashMap<_, _> = (loads.iter().zip(arrives))
        .map(|(load, share)| (load.cell, round(load.units * share) as u64))
        .collect();
    for group in 0..groups.count() {
        let mut sewers: Vec<_> = buildings
            .iter_mut()
            .filter(|(own, _)| *own == Some(group))
            .map(|(_, sewage)| sewage)
            .collect();
        let inflow: u64 = sewers.iter().map(|sewage| sewage.inflow_units).sum();
        let arrives = sewers.iter().map(|sewage| arrives[&sewage.cell]);
        let arrives: Vec<_> = arrives.collect();
        let mut own: Vec<_> = rows
            .iter_mut()
            .zip(&plants)
            .filter(|(_, (_, own))| *own == Some(group))
            .map(|(row, (plant, _))| (row, treats(plant)))
            .collect();

        // Plants first take what they can treat now, then what can wait.
        let mut left = arrives.iter().sum::<u64>();
        for queue in [0, SEWAGE_QUEUE] {
            for (row, treats) in &mut own {
                let most = *treats + queue;
                let room = most.saturating_sub(row.pending_units + row.collected_units);
                let taken = left.min(room);
                row.collected_units += taken;
                left -= taken;
            }
        }

        let mut treated_now = 0;
        for (row, treats) in &mut own {
            let held = row.pending_units + row.collected_units;
            row.treated_units = held.min(*treats);
            treated_now += row.treated_units.saturating_sub(row.pending_units);
            row.pending_units = held - row.treated_units;
        }
        let collected = own.iter().map(|(row, _)| row.collected_units).sum();
        let treated = own.iter().map(|(row, _)| row.treated_units).sum();
        for (row, _) in own {
            row.zone_inflow_units = inflow;
            row.zone_collected_units = collected;
            row.zone_treated_units = treated;
        }
        let collected = apportion(&arrives, collected);
        let treated = apportion(&arrives, treated_now);
        for (sewage, (collected, treated)) in
            sewers.iter_mut().zip(collected.into_iter().zip(treated))
        {
            sewage.collected_units = collected;
            sewage.treated_units = treated;
        }
    }

    let buildings: Vec<_> = buildings.into_iter().map(|(_, sewage)| sewage).collect();
    let inflow_units: u64 = buildings.iter().map(|sewage| sewage.inflow_units).sum();
    let collected_units = rows.iter().map(|row| row.collected_units).sum();
    SewagePass {
        inflow_units,
        collected_units,
        treated_units: rows.iter().map(|row| row.treated_units).sum(),
        uncollected_units: inflow_units - collected_units,
        pending_units: rows.iter().map(|row| row.pending_units).sum(),
        buildings,
        facilities: rows,
    }
}
