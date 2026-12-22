//! What vehicles, stops and depots are like, from `src/data/transit.ts`.

use prism_domain::transit::{DepotKind, StopKind, TransitMode};

pub struct ModeDefinition {
    pub label: &'static str,
    /// Ticks between departures on a new line.
    pub headway: u64,
    pub fare: f64,
    pub capacity: u64,
    /// How long it stays at a stop.
    pub dwell: u64,
    pub stop: StopKind,
    pub cost_per_tick: f64,
    /// How much a vehicle adds to the traffic. Zero if it has its own tracks.
    pub load: f64,
}

pub fn mode(mode: TransitMode) -> &'static ModeDefinition {
    match mode {
        TransitMode::Bus => &ModeDefinition {
            label: "Bus",
            headway: 80,
            fare: 2.0,
            capacity: 60,
            dwell: 6,
            stop: StopKind::SurfaceStop,
            cost_per_tick: 0.06,
            load: 2.0,
        },
        TransitMode::Brt => &ModeDefinition {
            label: "BRT",
            headway: 60,
            fare: 2.5,
            capacity: 110,
            dwell: 8,
            stop: StopKind::SurfaceStop,
            cost_per_tick: 0.09,
            load: 3.0,
        },
        TransitMode::Tram => &ModeDefinition {
            label: "Tram",
            headway: 90,
            fare: 2.5,
            capacity: 140,
            dwell: 10,
            stop: StopKind::SurfaceStop,
            cost_per_tick: 0.12,
            load: 4.0,
        },
        TransitMode::Metro => &ModeDefinition {
            label: "Metro",
            headway: 50,
            fare: 3.0,
            capacity: 600,
            dwell: 12,
            stop: StopKind::MetroStation,
            cost_per_tick: 0.25,
            load: 0.0,
        },
    }
}

pub struct StopDefinition {
    pub label: &'static str,
    pub cost: f64,
    /// How many people can board in a tick, whatever the number of vehicles.
    pub boardings: f64,
}

pub fn stop(kind: StopKind) -> &'static StopDefinition {
    match kind {
        StopKind::SurfaceStop => &StopDefinition {
            label: "Surface Stop",
            cost: 500.0,
            boardings: 140.0,
        },
        StopKind::MetroStation => &StopDefinition {
            label: "Metro Station",
            cost: 6_000.0,
            boardings: 600.0,
        },
    }
}

pub struct DepotDefinition {
    pub label: &'static str,
    pub modes: &'static [TransitMode],
    pub storage: usize,
    /// How many units can be maintained at once.
    pub bays: usize,
    pub cost: f64,
}

pub fn depot(kind: DepotKind) -> &'static DepotDefinition {
    match kind {
        DepotKind::BusDepot => &DepotDefinition {
            label: "Bus Depot",
            modes: &[TransitMode::Bus, TransitMode::Brt, TransitMode::Tram],
            storage: 12,
            bays: 2,
            cost: 12_000.0,
        },
        DepotKind::RailYard => &DepotDefinition {
            label: "Rail Yard",
            modes: &[TransitMode::Metro],
            storage: 8,
            bays: 2,
            cost: 40_000.0,
        },
    }
}
