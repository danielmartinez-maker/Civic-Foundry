//! What the city sounds like from where players look at it. It only reads the city.

pub mod captions;
pub mod synth;

use prism_city::city::City;
use prism_city::city::on_street::{Fleet, OnStreet};
use prism_domain::buildings::LotBuildingStatus;
use prism_domain::compat::city_save::{SavedDuty, SavedResponderKind};
use prism_domain::transit::TransitMode;
use prism_world::js_math::clamp01;

use crate::scene::camera::Point;

/// All that can be heard, each as one sound that goes round and round.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layer {
    Traffic,
    Trams,
    /// Building sites.
    Works,
    People,
    Rain,
    /// In storms.
    Wind,
    /// Of services on their way to a call.
    Sirens,
}

pub const LAYERS: [Layer; 7] = [
    Layer::Traffic,
    Layer::Trams,
    Layer::Works,
    Layer::People,
    Layer::Rain,
    Layer::Wind,
    Layer::Sirens,
];

impl Layer {
    pub fn name(self) -> &'static str {
        match self {
            Self::Traffic => "traffic",
            Self::Trams => "trams",
            Self::Works => "works",
            Self::People => "people",
            Self::Rain => "rain",
            Self::Wind => "wind",
            Self::Sirens => "sirens",
        }
    }

    pub fn group(self) -> Group {
        match self {
            Self::Traffic | Self::Trams | Self::Sirens => Group::Traffic,
            Self::Works => Group::Works,
            Self::People => Group::People,
            Self::Rain | Self::Wind => Group::Weather,
        }
    }

    /// How much there has to be on the screen for half of the loudest sound.
    fn half(self) -> f64 {
        match self {
            Self::Traffic | Self::People => 12.0,
            Self::Trams | Self::Sirens => 1.5,
            _ => 3.0,
        }
    }
}

/// How loud players want the game.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Volume {
    #[default]
    Off,
    Quiet,
    Medium,
    Loud,
}

impl Volume {
    const ALL: [Self; 4] = [Self::Off, Self::Quiet, Self::Medium, Self::Loud];

    pub fn id(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Quiet => "quiet",
            Self::Medium => "medium",
            Self::Loud => "loud",
        }
    }

    pub fn of_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|it| it.id() == id)
    }

    /// From 0 to 1.
    pub fn gain(self) -> f64 {
        match self {
            Self::Off => 0.0,
            Self::Quiet => 0.25,
            Self::Medium => 0.5,
            Self::Loud => 1.0,
        }
    }
}

/// Sounds with a volume of their own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    /// And transit.
    Traffic,
    Works,
    People,
    Weather,
}

pub const GROUPS: [Group; 4] = [Group::Traffic, Group::Works, Group::People, Group::Weather];

impl Group {
    pub fn id(self) -> &'static str {
        match self {
            Self::Traffic => "traffic",
            Self::Works => "works",
            Self::People => "people",
            Self::Weather => "weather",
        }
    }

    pub fn of_id(id: &str) -> Option<Self> {
        GROUPS.into_iter().find(|it| it.id() == id)
    }
}

/// How loud players want each group, as a share of the volume of the game.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Levels([Volume; GROUPS.len()]);

impl Default for Levels {
    fn default() -> Self {
        Self([Volume::Loud; GROUPS.len()])
    }
}

impl Levels {
    pub fn of(&self, group: Group) -> Volume {
        self.0[group as usize]
    }

    pub fn set(&mut self, group: Group, volume: Volume) {
        self.0[group as usize] = volume;
    }

    /// What is left of a mix.
    pub fn apply(&self, mut mix: Mix) -> Mix {
        for (layer, voice) in LAYERS.into_iter().zip(&mut mix) {
            voice.volume *= self.of(layer.group()).gain();
        }
        mix
    }
}

/// Something that makes a sound.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Source {
    pub layer: Layer,
    /// In cells.
    pub at: Point,
    pub loudness: f64,
}

/// How a layer sounds now.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Voice {
    /// From 0 to 1.
    pub volume: f64,
    /// From -1 for the left to 1 for the right.
    pub side: f64,
}

/// In the order of `LAYERS`.
pub type Mix = [Voice; LAYERS.len()];

/// Beyond the edge of the screen, sounds fade out over this share of half of it.
const FADE: f64 = 0.6;
/// How far to a side the edge of the screen sounds.
const WIDTH: f64 = 0.8;
/// At this zoom, sounds are half as loud as they can be.
const HALF_ZOOM: f64 = 0.6;
/// How loud vehicles that wait are, next to those that drive.
const IDLE: f64 = 0.4;
/// Air is wetter than this when it rains.
const DAMP: f64 = 0.6;

