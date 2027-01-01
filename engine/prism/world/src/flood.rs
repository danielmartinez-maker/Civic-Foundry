//! Design storms.

use crate::drainage::{DrainageError, downstream_order, receiver_index};
use crate::js_math::{clamp01, max, min};
use crate::soil::SoilClass;

#[derive(Clone, Copy, Debug)]
pub struct Storm {
    pub rainfall_mm: f64,
    pub duration_hours: f64,
    pub saturation_factor: f64,
}

/// Row-major cell data. Every slice holds `width * height` entries.
#[derive(Clone, Copy, Debug)]
pub struct FloodInput<'a> {
    pub width: usize,
    pub height: usize,
    pub meters_per_cell: f64,
    pub soil: &'a [u8],
    /// Nonzero where the cell is permanent open water.
    pub water: &'a [u8],
    pub receiver: &'a [i32],
    /// Channel capacity in cubic meters, or NaN where there is no channel.
    pub channel_capacity: &'a [f64],
    /// Sealed fraction, clamped to 0..=1. `None` means no added sealing.
    pub impervious: Option<&'a [f64]>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FloodResult {
    pub depth_meters: Vec<f64>,
    pub totals: FloodTotals,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FloodTotals {
    pub rainfall: f64,
    pub infiltration: f64,
    pub retained: f64,
    pub overbank: f64,
    pub exported: f64,
    pub balance_error: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum FloodError {
    Rainfall = 1,
    Duration = 2,
    Saturation = 3,
    Dimensions = 4,
    Impervious = 5,
    Soil = 6,
    Receiver = 7,
    ReceiverCycle = 8,
}

impl From<DrainageError> for FloodError {
    fn from(error: DrainageError) -> Self {
        match error {
            DrainageError::Receiver => Self::Receiver,
            DrainageError::Cycle | DrainageError::UndrainedFlat => Self::ReceiverCycle,
        }
    }
}

pub fn run(storm: Storm, input: FloodInput<'_>) -> Result<FloodResult, FloodError> {
    validate_storm(storm)?;
    validate_dimensions(input)?;
    run_in_order(storm, input, &downstream_order(input.receiver)?)
}

/// `order` must come from `downstream_order` for the same receivers.
pub(crate) fn run_in_order(
    storm: Storm,
    input: FloodInput<'_>,
    order: &[u32],
) -> Result<FloodResult, FloodError> {
    route_storm(storm, input, order, None)
}

/// What passes the inlet and outlet over one storm, before any basin drawdown.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct DetentionFlow {
    pub inflow_m3: f64,
    pub captured_m3: f64,
    pub bypass_m3: f64,
    pub outlet_m3: f64,
}

struct DetentionRun {
    cell: usize,
    outlet: usize,
    capacity_m3: f64,
    flow: DetentionFlow,
}

pub(crate) fn run_detention_in_order(
    storm: Storm,
    input: FloodInput<'_>,
    order: &[u32],
    cell: usize,
    outlet: usize,
    capacity_m3: f64,
) -> Result<(FloodResult, DetentionFlow), FloodError> {
    let mut detention = DetentionRun {
        cell,
        outlet,
        capacity_m3,
        flow: DetentionFlow::default(),
    };
    let result = route_storm(storm, input, order, Some(&mut detention))?;
    Ok((result, detention.flow))
}

fn route_storm(
    storm: Storm,
    input: FloodInput<'_>,
    order: &[u32],
    detention: Option<&mut DetentionRun>,
) -> Result<FloodResult, FloodError> {
    validate_storm(storm)?;
    let count = validate_dimensions(input)?;
    let cell_area = input.meters_per_cell * input.meters_per_cell;
    let rainfall_per_cell = (storm.rainfall_mm / 1000.0) * cell_area;
    let mut totals = FloodTotals {
        rainfall: rainfall_per_cell * count as f64,
        ..FloodTotals::default()
    };
    let mut depth_meters = vec![0.0; count];
    if totals.rainfall == 0.0 {
        totals.rainfall = 0.0;
        return Ok(FloodResult {
            depth_meters,
            totals,
        });
    }

    let mut volume = vec![0.0; count];
    for (index, local) in volume.iter_mut().enumerate() {
        let infiltration = infiltration_at(storm, input, index, cell_area)?;
        totals.infiltration += infiltration;
        *local = max(0.0, rainfall_per_cell - infiltration);
    }
    route(
        input,
        order,
        cell_area,
        &volume,
        &mut depth_meters,
        &mut totals,
        detention,
    )?;

    let accounted = totals.infiltration + totals.retained + totals.overbank + totals.exported;
    totals.balance_error = totals.rainfall - accounted;
    Ok(FloodResult {
        depth_meters,
        totals,
    })
}

