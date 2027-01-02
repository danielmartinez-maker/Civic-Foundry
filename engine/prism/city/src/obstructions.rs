//! Crashes, road works and whatever else is in the way on streets.

use crate::Invalid;
use std::collections::{BTreeMap, HashSet, VecDeque};

use prism_domain::cadastre::id_order::compare_ids;
use prism_domain::js_math::is_safe_integer;
pub use prism_domain::obstructions::Obstruction;
use prism_domain::obstructions::{NeededHelp, ObstructionKind, SavedObstructions};
use prism_world::drainage::Grid;
use serde::Serialize;

use crate::calls::{CallKind, CrashSite};
use crate::congestion::Congestion;
use crate::junctions::Junctions;
use crate::network::Network;
use crate::pavement::Pavement;
use crate::signals::Control;
use crate::storms::{Storm, fells};
use crate::weather::{hash_unit, wetness};
use crate::{earthquakes, floods};

const TICKS_PER_CRASHES: u64 = 5;
/// Crashes and road works are remembered this long after they are gone.
const MEMORY_TICKS: u64 = 300;
const RISK_PER_VEHICLE: f64 = 0.00006;
const HIGHEST_RISK: f64 = 0.08;

const FEWEST_WORK_TICKS: f64 = 10.0;
const MOST_WORK_TICKS: f64 = 120.0;
const MOST_WORKS: usize = 8;
/// How much of a street road works leave open.
pub const WORKS_OPEN_SHARE: f64 = 0.6;
pub const WORKS_DELAY: f64 = 8.0;

/// Storms throw trees onto streets this often.
const TICKS_PER_TREES: u64 = 10;
/// How many can lie there at once, and for how many streets there is one.
const MOST_TREES: usize = 8;
const STREETS_PER_TREE: usize = 15;
const TREE_DELAY: f64 = 20.0;
/// What the names of fallen trees start with.
const TREE: &str = "tree:";
/// What the names of flooded streets start with.
const FLOOD: &str = "flood:";
const FLOOD_DELAY: f64 = 20.0;
/// What the names of rubble on streets start with.
const RUBBLE: &str = "rubble:";
const RUBBLE_DELAY: f64 = 20.0;
/// What the name of a march starts with.
const MARCH: &str = "march:";
const MARCH_DELAY: f64 = 20.0;

/// A detour is only looked for along this many streets.
const MOST_STREETS_EXAMINED: usize = 2048;

/// Read-only snapshot of actual active network obstructions.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct IncidentReport {
    pub active_records: usize,
    /// Crash, breakdown, closure, hazard, respectively.
    pub by_kind: [usize; 4],
    pub affected_links: usize,
    pub capacity_closed_directions: usize,
    pub lane_only_directions: usize,
    pub next_end_tick: Option<u64>,
    /// Up to eight affected links, ranked by capacity, lane loss and delay.
    pub worst: Vec<IncidentLink>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct IncidentLink {
    pub segment_id: String,
    pub ends: [usize; 2],
    /// In ends[0] -> ends[1] order, followed by the reverse.
    pub effects: [Effect; 2],
}

impl IncidentLink {
    fn capacity(&self) -> f64 {
        self.effects[0].open_share.min(self.effects[1].open_share)
    }

    fn lane_loss(&self) -> usize {
        self.effects
            .iter()
            .filter(|effect| effect.has_no_lanes)
            .count()
    }

    fn delay(&self) -> f64 {
        self.effects[0].delay.max(self.effects[1].delay)
    }
}

/// What obstructions do to a carriageway.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Effect {
    /// From 0 to 1.
    pub open_share: f64,
    /// Ticks that it takes longer to get through.
    pub delay: f64,
    /// Cars and bicycles find no lane that is open.
    pub has_no_lanes: bool,
}

impl Effect {
    pub(crate) const NONE: Self = Self {
        open_share: 1.0,
        delay: 0.0,
        has_no_lanes: false,
    };

    pub fn is_closed(&self) -> bool {
        self.open_share <= 0.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Minor,
    Major,
    Severe,
}

impl Severity {
    const ALL: [Self; 3] = [Self::Minor, Self::Major, Self::Severe];

    pub fn name(self) -> &'static str {
        match self {
            Self::Minor => "minor",
            Self::Major => "major",
            Self::Severe => "severe",
        }
    }

    /// Who has to come.
    pub fn call(self) -> CallKind {
        match self {
            Self::Minor => CallKind::Police,
            Self::Major | Self::Severe => CallKind::Medical,
        }
    }

    /// As emergencies count it, from 0 to 1.
    pub fn share(self) -> f64 {
        match self {
            Self::Minor => 0.3,
            Self::Major => 0.6,
            Self::Severe => 0.9,
        }
    }

    /// How much of the street stays open, the delay, and how long it lasts.
    fn effect(self) -> (f64, f64, u64) {
        match self {
            Self::Minor => (0.6, 4.0, 60),
            Self::Major => (0.3, 10.0, 150),
            Self::Severe => (0.0, 20.0, 90),
        }
    }
}

/// A crash that has just happened.
#[derive(Clone, Debug, PartialEq)]
pub struct Crash {
    pub severity: Severity,
    pub site: CrashSite,
}

/// Where a crash is on the map.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct CrashMarker {
    pub id: String,
    pub x: usize,
    pub y: usize,
    pub severity: Severity,
}

/// A tree on a street.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FallenTree {
    pub cell: usize,
    /// When it is gone.
    pub end_tick: u64,
}

/// What makes crashes more or less likely.
pub(crate) struct Risks<'a> {
    pub network: &'a Network,
    pub junctions: &'a Junctions,
    /// By carriageway.
    pub traffic: &'a [Congestion],
    pub pavement: &'a Pavement,
    pub seed: u32,
}

/// A street at a cell where there can be road works.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkSite {
    pub segment_id: String,
    /// The other end of the street.
    pub x: usize,
    pub y: usize,
    /// When the road works there end, if there are any.
    pub end_tick: Option<u64>,
    /// The active work record blocks the whole link, not just some capacity.
    pub complete_closure: bool,
}