/// All in the city that makes a sound. `people` is where they walk.
pub fn sources(city: &City, people: impl Iterator<Item = Point>) -> Vec<Source> {
    let on_street = city.on_street();
    let sirens = on_street.iter().filter(|it| has_siren(&it.fleet));
    let sirens: Vec<_> = sirens
        .map(|it| Source {
            layer: Layer::Sirens,
            at: Point::new(it.x, it.y),
            loudness: 1.0,
        })
        .collect();
    let vehicles = on_street.into_iter().filter_map(of_vehicle);
    let width = city.world.terrain().grid.width;
    let lots = city.buildings().on_lots().iter();
    let sites = lots.filter(|(_, it)| it.status == LotBuildingStatus::Construction);
    let sites = sites.map(|(&cell, _)| Source {
        layer: Layer::Works,
        at: Point::new((cell % width) as f64, (cell / width) as f64),
        loudness: 1.0,
    });
    let people = people.map(|at| Source {
        layer: Layer::People,
        at,
        loudness: 1.0,
    });
    let all = vehicles.chain(sites).chain(people);
    all.chain(sirens).collect()
}

/// Nobody needs a siren to collect garbage, or to go home.
fn has_siren(fleet: &Fleet) -> bool {
    match fleet {
        Fleet::Service(kind, SavedDuty::Outbound) => match kind {
            SavedResponderKind::FireEngine
            | SavedResponderKind::PatrolCar
            | SavedResponderKind::Ambulance => true,
            SavedResponderKind::GarbageTruck => false,
        },
        _ => false,
    }
}

fn of_vehicle(vehicle: OnStreet) -> Option<Source> {
    let (layer, loudness) = match vehicle.fleet {
        Fleet::Private => (Layer::Traffic, 1.0),
        Fleet::Transit { mode, .. } => match mode {
            TransitMode::Tram => (Layer::Trams, 1.0),
            // It drives below the ground.
            TransitMode::Metro => return None,
            TransitMode::Bus | TransitMode::Brt => (Layer::Traffic, 2.0),
        },
        Fleet::Service(..) | Fleet::Freight { .. } => (Layer::Traffic, 2.0),
    };
    let share = if vehicle.is_queued { IDLE } else { 1.0 };
    Some(Source {
        layer,
        at: Point::new(vehicle.x, vehicle.y),
        loudness: loudness * share,
    })
}

/// `find` says where places are on the screen, from -1 to 1 in both directions, if they can
/// be. `zoom` is that of the flat map.
pub fn mix(
    city: &City,
    sources: &[Source],
    find: impl Fn(Point) -> Option<(f64, f64)>,
    zoom: f64,
) -> Mix {
    let mut all = [(0.0, 0.0); LAYERS.len()];
    for it in sources {
        let Some((x, y)) = find(it.at) else { continue };
        let beyond = f64::max(x.abs(), y.abs()) - 1.0;
        let heard = it.loudness * clamp01(1.0 - beyond / FADE);
        let (loudness, side) = &mut all[it.layer as usize];
        *loudness += heard;
        *side += heard * x.clamp(-1.0, 1.0);
    }
    let near = zoom / (zoom + HALF_ZOOM);
    let mut mix = LAYERS.map(|layer| {
        let (loudness, side) = all[layer as usize];
        if loudness <= 0.0 {
            return Voice::default();
        }
        Voice {
            volume: near * loudness / (loudness + layer.half()),
            side: WIDTH * side / loudness,
        }
    });
    let storm = city.storm().map_or(0.0, |it| it.strength);
    let (weather, wetness) = city.weather();
    // Snow falls without a sound.
    let is_frozen = weather.reference_temperature <= 0.0;
    let shower = clamp01((wetness - DAMP) / (1.0 - DAMP));
    mix[Layer::Wind as usize].volume = storm;
    mix[Layer::Rain as usize].volume = if is_frozen {
        0.0
    } else {
        f64::max(storm, shower)
    };
    mix
}

#[cfg(test)]
mod tests {
    use super::*;

    fn living() -> City {
        City::living().ok().unwrap()
    }

    fn at(x: f64, layer: Layer) -> Source {
        Source {
            layer,
            at: Point::new(x, 0.0),
            loudness: 1.0,
        }
    }

    fn here(at: Point) -> Option<(f64, f64)> {
        Some((at.x, at.y))
    }

    fn voice(mix: &Mix, layer: Layer) -> Voice {
        mix[layer as usize]
    }

    #[test]
    fn sounds_come_from_where_things_are() {
        let city = living();
        let hear = |x: f64, zoom| {
            let mix = mix(&city, &[at(x, Layer::Works)], here, zoom);
            assert_eq!(voice(&mix, Layer::People), Voice::default());
            voice(&mix, Layer::Works)
        };
        let middle = hear(0.0, 1.0);
        assert!(middle.volume > 0.0 && middle.volume < 1.0);
        assert_eq!(middle.side, 0.0);
        assert!(hear(-0.9, 1.0).side < -0.5 && hear(0.9, 1.0).side > 0.5);
        assert_eq!(hear(0.9, 1.0).volume, middle.volume);
        // A little farther it fades, and then it is gone.
        let edge = hear(1.3, 1.0).volume;
        assert!(edge > 0.0 && edge < middle.volume);
        assert_eq!(hear(1.7, 1.0), Voice::default());
        assert!(hear(0.0, 2.0).volume > middle.volume);
        let behind = mix(&city, &[at(0.0, Layer::Works)], |_| None, 1.0);
        assert_eq!(voice(&behind, Layer::Works), Voice::default());
    }