fn validate_storm(storm: Storm) -> Result<(), FloodError> {
    let non_negative = |value: f64| value.is_finite() && value >= 0.0;
    if !non_negative(storm.rainfall_mm) {
        return Err(FloodError::Rainfall);
    }
    if !non_negative(storm.duration_hours) {
        return Err(FloodError::Duration);
    }
    if !(non_negative(storm.saturation_factor) && storm.saturation_factor <= 1.0) {
        return Err(FloodError::Saturation);
    }
    Ok(())
}

fn validate_dimensions(input: FloodInput<'_>) -> Result<usize, FloodError> {
    let count = input
        .width
        .checked_mul(input.height)
        .filter(|count| *count > 0 && i32::try_from(*count).is_ok())
        .ok_or(FloodError::Dimensions)?;
    let sizes_match = [
        input.soil.len(),
        input.water.len(),
        input.receiver.len(),
        input.channel_capacity.len(),
        input.impervious.map_or(count, <[f64]>::len),
    ]
    .iter()
    .all(|len| *len == count);
    if !sizes_match || !input.meters_per_cell.is_finite() || input.meters_per_cell <= 0.0 {
        return Err(FloodError::Dimensions);
    }
    Ok(count)
}

fn infiltration_at(
    storm: Storm,
    input: FloodInput<'_>,
    index: usize,
    cell_area: f64,
) -> Result<f64, FloodError> {
    let soil = SoilClass::from_code(input.soil[index]).ok_or(FloodError::Soil)?;
    let impervious = match input.impervious {
        None => 0.0,
        Some(values) if values[index].is_finite() => clamp01(values[index]),
        Some(_) => return Err(FloodError::Impervious),
    };
    let capacity_mm = soil.infiltration_mm_per_hour()
        * storm.duration_hours
        * storm.saturation_factor
        * (1.0 - impervious);
    let infiltration_mm = min(storm.rainfall_mm, max(0.0, capacity_mm));
    Ok((infiltration_mm / 1000.0) * cell_area)
}