/// In the order of the game's checks. Codes are shared with `scripts/prism/`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum WorksRefusal {
    NoStreet = 1,
    /// There is nothing to stop.
    NoWorks = 2,
    Duration = 3,
    /// There are road works already.
    AlreadyThere = 4,
    TooMany = 5,
    /// The physical road detour was absent, already blocked, or unknown.
    NoKnownDetour = 6,
    /// A road transit vehicle still needs this link on an already-started ride.
    ActiveTransitRoute = 7,
    /// A freight truck or responder is presently on the link.
    Occupied = 8,
}

/// Whether one can still get from one end of a street to the other without it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "status", content = "hops", rename_all = "kebab-case")]
pub enum Detour {
    AlreadyBlocked,
    /// With how many streets it has.
    Alternate(u32),
    NoAlternate,
    /// It takes too long to find out.
    Incomplete,
}

/// A topology-only preview and the number of directed links actually examined.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DetourReport {
    pub detour: Detour,
    pub examined: usize,
}

/// In the order of their names. None that is there now or later is on a street or lane
/// that is gone.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Obstructions(Vec<Obstruction>);

impl Obstructions {
    pub fn load(saved: SavedObstructions, network: &Network) -> Result<Self, Invalid> {
        let mut list = saved.incidents;
        if !list.iter().all(is_possible) {
            return Err(Invalid("obstructions"));
        }
        for it in &mut list {
            it.lane_ids.sort();
            it.lane_ids.dedup();
        }
        list.sort_by(|a, b| compare_ids(&a.id, &b.id));
        if list.windows(2).any(|pair| pair[0].id == pair[1].id) {
            return Err(Invalid("obstructions"));
        }
        let mut obstructions = Self(list);
        obstructions.follow_roads(network, saved.current_tick);
        Ok(obstructions)
    }

    /// As a save has them at a tick.
    pub fn saved(&self, tick: u64) -> SavedObstructions {
        SavedObstructions {
            current_tick: tick,
            incidents: self.0.clone(),
        }
    }

    pub fn list(&self) -> &[Obstruction] {
        &self.0
    }

    fn position(&self, name: &str) -> Result<usize, usize> {
        self.0.binary_search_by(|it| compare_ids(&it.id, name))
    }

    pub fn get(&self, name: &str) -> Option<&Obstruction> {
        self.position(name).ok().map(|at| &self.0[at])
    }

    /// Replaces one of the same name.
    fn insert(&mut self, obstruction: Obstruction) {
        match self.position(&obstruction.id) {
            Ok(at) => self.0[at] = obstruction,
            Err(at) => self.0.insert(at, obstruction),
        }
    }

    /// Those that are there at a tick.
    pub fn active(&self, tick: u64) -> impl Iterator<Item = &Obstruction> {
        self.0.iter().filter(move |it| is_active(it, tick))
    }

    /// Ends what is on a street or lane that is gone, and forgets what was still to
    /// come there.
    pub(crate) fn follow_roads(&mut self, network: &Network, tick: u64) {
        self.0.retain_mut(|it| {
            let has_place = || {
                network.segment_way(&it.segment_id).is_some()
                    && it.lane_ids.iter().all(|lane| network.has_lane(lane))
            };
            if it.end_tick <= tick || has_place() {
                return true;
            }
            let was_there = it.start_tick <= tick;
            it.end_tick = tick.max(it.start_tick + 1);
            was_there && !is_works(it)
        });
    }

    /// What they do to each carriageway at a tick.
    pub fn effects(&self, network: &Network, tick: u64) -> Vec<Effect> {
        let mut effects = vec![Effect::NONE; network.carriageways().len()];
        let mut closed: Vec<(usize, HashSet<&str>)> = Vec::new();
        for it in self.active(tick) {
            // What has lost its street stays until the next tick.
            let Some(way) = network.segment_way(&it.segment_id) else {
                continue;
            };
            for way in [way, network.opposite(way)] {
                effects[way].open_share *= it.capacity_multiplier;
                effects[way].delay += it.traversal_penalty_ticks;
                if it.lane_ids.is_empty() {
                    continue;
                }
                let lanes = it.lane_ids.iter().map(String::as_str);
                match closed.iter_mut().find(|(other, _)| *other == way) {
                    Some((_, known)) => known.extend(lanes),
                    None => closed.push((way, lanes.collect())),
                }
            }
        }
        for (way, lanes) in closed {
            let mut all = network.lane_names(way);
            effects[way].has_no_lanes = all.all(|lane| lanes.contains(lane.as_str()));
        }
        effects
    }

    /// On demand only: report existing obstruction effects, never a second policy or history.
    pub fn network_report(&self, network: &Network, tick: u64) -> IncidentReport {
        let mut report = IncidentReport::default();
        let mut segments = BTreeMap::new();
        for incident in self.active(tick) {
            report.active_records += 1;
            let kind = match incident.kind {
                ObstructionKind::Crash => 0,
                ObstructionKind::Breakdown => 1,
                ObstructionKind::Closure => 2,
                ObstructionKind::Hazard => 3,
            };
            report.by_kind[kind] += 1;
            report.next_end_tick = Some(
                report
                    .next_end_tick
                    .map_or(incident.end_tick, |end| end.min(incident.end_tick)),
            );
            if let Some(way) = network.segment_way(&incident.segment_id) {
                segments.insert(incident.segment_id.clone(), way);
            }
        }
        report.affected_links = segments.len();
        if segments.is_empty() {
            return report;
        }
        let effects = self.effects(network, tick);
        for (segment_id, way) in segments {
            let directions = [effects[way], effects[network.opposite(way)]];
            for effect in directions {
                if effect.is_closed() {
                    report.capacity_closed_directions += 1;
                } else if effect.has_no_lanes {
                    report.lane_only_directions += 1;
                }
            }
            report.worst.push(IncidentLink {
                segment_id,
                ends: network.ends_of(way),
                effects: directions,
            });
        }
        report.worst.sort_by(|a, b| {
            a.capacity()
                .total_cmp(&b.capacity())
                .then_with(|| b.lane_loss().cmp(&a.lane_loss()))
                .then_with(|| b.delay().total_cmp(&a.delay()))
                .then_with(|| compare_ids(&a.segment_id, &b.segment_id))
        });
        report.worst.truncate(8);
        report
    }