    #[test]
    fn many_sounds_are_louder_but_never_too_loud() {
        let city = living();
        let hear = |count| {
            let all = vec![at(0.0, Layer::Traffic); count];
            voice(&mix(&city, &all, here, 1.0), Layer::Traffic).volume
        };
        assert!(hear(1) > 0.0 && hear(10) > hear(1) && hear(100) > hear(10));
        assert!(hear(100_000) <= 1.0);
    }

    #[test]
    fn the_city_makes_its_own_sounds() {
        let mut city = living();
        let count = |city: &City, layer| {
            let people = [Point::new(3.0, 4.0)].into_iter();
            let all = sources(city, people);
            all.iter().filter(|it| it.layer == layer).count()
        };
        for _ in 0..100 {
            city.step().unwrap();
        }
        assert!(count(&city, Layer::Traffic) > 0);
        assert_eq!(count(&city, Layer::People), 1);
        let sites = city.buildings().on_lots().values();
        let sites = sites.filter(|it| it.status == LotBuildingStatus::Construction);
        assert_eq!(count(&city, Layer::Works), sites.count());
        let empty = City::starter().ok().unwrap();
        assert!(sources(&empty, std::iter::empty()).is_empty());
    }

    #[test]
    fn services_on_their_way_to_a_call_have_sirens() {
        use SavedResponderKind::{Ambulance, FireEngine, GarbageTruck, PatrolCar};
        for kind in [Ambulance, FireEngine, PatrolCar] {
            assert!(has_siren(&Fleet::Service(kind, SavedDuty::Outbound)));
            assert!(!has_siren(&Fleet::Service(kind, SavedDuty::Servicing)));
            assert!(!has_siren(&Fleet::Service(kind, SavedDuty::Returning)));
        }
        let collects = Fleet::Service(GarbageTruck, SavedDuty::Outbound);
        assert!(!has_siren(&collects) && !has_siren(&Fleet::Private));
        // They also hum like all other vehicles.
        let mut city = living();
        let mut most = 0;
        for _ in 0..600 {
            city.step().unwrap();
            let on_street = city.on_street();
            let calls = on_street.iter().filter(|it| has_siren(&it.fleet)).count();
            let all = sources(&city, std::iter::empty());
            let of = |layer| all.iter().filter(|it| it.layer == layer).count();
            assert_eq!(of(Layer::Sirens), calls);
            assert!(of(Layer::Traffic) >= calls);
            most = most.max(calls);
        }
        assert!(most > 0, "nobody called");
    }

    #[test]
    fn storms_bring_wind_and_rain() {
        let mut city = living();
        let hear = |city: &City, layer| voice(&mix(city, &[], here, 1.0), layer).volume;
        let mut has_rained = false;
        let mut has_been_dry = false;
        for tick in 0..12_000 {
            city.tick = tick;
            let (rain, wind) = (hear(&city, Layer::Rain), hear(&city, Layer::Wind));
            let storm = city.storm();
            assert_eq!(wind > 0.0, storm.is_some(), "{tick}");
            let is_frozen = city.weather().0.reference_temperature <= 0.0;
            assert!(!is_frozen || rain == 0.0, "{tick}");
            if storm.is_some() && !is_frozen {
                assert!(rain >= 0.5, "{tick}");
            }
            has_rained |= storm.is_none() && rain > 0.0;
            has_been_dry |= rain == 0.0 && !is_frozen;
        }
        assert!(has_rained && has_been_dry);
    }

    #[test]
    fn each_kind_of_sound_has_its_own_volume() {
        let loud = LAYERS.map(|_| Voice {
            volume: 0.8,
            side: 0.5,
        });
        let mut levels = Levels::default();
        assert_eq!(
            levels.apply(loud),
            loud,
            "nothing changes unless players choose"
        );
        levels.set(Group::Traffic, Volume::Off);
        levels.set(Group::Weather, Volume::Medium);
        assert_eq!(levels.of(Group::Traffic), Volume::Off);
        let left = levels.apply(loud);
        let volumes = left.map(|it| it.volume);
        assert_eq!(volumes, [0.0, 0.0, 0.8, 0.8, 0.4, 0.4, 0.0]);
        assert!(left.iter().all(|it| it.side == 0.5));
        for it in GROUPS {
            assert_eq!(Group::of_id(it.id()), Some(it));
        }
        assert_eq!(Group::of_id("music"), None);
    }

    #[test]
    fn volumes_have_names() {
        for it in Volume::ALL {
            assert_eq!(Volume::of_id(it.id()), Some(it));
        }
        assert_eq!(Volume::of_id("ear-splitting"), None);
        assert_eq!(Volume::default().gain(), 0.0);
    }
}