fn route(
    input: FloodInput<'_>,
    order: &[u32],
    cell_area: f64,
    local_runoff: &[f64],
    depth_meters: &mut [f64],
    totals: &mut FloodTotals,
    mut detention: Option<&mut DetentionRun>,
) -> Result<(), FloodError> {
    let mut incoming = vec![0.0; local_runoff.len()];
    for &index in order {
        let index = index as usize;
        let mut volume = local_runoff[index] + incoming[index];
        if let Some(site) = detention.as_deref_mut() {
            if index == site.cell {
                let captured_m3 = min(volume, site.capacity_m3);
                site.flow.inflow_m3 = volume;
                site.flow.captured_m3 = captured_m3;
                volume -= captured_m3;
                site.flow.bypass_m3 = volume;
                if captured_m3 > 0.0 {
                    totals.retained += captured_m3;
                }
            }
            if index == site.outlet {
                site.flow.outlet_m3 = volume;
            }
        }
        // A NaN volume continues.
        if volume <= 0.0 {
            continue;
        }
        let capacity = input.channel_capacity[index];
        if input.water[index] != 0 {
            totals.retained += volume;
        } else if !capacity.is_nan() {
            let retained = min(volume, capacity);
            totals.retained += retained;
            let overflow = max(0.0, volume - retained);
            if overflow > 0.0 {
                totals.overbank += overflow;
                depth_meters[index] = overflow / cell_area;
            }
        } else if let Some(target) = receiver_index(input.receiver[index], incoming.len())? {
            incoming[target] += volume;
        } else {
            totals.exported += volume;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drainage::NO_RECEIVER;

    const STORM: Storm = Storm {
        rainfall_mm: 90.0,
        duration_hours: 0.0,
        saturation_factor: 1.0,
    };
    const DRAINS_RIGHT: [i32; 3] = [1, 2, NO_RECEIVER];

    fn strip<'a>(receiver: &'a [i32], channel_capacity: &'a [f64]) -> FloodInput<'a> {
        FloodInput {
            width: 3,
            height: 1,
            meters_per_cell: 10.0,
            soil: &[3, 3, 3],
            water: &[0, 0, 0],
            receiver,
            channel_capacity,
            impervious: None,
        }
    }

    #[test]
    fn runoff_leaves_the_map_when_nothing_holds_it() {
        let result = run(STORM, strip(&DRAINS_RIGHT, &[f64::NAN; 3])).unwrap();
        assert_eq!(result.totals.rainfall, 27.0);
        assert_eq!(result.totals.exported, 27.0);
        assert_eq!(result.totals.balance_error, 0.0);
        assert_eq!(result.depth_meters, [0.0; 3]);
    }

    #[test]
    fn a_full_channel_floods_its_own_cell() {
        let capacity = [f64::NAN, 10.0, f64::NAN];
        let result = run(STORM, strip(&DRAINS_RIGHT, &capacity)).unwrap();
        assert_eq!(result.totals.retained, 10.0);
        assert_eq!(result.totals.overbank, 8.0);
        assert_eq!(result.totals.exported, 9.0);
        assert_eq!(result.depth_meters, [0.0, 0.08, 0.0]);
    }

    #[test]
    fn detention_captures_upstream_water_and_routes_the_remainder() {
        let input = strip(&DRAINS_RIGHT, &[f64::NAN; 3]);
        let order = downstream_order(input.receiver).unwrap();
        let (result, reading) = run_detention_in_order(STORM, input, &order, 1, 2, 10.0).unwrap();
        assert_eq!(reading.inflow_m3, 18.0);
        assert_eq!(reading.captured_m3, 10.0);
        assert_eq!(reading.bypass_m3, 8.0);
        assert_eq!(reading.outlet_m3, 17.0);
        assert_eq!(result.totals.retained, 10.0);
        assert_eq!(result.totals.exported, 17.0);
        assert_eq!(result.totals.balance_error, 0.0);
        assert_eq!(result.totals.infiltration, 0.0);
    }

    #[test]
    fn detention_unloads_downstream_channel_without_double_counting() {
        let input = strip(&DRAINS_RIGHT, &[f64::NAN, f64::NAN, 20.0]);
        let order = downstream_order(input.receiver).unwrap();
        let baseline = run(STORM, input).unwrap();
        let (zero, _) = run_detention_in_order(STORM, input, &order, 1, 2, 0.0).unwrap();
        assert_eq!(baseline, zero);
        let (result, reading) = run_detention_in_order(STORM, input, &order, 1, 2, 40.0).unwrap();
        assert_eq!(reading.captured_m3, 18.0);
        assert_eq!(reading.bypass_m3, 0.0);
        assert_eq!(reading.outlet_m3, 9.0);
        assert_eq!(baseline.totals.overbank, 7.0);
        assert_eq!(result.totals.overbank, 0.0);
        assert_eq!(result.totals.retained, 27.0);
        assert_eq!(result.totals.balance_error, 0.0);
    }

    #[test]
    fn detention_at_the_outlet_measures_only_water_past_the_inlet() {
        let input = strip(&DRAINS_RIGHT, &[f64::NAN; 3]);
        let order = downstream_order(input.receiver).unwrap();
        let (result, reading) = run_detention_in_order(STORM, input, &order, 2, 2, 8.0).unwrap();
        assert_eq!(reading.inflow_m3, 27.0);
        assert_eq!(reading.outlet_m3, 19.0);
        assert_eq!(result.totals.exported, 19.0);
        let dry = Storm {
            rainfall_mm: 0.0,
            ..STORM
        };
        let (result, reading) = run_detention_in_order(dry, input, &order, 2, 2, 8.0).unwrap();
        assert_eq!(reading, DetentionFlow::default());
        assert_eq!(result, run(dry, input).unwrap());
    }

    #[test]
    fn bad_storms_are_rejected() {
        let cases = [
            (
                Storm {
                    rainfall_mm: -1.0,
                    ..STORM
                },
                FloodError::Rainfall,
            ),
            (
                Storm {
                    duration_hours: f64::NAN,
                    ..STORM
                },
                FloodError::Duration,
            ),
            (
                Storm {
                    saturation_factor: 1.1,
                    ..STORM
                },
                FloodError::Saturation,
            ),
        ];
        for (storm, error) in cases {
            let input = strip(&DRAINS_RIGHT, &[f64::NAN; 3]);
            assert_eq!(run(storm, input), Err(error));
        }
    }

    #[test]
    fn bad_cells_are_rejected() {
        let capacity = [f64::NAN; 3];
        let good = strip(&DRAINS_RIGHT, &capacity);
        let cases = [
            (FloodInput { height: 2, ..good }, FloodError::Dimensions),
            (FloodInput { width: 0, ..good }, FloodError::Dimensions),
            (
                FloodInput {
                    soil: &[3, 8, 3],
                    ..good
                },
                FloodError::Soil,
            ),
            (
                FloodInput {
                    receiver: &[1, 3, -1],
                    ..good
                },
                FloodError::Receiver,
            ),
            (
                FloodInput {
                    receiver: &[1, 0, -1],
                    ..good
                },
                FloodError::ReceiverCycle,
            ),
            (
                FloodInput {
                    impervious: Some(&[0.0, f64::NAN, 0.0]),
                    ..good
                },
                FloodError::Impervious,
            ),
        ];
        for (input, error) in cases {
            assert_eq!(run(STORM, input), Err(error));
        }
    }
}