    /// Lets crashes happen by chance at a tick, and forgets old ones.
    pub(crate) fn happen(&mut self, risks: &Risks, tick: u64) -> Vec<Crash> {
        let Risks { network, seed, .. } = *risks;
        self.0.retain(|it| {
            let is_kept = it.kind != ObstructionKind::Crash && !is_works(it);
            is_kept || it.end_tick.saturating_add(MEMORY_TICKS) >= tick
        });
        if !tick.is_multiple_of(TICKS_PER_CRASHES) {
            return Vec::new();
        }
        let streets = network.carriageways().len() / 2;
        let most = usize::min(6, 1 + streets / 40);
        let active = self.active(tick);
        let mut crashes = active
            .filter(|it| it.kind == ObstructionKind::Crash)
            .count();
        let active = self.active(tick).filter(|it| !is_works(it));
        let mut taken: HashSet<_> = active.map(|it| it.segment_id.clone()).collect();
        let wetness = wetness(seed, tick);
        let mut new = Vec::new();
        for &way in network.ways_by_ends() {
            if crashes >= most {
                break;
            }
            let weight = risks.traffic[way].weighted_vehicles;
            let segment = network.segment_name(way);
            if weight <= 0.0 || taken.contains(&segment) {
                continue;
            }
            let edge = network.edge_name(network.ends_of(way));
            let roll = |what: &str| hash_unit(seed, tick, &format!("{what}|{edge}"));
            if roll("crash") >= risks.of(way, wetness) {
                continue;
            }
            let severity = match roll("severity") {
                roll if roll < 0.05 + wetness * 0.05 => Severity::Severe,
                roll if roll < 0.3 => Severity::Major,
                _ => Severity::Minor,
            };
            let crash = Crash {
                severity,
                site: CrashSite {
                    crash: format!("crash:{tick}:{segment}:{}", severity.name()),
                    anchor: middle(network, way),
                    lanes: network.lane_names(way).take(1).collect(),
                    segment: segment.clone(),
                },
            };
            self.insert(crash.obstruction(tick));
            taken.insert(segment);
            crashes += 1;
            new.push(crash);
        }
        new
    }

    /// Lets one end at a tick, unless it ends sooner.
    pub(crate) fn end_by(&mut self, name: &str, tick: u64) {
        if let Ok(at) = self.position(name) {
            let it = &mut self.0[at];
            it.end_tick = it.end_tick.min(tick.max(it.start_tick + 1));
        }
    }

    /// Crashes on the map.
    pub fn crash_markers(&self, network: &Network, tick: u64) -> Vec<CrashMarker> {
        let marker = |it: &Obstruction| {
            let (_, severity) = it.id.rsplit_once(':')?;
            let mut all = Severity::ALL.into_iter();
            let severity = all.find(|it| it.name() == severity)?;
            let cell = middle(network, network.segment_way(&it.segment_id)?);
            let (x, y) = network.position(network.junction_at(cell)?);
            Some(CrashMarker {
                id: it.id.clone(),
                x,
                y,
                severity,
            })
        };
        let active = self.active(tick);
        let crashes = active.filter(|it| it.kind == ObstructionKind::Crash);
        crashes.filter_map(marker).collect()
    }

    /// Trees on streets, by the cells that stand for these.
    pub fn fallen_trees(&self, network: &Network, tick: u64) -> Vec<FallenTree> {
        let trees = self.active(tick).filter(|it| is_tree(it));
        let trees = trees.filter_map(|it| {
            Some(FallenTree {
                cell: middle(network, network.segment_way(&it.segment_id)?),
                end_tick: it.end_tick,
            })
        });
        trees.collect()
    }

    /// Lets a storm throw trees onto streets at a tick, which lie there for some time.
    /// Forgets those that are gone.
    pub(crate) fn fell_trees(
        &mut self,
        network: &Network,
        seed: u32,
        tick: u64,
        storm: Option<Storm>,
        clearing_ticks: u64,
    ) {
        self.0.retain(|it| !is_tree(it) || it.end_tick > tick);
        let Some(storm) = storm.filter(|_| tick.is_multiple_of(TICKS_PER_TREES)) else {
            return;
        };
        let streets = network.carriageways().len() / 2;
        let most = usize::min(MOST_TREES, 1 + streets / STREETS_PER_TREE);
        let mut trees = self.active(tick).filter(|it| is_tree(it)).count();
        let taken: HashSet<_> = self.active(tick).map(|it| it.segment_id.clone()).collect();
        for &way in network.ways_by_ends() {
            if trees >= most {
                break;
            }
            let segment_id = network.segment_name(way);
            // Both directions of a street have the same name, so one of them is enough.
            if way > network.opposite(way)
                || taken.contains(&segment_id)
                || !fells(seed, tick, &segment_id, storm.strength)
            {
                continue;
            }
            self.insert(Obstruction {
                id: format!("{TREE}{tick}:{segment_id}"),
                kind: ObstructionKind::Hazard,
                segment_id,
                lane_ids: Vec::new(),
                start_tick: tick,
                end_tick: tick + clearing_ticks,
                capacity_multiplier: 0.0,
                traversal_penalty_ticks: TREE_DELAY,
                required_response: NeededHelp::RoadService,
            });
            trees += 1;
        }
    }

    pub(crate) fn expire_rubble(&mut self, tick: u64) {
        self.0.retain(|it| !is_rubble(it) || it.end_tick > tick);
    }

    /// Lets rubble fall at a tick onto the streets that `falls_on` names, by a carriageway
    /// and the name of its street. Forgets what crews cleared.
    pub(crate) fn drop_rubble(
        &mut self,
        network: &Network,
        tick: u64,
        falls_on: impl Fn(usize, &str) -> bool,
    ) {
        for &way in network.ways_by_ends() {
            // Both directions of a street have the same name, so one of them is enough.
            if way > network.opposite(way) {
                continue;
            }
            let segment_id = network.segment_name(way);
            if !falls_on(way, &segment_id) {
                continue;
            }
            self.insert(Obstruction {
                id: format!("{RUBBLE}{segment_id}"),
                kind: ObstructionKind::Hazard,
                segment_id,
                lane_ids: Vec::new(),
                start_tick: tick,
                end_tick: tick + earthquakes::CLEARING_TICKS,
                capacity_multiplier: 0.0,
                traversal_penalty_ticks: RUBBLE_DELAY,
                required_response: NeededHelp::RoadService,
            });
        }
    }

    /// The cells that stand for streets under rubble.
    pub fn rubble(&self, network: &Network, tick: u64) -> Vec<usize> {
        let rubble = self.active(tick).filter(|it| is_rubble(it));
        let ways = rubble.filter_map(|it| network.segment_way(&it.segment_id));
        ways.map(|way| middle(network, way)).collect()
    }

    pub(crate) fn expire_flood(&mut self, tick: u64) {
        self.0.retain(|it| !is_flood(it) || it.end_tick > tick);
    }

    /// Closes a street for a march until a tick.
    pub(crate) fn march_on(&mut self, network: &Network, way: usize, tick: u64, until: u64) {
        let segment_id = network.segment_name(way);
        self.insert(Obstruction {
            id: format!("{MARCH}{segment_id}"),
            kind: ObstructionKind::Hazard,
            segment_id,
            lane_ids: Vec::new(),
            start_tick: tick,
            end_tick: until,
            capacity_multiplier: 0.0,
            traversal_penalty_ticks: MARCH_DELAY,
            required_response: NeededHelp::None,
        });
    }

    /// Everyone goes home. Returns whether there was a march.
    pub(crate) fn end_march(&mut self) -> bool {
        let before = self.0.len();
        self.0.retain(|it| !is_march(it));
        self.0.len() < before
    }

    /// The ends of the street where people march.
    pub(crate) fn march(&self, network: &Network, tick: u64) -> Option<[usize; 2]> {
        let march = self.active(tick).find(|it| is_march(it))?;
        Some(network.ends_of(network.segment_way(&march.segment_id)?))
    }

    /// Closes streets with too much water at one of their ends until the next round, when
    /// the water may be higher or lower. Forgets those that are open again.
    pub(crate) fn drown(&mut self, network: &Network, tick: u64, depths: &BTreeMap<usize, f64>) {
        if depths.is_empty() || !tick.is_multiple_of(floods::TICKS_PER_ROUND) {
            return;
        }
        for &way in network.ways_by_ends() {
            let ends = network.ends_of(way);
            let is_deep = |cell| depths.get(cell).is_some_and(|&it| it > floods::DEEP);
            // Both directions of a street have the same name, so one of them is enough.
            if way > network.opposite(way) || !ends.iter().any(is_deep) {
                continue;
            }
            let segment_id = network.segment_name(way);
            self.insert(Obstruction {
                id: format!("{FLOOD}{segment_id}"),
                kind: ObstructionKind::Hazard,
                segment_id,
                lane_ids: Vec::new(),
                start_tick: tick,
                end_tick: tick + floods::TICKS_PER_ROUND,
                capacity_multiplier: 0.0,
                traversal_penalty_ticks: FLOOD_DELAY,
                required_response: NeededHelp::None,
            });
        }
    }

    /// Whether a call is for a crash that is known, and says the same about it.
    pub(crate) fn has_crash(&self, site: &CrashSite, kind: CallKind) -> bool {
        let mut lanes = site.lanes.clone();
        lanes.sort();
        self.get(&site.crash).is_some_and(|it| {
            let help = match it.required_response {
                NeededHelp::Police => Some(CallKind::Police),
                NeededHelp::Medical => Some(CallKind::Medical),
                NeededHelp::Fire => Some(CallKind::Fire),
                NeededHelp::RoadService | NeededHelp::None => None,
            };
            it.kind == ObstructionKind::Crash
                && it.segment_id == site.segment
                && it.lane_ids == lanes
                && site.tick() == Some(it.start_tick)
                && help == Some(kind)
        })
    }

    /// The streets at a cell, for the player to start road works on.
    pub fn work_sites(&self, network: &Network, cell: usize, tick: u64) -> Vec<WorkSite> {
        let leaving = network
            .junction_at(cell)
            .map_or(&[][..], |at| network.leaving(at));
        leaving
            .iter()
            .map(|&way| {
                let (x, y) = network.position(network.carriageways()[way].to);
                let segment_id = network.segment_name(way);
                let work = self.active_work(&segment_id, tick);
                let end_tick = work.map(|it| it.end_tick);
                WorkSite {
                    segment_id,
                    x,
                    y,
                    end_tick,
                    complete_closure: work.is_some_and(complete_work),
                }
            })
            .collect()
    }

    /// When the road works on a street end, if there are any.
    fn active_work(&self, segment: &str, tick: u64) -> Option<&Obstruction> {
        self.get(&works_name(segment))
            .filter(|it| is_works(it) && is_active(it, tick))
    }

    fn works_end(&self, segment: &str, tick: u64) -> Option<u64> {
        self.active_work(segment, tick).map(|it| it.end_tick)
    }

    fn works(&self, tick: u64) -> impl Iterator<Item = &Obstruction> {
        self.active(tick).filter(|it| is_works(it))
    }

    /// When the next road works end.
    pub fn next_works_end(&self, tick: u64) -> Option<u64> {
        self.works(tick).map(|it| it.end_tick).min()
    }

    /// Starts road works on the street of a carriageway.
    pub(crate) fn start_works(
        &mut self,
        network: &Network,
        way: usize,
        tick: u64,
        duration: f64,
    ) -> Result<(), WorksRefusal> {
        self.start_work(network, way, tick, duration, false)
    }

    /// Complete work shares the original owner, duration and eight-work ceiling.
    pub(crate) fn start_complete_works(
        &mut self,
        network: &Network,
        way: usize,
        tick: u64,
        duration: f64,
    ) -> Result<(), WorksRefusal> {
        self.start_work(network, way, tick, duration, true)
    }

    fn start_work(
        &mut self,
        network: &Network,
        way: usize,
        tick: u64,
        duration: f64,
        complete: bool,
    ) -> Result<(), WorksRefusal> {
        let end = tick as f64 + duration;
        if !(FEWEST_WORK_TICKS..=MOST_WORK_TICKS).contains(&duration)
            || !is_safe_integer(duration)
            || !is_safe_integer(end)
        {
            return Err(WorksRefusal::Duration);
        }
        let segment_id = network.segment_name(way);
        if self.works_end(&segment_id, tick).is_some() {
            return Err(WorksRefusal::AlreadyThere);
        }
        if self.works(tick).count() >= MOST_WORKS {
            return Err(WorksRefusal::TooMany);
        }
        if complete
            && !self
                .detours(network, way, tick)
                .iter()
                .all(|detour| matches!(detour, Detour::Alternate(_)))
        {
            return Err(WorksRefusal::NoKnownDetour);
        }
        self.insert(Obstruction {
            id: works_name(&segment_id),
            kind: ObstructionKind::Closure,
            segment_id,
            lane_ids: Vec::new(),
            start_tick: tick,
            end_tick: end as u64,
            capacity_multiplier: if complete { 0.0 } else { WORKS_OPEN_SHARE },
            traversal_penalty_ticks: if complete { 0.0 } else { WORKS_DELAY },
            required_response: NeededHelp::None,
        });
        Ok(())
    }

    /// Stops the road works on the street of a carriageway.
    pub(crate) fn stop_works(
        &mut self,
        network: &Network,
        way: usize,
        tick: u64,
    ) -> Result<(), WorksRefusal> {
        let segment = network.segment_name(way);
        self.works_end(&segment, tick)
            .ok_or(WorksRefusal::NoWorks)?;
        self.0.retain(|it| it.id != works_name(&segment));
        Ok(())
    }

    /// How much can come into the city at a cell of its border, if road works limit that.
    pub fn import_limit(
        &self,
        network: &Network,
        grid: &Grid,
        cell: usize,
        capacity: f64,
        tick: u64,
    ) -> Option<f64> {
        self.entrance_share(network, grid, cell, tick)
            .map(|share| (capacity * share).floor())
    }

    /// Whether every physical inward path crosses a work site. If a later road edit
    /// removes the detour around a full closure, no new cargo can use that entrance.
    fn entrance_share(
        &self,
        network: &Network,
        grid: &Grid,
        cell: usize,
        tick: u64,
    ) -> Option<f64> {
        self.works(tick).next()?;
        let start = network.junction_at(cell)?;
        let has_works = |way| self.works_end(&network.segment_name(way), tick).is_some();
        let gets_in = |is_open: &dyn Fn(usize) -> bool| {
            let is_inside = |junction| {
                let (x, y) = network.position(junction);
                x > 0 && y > 0 && x + 1 < grid.width && y + 1 < grid.height
            };
            let mut reached = HashSet::from([start]);
            let mut pending = vec![start];
            while let Some(junction) = pending.pop() {
                for &way in network.leaving(junction) {
                    if !is_open(way) {
                        continue;
                    }
                    let to = network.carriageways()[way].to;
                    if is_inside(to) {
                        return true;
                    }
                    if reached.insert(to) {
                        pending.push(to);
                    }
                }
            }
            false
        };
        if !gets_in(&|_| true) {
            return None;
        }
        if self.works(tick).any(complete_work)
            && !gets_in(&|way| {
                self.active_work(&network.segment_name(way), tick)
                    .is_none_or(|work| !complete_work(work))
            })
        {
            return Some(0.0);
        }
        (!gets_in(&|way| !has_works(way))).then_some(WORKS_OPEN_SHARE)
    }

    /// Whether there are ways around a street, for both directions, from that of the
    /// carriageway.
    pub fn detours(&self, network: &Network, way: usize, tick: u64) -> [Detour; 2] {
        self.detour_reports(network, way, tick)
            .map(|report| report.detour)
    }

    /// A preview is bounded by the detour search, not by the number of streets.
    /// Store only affected carriageways, multiplying in incident ID order exactly
    /// as the dense effects pass does, including underflow. The topology preview
    /// has always tested capacity closure, not lane or delay rules.
    pub fn detour_reports(&self, network: &Network, way: usize, tick: u64) -> [DetourReport; 2] {
        let mut shares = BTreeMap::new();
        for it in self.active(tick) {
            if it.capacity_multiplier == 1.0 {
                continue;
            }
            let Some(way) = network.segment_way(&it.segment_id) else {
                continue;
            };
            for way in [way, network.opposite(way)] {
                *shares.entry(way).or_insert(1.0) *= it.capacity_multiplier;
            }
        }
        let is_open = |way: usize| shares.get(&way).is_none_or(|share| *share > 0.0);
        [way, network.opposite(way)].map(|way| detour(network, way, is_open))
    }
}

/// Finds the way with the fewest streets that avoids the one of a carriageway.
fn detour(network: &Network, closed: usize, is_open: impl Fn(usize) -> bool) -> DetourReport {
    if !is_open(closed) {
        return DetourReport {
            detour: Detour::AlreadyBlocked,
            examined: 0,
        };
    }
    let street = [closed, network.opposite(closed)];
    let ends = network.carriageways()[closed];
    let mut reached = HashSet::from([ends.from]);
    let mut pending = VecDeque::from([(ends.from, 0)]);
    let mut examined = 0;
    while let Some((junction, hops)) = pending.pop_front() {
        for &way in network.leaving(junction) {
            if examined == MOST_STREETS_EXAMINED {
                return DetourReport {
                    detour: Detour::Incomplete,
                    examined,
                };
            }
            examined += 1;
            let to = network.carriageways()[way].to;
            if reached.contains(&to) || street.contains(&way) || !is_open(way) {
                continue;
            }
            if to == ends.to {
                return DetourReport {
                    detour: Detour::Alternate(hops + 1),
                    examined,
                };
            }
            reached.insert(to);
            pending.push_back((to, hops + 1));
        }
    }
    DetourReport {
        detour: Detour::NoAlternate,
        examined,
    }
}

impl Risks<'_> {
    /// How likely a crash is on a carriageway, from 0 to 1.
    fn of(&self, way: usize, wetness: f64) -> f64 {
        let network = self.network;
        let to = network.carriageways()[way].to;
        let streets = network.leaving(to).len();
        let geometry = match streets {
            0..=2 => 0.8,
            3 => 1.15,
            _ => 1.4,
        };
        let control = if streets <= 2 {
            0.6
        } else {
            match self.junctions.control(network, to) {
                Control::Signal => 0.7,
                Control::Stop => 1.0,
                // Slow traffic that only meets from the side.
                Control::Roundabout => 0.45,
            }
        };
        let kph = |way| network.road_kind(way).cells_per_second() * 10.0 * 3.6;
        let speed = f64::max(kph(way), kph(network.opposite(way))) / 50.0;
        let wear = 1.0 - self.pavement.condition(network, way);
        let risk = RISK_PER_VEHICLE
            * self.traffic[way].weighted_vehicles
            * (speed * speed)
            * geometry
            * control
            * (1.0 + wear)
            * (1.0 + wetness * 0.9);
        f64::min(HIGHEST_RISK, risk)
    }
}

impl Crash {
    fn obstruction(&self, tick: u64) -> Obstruction {
        let (open_share, delay, ticks) = self.severity.effect();
        Obstruction {
            id: self.site.crash.clone(),
            kind: ObstructionKind::Crash,
            segment_id: self.site.segment.clone(),
            lane_ids: self.site.lanes.clone(),
            start_tick: tick,
            end_tick: tick + ticks,
            capacity_multiplier: open_share,
            traversal_penalty_ticks: delay,
            required_response: match self.severity.call() {
                CallKind::Police => NeededHelp::Police,
                CallKind::Fire | CallKind::Medical | CallKind::Garbage => NeededHelp::Medical,
            },
        }
    }
}

fn is_possible(it: &Obstruction) -> bool {
    !it.id.is_empty()
        && !it.segment_id.is_empty()
        && !it.lane_ids.iter().any(String::is_empty)
        && it.start_tick < it.end_tick
        && is_safe_integer(it.end_tick as f64)
        && (0.0..=1.0).contains(&it.capacity_multiplier)
        && it.traversal_penalty_ticks.is_finite()
        && it.traversal_penalty_ticks >= 0.0
}

fn is_active(it: &Obstruction, tick: u64) -> bool {
    (it.start_tick..it.end_tick).contains(&tick)
}

fn works_name(segment: &str) -> String {
    format!("road-works:{segment}")
}

/// Whether a storm threw it there.
fn is_tree(it: &Obstruction) -> bool {
    it.kind == ObstructionKind::Hazard && it.id.starts_with(TREE)
}

/// Whether it is the water on a street.
fn is_flood(it: &Obstruction) -> bool {
    it.kind == ObstructionKind::Hazard && it.id.starts_with(FLOOD)
}

/// Whether an earthquake threw it there.
fn is_rubble(it: &Obstruction) -> bool {
    it.kind == ObstructionKind::Hazard && it.id.starts_with(RUBBLE)
}

/// Whether people march there.
fn is_march(it: &Obstruction) -> bool {
    it.kind == ObstructionKind::Hazard && it.id.starts_with(MARCH)
}

/// Whether the player had it put there.
fn is_works(it: &Obstruction) -> bool {
    it.kind == ObstructionKind::Closure && it.id == works_name(&it.segment_id)
}

/// A complete work uses the existing zero-capacity closure representation.
fn complete_work(it: &Obstruction) -> bool {
    it.capacity_multiplier == 0.0
}

/// The cell for the middle of a street, which is one of its ends.
fn middle(network: &Network, way: usize) -> usize {
    // To the east or south, cells have higher numbers.
    let [from, to] = network.ends_of(way);
    from.max(to)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::roads::{RoadKind, Roads};

    /// Streets around a block, with one more that leads away from it. Rows of four cells.
    fn block() -> Network {
        let mut cells = vec![None; 12];
        for cell in [0, 1, 2, 3, 4, 6, 8, 9, 10] {
            cells[cell] = Some(RoadKind::Local);
        }
        Network::build(&Roads::from_cells(cells), 4)
    }

    fn way(network: &Network, from: usize, to: usize) -> usize {
        network.way_through([from, to]).unwrap()
    }

    #[test]
    fn road_works_slow_both_directions_until_they_end() {
        let network = block();
        let mut obstructions = Obstructions::default();
        let there = way(&network, 0, 1);
        obstructions.start_works(&network, there, 5, 10.0).unwrap();
        for way in [there, way(&network, 1, 0)] {
            let effect = obstructions.effects(&network, 14)[way];
            assert_eq!((effect.open_share, effect.delay), (0.6, 8.0));
            assert_eq!(obstructions.effects(&network, 15)[way], Effect::NONE);
        }
        let again = obstructions.start_works(&network, there, 14, 10.0);
        assert_eq!(again, Err(WorksRefusal::AlreadyThere));
        let late = obstructions.stop_works(&network, there, 15);
        assert_eq!(late, Err(WorksRefusal::NoWorks));
    }

    #[test]
    fn complete_construction_closure_uses_one_shared_work_and_clear_order() {
        let network = block();
        let selected = way(&network, 0, 1);
        let mut works = Obstructions::default();
        assert_eq!(
            works.start_complete_works(&network, selected, 5, 9.0),
            Err(WorksRefusal::Duration)
        );
        works
            .start_complete_works(&network, selected, 5, 10.0)
            .unwrap();
        let site = works
            .work_sites(&network, 0, 5)
            .into_iter()
            .find(|site| site.segment_id == network.segment_name(selected))
            .unwrap();
        assert!(site.complete_closure);
        assert_eq!(site.end_tick, Some(15));
        assert_eq!(
            works.start_works(&network, selected, 5, 10.0),
            Err(WorksRefusal::AlreadyThere)
        );
        let other = way(&network, 1, 2);
        assert_eq!(
            works.start_complete_works(&network, other, 5, 10.0),
            Err(WorksRefusal::NoKnownDetour)
        );
        works
            .stop_works(&network, network.opposite(selected), 5)
            .unwrap();
        assert_eq!(works.effects(&network, 5)[selected], Effect::NONE);
    }

    #[test]
    fn complete_construction_closure_prevents_import_when_a_later_edit_loses_the_detour() {
        let grid = Grid {
            width: 4,
            height: 4,
        };
        let mut cells = vec![None; grid.len()];
        for cell in [0, 1, 4, 5] {
            cells[cell] = Some(RoadKind::Local);
        }
        let network = Network::build(&Roads::from_cells(cells.clone()), grid.width);
        let mut works = Obstructions::default();
        let selected = way(&network, 0, 1);
        works
            .start_complete_works(&network, selected, 5, 10.0)
            .unwrap();
        assert_eq!(works.import_limit(&network, &grid, 0, 100.0, 5), None);
        cells[4] = None;
        let changed = Network::build(&Roads::from_cells(cells), grid.width);
        works.follow_roads(&changed, 5);
        assert_eq!(works.import_limit(&changed, &grid, 0, 100.0, 5), Some(0.0));
        assert_eq!(works.import_limit(&changed, &grid, 0, 100.0, 15), None);
    }

    #[test]
    fn there_is_a_way_around_a_block_but_not_to_a_dead_end() {
        let network = block();
        let obstructions = Obstructions::default();
        let around = obstructions.detours(&network, way(&network, 0, 1), 0);
        assert_eq!(around, [Detour::Alternate(7); 2]);
        let dead_end = obstructions.detours(&network, way(&network, 2, 3), 0);
        assert_eq!(dead_end, [Detour::NoAlternate; 2]);
    }

    #[test]
    fn network_incident_report_observes_overlap_and_direction() {
        let network = block();
        let mut incidents = Obstructions::default();
        let selected = way(&network, 0, 1);
        let closed = way(&network, 0, 4);
        incidents.start_works(&network, selected, 5, 20.0).unwrap();
        incidents
            .start_complete_works(&network, closed, 5, 10.0)
            .unwrap();
        let segment = network.segment_name(selected);
        incidents.insert(Obstruction {
            id: "test:hazard".to_owned(),
            kind: ObstructionKind::Hazard,
            segment_id: segment.clone(),
            lane_ids: network.lane_names(selected).collect(),
            start_tick: 5,
            end_tick: 20,
            capacity_multiplier: 0.5,
            traversal_penalty_ticks: 4.0,
            required_response: NeededHelp::None,
        });
        let snapshot = incidents.clone();
        let report = incidents.network_report(&network, 6);
        assert_eq!(report.active_records, 3);
        assert_eq!(report.by_kind, [0, 0, 2, 1]);
        assert_eq!(report.affected_links, 2);
        assert_eq!(report.capacity_closed_directions, 2);
        assert_eq!(report.lane_only_directions, 1);
        assert_eq!(report.next_end_tick, Some(15));
        assert_eq!(report.worst[0].segment_id, network.segment_name(closed));
        let partial = report
            .worst
            .iter()
            .find(|r| r.segment_id == segment)
            .unwrap();
        assert_eq!(partial.effects[0].open_share, 0.3);
        assert_eq!(partial.effects[1].open_share, 0.3);
        assert_eq!(partial.effects[0].delay, 12.0);
        assert_eq!(partial.effects[1].delay, 12.0);
        assert_ne!(
            partial.effects[0].has_no_lanes,
            partial.effects[1].has_no_lanes
        );
        assert_eq!(incidents, snapshot);

        incidents.stop_works(&network, closed, 8).unwrap();
        let cleared = incidents.network_report(&network, 8);
        assert_eq!(cleared.active_records, 2);
        assert_eq!(cleared.capacity_closed_directions, 0);
        let expired = incidents.network_report(&network, 25);
        assert_eq!(expired.active_records, 0);
        assert_eq!(expired.next_end_tick, None);
        assert!(expired.worst.is_empty());
    }

    #[test]
    fn network_incident_report_counts_all_links_but_bounds_ranked_rows() {
        let network = Network::build(&Roads::from_cells(vec![Some(RoadKind::Local); 25]), 5);
        let mut incidents = Obstructions::default();
        for (index, way) in (0..network.carriageways().len())
            .step_by(2)
            .take(12)
            .enumerate()
        {
            incidents.insert(Obstruction {
                id: format!("test:{index}"),
                kind: ObstructionKind::Breakdown,
                segment_id: network.segment_name(way),
                lane_ids: Vec::new(),
                start_tick: 0,
                end_tick: 10,
                capacity_multiplier: 0.5,
                traversal_penalty_ticks: index as f64,
                required_response: NeededHelp::None,
            });
        }
        let report = incidents.network_report(&network, 1);
        assert_eq!(report.active_records, 12);
        assert_eq!(report.by_kind, [0, 12, 0, 0]);
        assert_eq!(report.affected_links, 12);
        assert_eq!(report.worst.len(), 8);
        assert_eq!(report.worst[0].delay(), 11.0);
        let actual = incidents.effects(&network, 1);
        for row in report.worst {
            let way = network.segment_way(&row.segment_id).unwrap();
            assert_eq!(row.effects, [actual[way], actual[network.opposite(way)]]);
        }
    }

    #[test]
    fn sparse_closure_preview_agrees_with_dense_effects() {
        let network = block();
        let mut obstructions = Obstructions::default();
        let segment = network.segment_name(way(&network, 0, 1));
        for (i, share) in [0.0, 0.5, 0.5, 1.0].into_iter().enumerate() {
            obstructions.insert(Obstruction {
                id: format!("test:{i}"),
                kind: ObstructionKind::Closure,
                segment_id: segment.clone(),
                lane_ids: network.lane_names(way(&network, 0, 1)).collect(),
                start_tick: if i == 0 { 5 } else { 0 },
                end_tick: 10,
                capacity_multiplier: share,
                traversal_penalty_ticks: 4.0,
                required_response: NeededHelp::Police,
            });
        }
        for tick in [0, 4, 5, 9, 10] {
            let dense = obstructions.effects(&network, tick);
            for selected in 0..network.carriageways().len() {
                let report = obstructions.detour_reports(&network, selected, tick);
                let expected = [selected, network.opposite(selected)]
                    .map(|w| detour(&network, w, |w| !dense[w].is_closed()));
                assert_eq!(report, expected);
                assert!(report.iter().all(|r| r.examined <= MOST_STREETS_EXAMINED));
            }
        }
        assert_eq!(
            obstructions.detour_reports(&network, way(&network, 0, 1), 5)[0].examined,
            0
        );
        assert!(obstructions.detour_reports(&network, way(&network, 0, 1), 10)[0].examined > 0);
    }

    #[test]
    fn sparse_closure_preview_keeps_the_work_limit_and_underflow() {
        let width = 48;
        let mut cells = vec![Some(RoadKind::Local); width * width];
        cells[1] = None;
        let network = Network::build(&Roads::from_cells(cells), width);
        let selected = way(&network, 0, width);
        let mut obstructions = Obstructions::default();
        let report = obstructions.detour_reports(&network, selected, 0);
        assert_eq!(report[0].detour, Detour::NoAlternate);
        assert_eq!(
            report[1],
            DetourReport {
                detour: Detour::Incomplete,
                examined: MOST_STREETS_EXAMINED,
            }
        );
        let segment_id = network.segment_name(selected);
        // Neither incident alone closes capacity, but their product is zero.
        for id in ["one", "two"] {
            obstructions.insert(Obstruction {
                id: id.to_owned(),
                kind: ObstructionKind::Closure,
                segment_id: segment_id.clone(),
                lane_ids: Vec::new(),
                start_tick: 0,
                end_tick: 10,
                capacity_multiplier: f64::MIN_POSITIVE,
                traversal_penalty_ticks: 0.0,
                required_response: NeededHelp::Police,
            });
        }
        assert_eq!(obstructions.effects(&network, 0)[selected].open_share, 0.0);
        assert_eq!(
            obstructions.detour_reports(&network, selected, 0),
            [DetourReport {
                detour: Detour::AlreadyBlocked,
                examined: 0
            }; 2]
        );
        assert_eq!(obstructions.detour_reports(&network, selected, 10), report);
    }

    /// Run manually to compare the old dense preprocessing with the sparse preview.
    /// There is deliberately no timing threshold in CI.
    #[test]
    #[ignore = "manual warm closure preview benchmark"]
    fn benchmark_sparse_closure_preview() {
        use std::hint::black_box;
        use std::time::Instant;
        let width = 96;
        let cells = vec![Some(RoadKind::Local); width * width];
        let network = Network::build(&Roads::from_cells(cells), width);
        let mut obstructions = Obstructions::default();
        obstructions
            .start_works(&network, way(&network, 0, 1), 0, 10.0)
            .unwrap();
        let selected = way(&network, width * 48 + 48, width * 48 + 49);
        let dense = || {
            let effects = obstructions.effects(&network, 1);
            [selected, network.opposite(selected)]
                .map(|w| detour(&network, w, |w| !effects[w].is_closed()))
        };
        let sparse = || obstructions.detour_reports(&network, selected, 1);
        assert_eq!(dense(), sparse());
        for _ in 0..20 {
            black_box(dense());
            black_box(sparse());
        }
        let mut dense_ns = Vec::new();
        let mut sparse_ns = Vec::new();
        for _ in 0..300 {
            let start = Instant::now();
            black_box(dense());
            dense_ns.push(start.elapsed().as_nanos());
            let start = Instant::now();
            black_box(sparse());
            sparse_ns.push(start.elapsed().as_nanos());
        }
        dense_ns.sort_unstable();
        sparse_ns.sort_unstable();
        println!(
            "ways={} affected=2 calls=300 median_dense_ns={} median_sparse_ns={} dense_effect_bytes={} reports={:?}",
            network.carriageways().len(),
            dense_ns[150],
            sparse_ns[150],
            network.carriageways().len() * std::mem::size_of::<Effect>(),
            sparse()
        );
    }

    #[test]
    fn crashes_are_rarest_at_roundabouts() {
        let network = block();
        let traffic = vec![Congestion::of(RoadKind::Local, 2.0); network.carriageways().len()];
        let risk = |control| {
            let mut junctions = Junctions::default();
            junctions.set_control(&network, 2, control).unwrap();
            let risks = Risks {
                network: &network,
                junctions: &junctions,
                traffic: &traffic,
                pavement: &Pavement::default(),
                seed: 1,
            };
            risks.of(way(&network, 1, 2), 0.0)
        };
        let round = risk(Control::Roundabout);
        assert!(round > 0.0 && round < risk(Control::Signal));
        assert!(risk(Control::Signal) < risk(Control::Stop));
    }

    #[test]
    fn crashes_end_with_their_street_but_road_works_are_forgotten() {
        let network = block();
        let street = way(&network, 2, 3);
        let mut obstructions = Obstructions::default();
        obstructions.start_works(&network, street, 5, 50.0).unwrap();
        let segment = network.segment_name(street);
        let crash = Crash {
            severity: Severity::Major,
            site: CrashSite {
                crash: format!("crash:5:{segment}:major"),
                anchor: 3,
                lanes: network.lane_names(street).take(1).collect(),
                segment,
            },
        };
        obstructions.insert(crash.obstruction(5));

        let mut cells = vec![None; 12];
        cells[0] = Some(RoadKind::Local);
        cells[1] = Some(RoadKind::Local);
        let left = Network::build(&Roads::from_cells(cells), 4);
        obstructions.follow_roads(&left, 9);
        let ends: Vec<_> = obstructions.list().iter().map(|it| it.end_tick).collect();
        assert_eq!(ends, [9]);
    }
}
