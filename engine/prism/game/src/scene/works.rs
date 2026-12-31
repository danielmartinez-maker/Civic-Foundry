//! Building sites that go on without steps, and what happens when a building is finished,
//! torn down, replaced or renovated. Only this game has it. The city decides when all of
//! that happens; this only shows it.

use std::f64::consts::TAU;
use std::rc::Rc;

use prism_domain::math::{cos, exp, sin};

use super::art::{Picture, visual_hash};
use super::camera::Point;
use super::daylight::Glow;
use super::drawing::{Drawing, Outline, see_through, solid, stroke};
use super::extras::{PEOPLE_ANGLES, PERSON, Person, angle};
use super::look::{Cut, Dyes, Shown, of_worker};

/// How long a tick takes at normal speed.
const TICK_MS: f64 = 100.0;
/// How long a finished building bounces.
const BOUNCE_MS: f64 = 900.0;
const SINK_MS: f64 = 1500.0;
const SWAP_MS: f64 = 2200.0;

/// A share of the construction, from 0 to 1, in which something changes.
type Phase = (f64, f64);
const FOUNDATION: Phase = (0.15, 0.24);
/// Sites without a crane take longer, as there is nothing else to see there.
const FRAME: Phase = (0.35, 0.62);
const FRAME_WITH_CRANE: Phase = (0.35, 0.45);
const FACADE: Phase = (0.7, 0.77);
const SCAFFOLD: Phase = (0.7, 0.78);
const RISE: Phase = (0.78, 0.96);
const CLEARING: Phase = (0.96, 1.0);

fn share(at: f64, (from, to): Phase) -> f64 {
    ((at - from) / (to - from)).clamp(0.0, 1.0)
}

/// What is being built on a lot.
#[derive(Clone, Debug, PartialEq)]
pub struct Work {
    /// The site in its four stages.
    pub stages: [Picture; 4],
    pub finished: Picture,
    pub dyes: Dyes,
    /// In ticks.
    pub start: f64,
    pub end: f64,
    pub has_crane: bool,
    /// Of the four stages and the finished building, in logical pixels.
    pub heights: [f64; 5],
}

/// When something is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Clock {
    /// The time in the city.
    pub ms: f64,
    /// Whether the player wants less movement.
    pub is_still: bool,
}

/// What to draw in place of a picture, all of it from the middle of the cell.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Scenery {
    pub back: Drawing,
    pub shown: Vec<Shown>,
    pub front: Drawing,
    /// Lamps, which stay as they are at night.
    pub lamps: Drawing,
    /// Light from them.
    pub glows: Vec<Glow>,
    /// People in front of everything else.
    pub people: Vec<Shown>,
    pub top: Drawing,
}

/// Numbers from 0 to 1 that only depend on what they are for.
fn random(seed: u32, number: u32) -> f64 {
    let mixed = (seed ^ number.wrapping_mul(0x9e37_79b9)).wrapping_mul(0x85eb_ca6b);
    let mixed = (mixed ^ (mixed >> 13)).wrapping_mul(0xc2b2_ae35);
    f64::from(mixed ^ (mixed >> 16)) / 4_294_967_296.0
}

/// From cells away from the middle, as the camera sees them, to pixels.
fn away(x: f64, y: f64) -> Point {
    Point::new((x - y) * 32.0, (x + y) * 16.0)
}

impl Work {
    /// From 0 to 1.
    pub fn progress(&self, ms: f64) -> f64 {
        ((ms / TICK_MS - self.start) / f64::max(1.0, self.end - self.start)).clamp(0.0, 1.0)
    }

    fn steps(&self) -> [Phase; 4] {
        let frame = if self.has_crane {
            FRAME_WITH_CRANE
        } else {
            FRAME
        };
        [FOUNDATION, frame, FACADE, RISE]
    }

    /// All that is below the site at some time, from its start to the finished building.
    pub fn below(&self, what: fn(Picture) -> Option<Picture>) -> impl Iterator<Item = Picture> {
        let all = self.stages.into_iter().chain([self.finished]);
        all.filter_map(what)
    }

    /// How much of the ground or shadow of a stage is there. The finished building is the
    /// stage after the last one.
    pub fn laid(&self, stage: usize, is_shadow: bool, ms: f64) -> f64 {
        let progress = self.progress(ms);
        let steps = self.steps();
        let grown = |stage: usize| match stage {
            0 => 1.0,
            1..=4 => share(progress, steps[stage - 1]),
            _ => 0.0,
        };
        let (own, next) = (grown(stage), grown(stage + 1));
        if is_shadow {
            return own * (1.0 - next);
        }
        if next >= 1.0 {
            return 0.0;
        }
        match stage {
            // Below the slab the ground is dark, which nobody should see.
            1 => share(own, (0.9, 1.0)),
            _ => (own * 3.0).min(1.0),
        }
    }

    /// Whether the crane is whole and still needed.
    pub fn has_hook(&self, ms: f64) -> bool {
        let progress = self.progress(ms);
        self.has_crane && progress >= FRAME_WITH_CRANE.1 && progress < RISE.0
    }

    pub fn draw(&self, name: &str, at: Point, clock: Clock) -> Scenery {
        let seed = visual_hash(name);
        let progress = self.progress(clock.ms);
        let steps = self.steps();
        let step = steps.iter().rposition(|&(from, _)| progress >= from);
        let mut scenery = Scenery::default();
        let picture = |at: usize| match self.stages.get(at) {
            Some(&stage) => (stage, [0; 3]),
            None => (self.finished, self.dyes),
        };
        let now = step.map_or(0, |it| it + 1);
        let (picture_now, dyes) = picture(now);
        let shown = Shown::new(picture_now, at).dyed(dyes);
        let grown = step.map_or(1.0, |it| share(progress, steps[it]));
        let mut is_busy = false;
        if grown < 1.0 {
            is_busy = true;
            let (before, _) = picture(now - 1);
            let highest = f64::max(self.heights[now], self.heights[now - 1]) + 1.0;
            let height = highest * grown;
            scenery
                .shown
                .push(Shown::new(before, at).cut(Cut::Above(height)));
            scenery.shown.push(shown.cut(Cut::Below(height)));
        } else {
            scenery.shown.push(shown);
        }
        let scaffold = share(progress, SCAFFOLD) - share(progress, CLEARING);
        if scaffold > 0.0 {
            let height = around(self.heights[4]);
            scaffolding(seed, height * scaffold, &mut scenery.front);
        }
        if !clock.is_still {
            if is_busy {
                dust(seed, clock.ms, 0.6, &mut scenery.top);
            }
            if progress >= FRAME.0 && progress < RISE.0 {
                let height = self.heights[2].min(60.0);
                sparks(seed, clock.ms, height * grown.max(0.3), &mut scenery.top);
            }
        }
        let is_early = progress < FRAME.0;
        scenery.people = workers(seed, at, is_early, clock);
        scenery
    }
}

/// How high a scaffold has to be. Heights of pictures are measured as if all of a building
/// were at the front of its lot, so they are too large by half of the lot.
fn around(height: f64) -> f64 {
    (height - 13.0).clamp(10.0, 150.0)
}

/// Poles, planks and a net in front of the two walls that players see.
fn scaffolding(seed: u32, height: f64, drawing: &mut Drawing) {
    const REACH: f64 = 0.43;
    const BAYS: usize = 5;
    const LEVEL: f64 = 6.0;
    if height < 2.0 {
        return;
    }
    let up = |at: Point, z: f64| Point::new(at.x, at.y - z);
    let walls = [
        [away(-REACH, REACH), away(REACH, REACH)],
        [away(REACH, REACH), away(REACH, -REACH)],
    ];
    for (wall, [from, to]) in (0..).zip(walls) {
        let along = |at: usize| from + (to - from) * (at as f64 / BAYS as f64);
        let levels = (height / LEVEL).ceil() as usize;
        for bay in 0..BAYS {
            let (a, b) = (along(bay), along(bay + 1));
            // Some of the net is not there yet.
            let color = if wall == 0 { 0x4f_9f74 } else { 0x3d_8763 };
            for level in 0..levels {
                let number = wall * 1000 + bay as u32 * 100 + level as u32;
                if random(seed, number) < 0.22 {
                    continue;
                }
                let low = level as f64 * LEVEL;
                let high = f64::min(low + LEVEL, height);
                let net = [up(a, low), up(b, low), up(b, high), up(a, high)];
                drawing.polygon(&net, see_through(color, 0.3));
            }
        }
        for level in 1..=levels {
            let z = f64::min(level as f64 * LEVEL, height);
            let plank = Outline::line(up(from, z), up(to, z));
            drawing.trace(plank, stroke(solid(0xd2_ac6c), 1.0));
        }
        let poles = (0..=BAYS).map(|at| vec![along(at), up(along(at), height + 1.5)]);
        let poles = Outline::Lines(poles.collect());
        drawing.trace(poles, stroke(solid(0x8f_999d), 0.7));
    }
}

/// Small clouds that rise at the foot of the walls.
fn dust(seed: u32, ms: f64, strength: f64, drawing: &mut Drawing) {
    const LIFE_MS: f64 = 1100.0;
    for puff in 0..9 {
        let time = ms / LIFE_MS + random(seed, puff);
        let (age, life) = (time.fract(), time.floor() as u32 % 1000);
        let place = random(seed, 100 + puff + life * 16) * 2.0;
        let foot = if place < 1.0 {
            away(place * 0.9 - 0.45, 0.45)
        } else {
            away(0.45, (place - 1.0) * 0.9 - 0.45)
        };
        let at = foot + Point::new(age * 5.0, -2.0 - age * 9.0);
        let opacity = strength * (1.0 - age) * f64::min(1.0, age * 6.0);
        cloud(at, 2.0 + age * 4.5, opacity, drawing);
    }
}

fn cloud(at: Point, radius: f64, opacity: f64, drawing: &mut Drawing) {
    let round = Outline::Ellipse(at, radius, radius * 0.75);
    drawing.fill(round, see_through(0xe2_d6bf, opacity * 0.55));
    let light = at - Point::new(radius * 0.25, radius * 0.25);
    let round = Outline::Ellipse(light, radius * 0.6, radius * 0.45);
    drawing.fill(round, see_through(0xf6_eedd, opacity * 0.6));
}

/// Someone welds the frame now and then.
fn sparks(seed: u32, ms: f64, height: f64, drawing: &mut Drawing) {
    let slot = (ms / 900.0).floor() as u32 % 10_000;
    if random(seed, slot) < 0.45 {
        return;
    }
    let flicker = (ms / 45.0).floor() as u32 % 100_000;
    if random(seed, flicker + 7) < 0.3 {
        return;
    }
    let along = random(seed, slot + 20_000) * 0.7 - 0.35;
    let foot = if slot.is_multiple_of(2) {
        away(along, 0.36)
    } else {
        away(0.36, along)
    };
    let at = foot - Point::new(0.0, height * (0.3 + 0.6 * random(seed, slot + 40_000)));
    drawing.fill(Outline::circle(at, 4.5), see_through(0x8f_c8ff, 0.32));
    drawing.fill(Outline::circle(at, 1.3), solid(0xff_ffff));
    let rays = (0..4).map(|ray| {
        let turn = random(seed, flicker * 5 + ray) * TAU;
        let (sin, cos) = (sin(turn), cos(turn));
        let reach = 2.0 + 4.0 * random(seed, flicker * 5 + ray + 9);
        let end = at + Point::new(cos * reach, sin.abs() * reach * 0.8);
        vec![at + (end - at) * 0.4, end]
    });
    let rays = Outline::Lines(rays.collect());
    drawing.trace(rays, stroke(see_through(0xff_e6a0, 0.95), 0.6));
}

/// Three people at work along the front of the lot.
fn workers(seed: u32, at: Point, is_early: bool, clock: Clock) -> Vec<Shown> {
    const WALK_MS: f64 = 11_000.0;
    let ms = clock.ms + f64::from(seed % 9000);
    let pose = |pose_ms: f64| {
        if clock.is_still {
            0
        } else {
            (ms / pose_ms).floor() as usize
        }
    };
    let time = if clock.is_still { 0.2 } else { ms / WALK_MS };
    let there = time.fract() * 2.0;
    let (along, way) = if there < 1.0 {
        (there, 1.0)
    } else {
        (2.0 - there, -1.0)
    };
    let stands = |heading| angle(heading, 0, PEOPLE_ANGLES);
    let second = if is_early {
        Person::Drilling
    } else {
        Person::Hammering
    };
    let spot = random(seed, 3) * 0.5 - 0.2;
    let all = [
        (
            Person::Carrying,
            away(along * 0.8 - 0.4, 0.46),
            pose(85.0),
            stands((way, 0.0)),
        ),
        (
            second,
            away(0.46, spot),
            pose(if is_early { 60.0 } else { 75.0 }),
            stands((-1.0, 0.0)),
        ),
        (
            Person::Hammering,
            away(spot * 0.8 - 0.1, 0.44),
            pose(80.0) + 3,
            stands((0.0, -1.0)),
        ),
    ];
    let mut shown: Vec<_> = all
        .into_iter()
        .enumerate()
        .map(|(number, (person, from_middle, pose, angle))| {
            let dyes = of_worker(seed as usize % 4 + number);
            Shown {
                size: PERSON,
                ..Shown::new(person.picture(pose, angle), at + from_middle).dyed(dyes)
            }
        })
        .collect();
    shown.sort_by(|a, b| a.at.y.total_cmp(&b.at.y));
    shown
}

/// How much of a renovated building has its scaffold.
fn wrapped(progress: f64) -> f64 {
    share(progress, (0.0, 0.12)) - share(progress, (0.9, 1.0))
}

/// Work on a building that stays.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Renovation {
    pub start: f64,
    pub end: f64,
}

impl Renovation {
    pub fn draw(self, name: &str, shown: Shown, height: f64, clock: Clock) -> Scenery {
        let duration = f64::max(1.0, self.end - self.start);
        let progress = ((clock.ms / TICK_MS - self.start) / duration).clamp(0.0, 1.0);
        let seed = visual_hash(name);
        let mut scenery = Scenery {
            shown: vec![shown],
            ..Scenery::default()
        };
        let height = around(height) * wrapped(progress);
        scaffolding(seed, height, &mut scenery.front);
        if !clock.is_still {
            sparks(seed, clock.ms, height, &mut scenery.top);
        }
        scenery.people = workers(seed, shown.at, false, clock);
        scenery
    }
}

/// Something that happens to a building once, right after the city changed.
#[derive(Clone, Debug, PartialEq)]
pub enum Change {
    /// It is finished, or stands there for the first time.
    Finished,
    /// What stood there is torn down.
    TornDown { before: Shown, height: f64 },
    /// It takes the place of another one at once.
    Replaced { before: Shown, height: f64 },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Happening {
    /// Of the thing on the map.
    pub key: Rc<str>,
    pub at: Point,
    /// In the time of the page, as it goes on while the city is paused.
    pub since: f64,
    pub change: Change,
}

impl Happening {
    pub fn is_over(&self, now: f64) -> bool {
        let duration = match self.change {
            Change::Finished => BOUNCE_MS,
            Change::TornDown { .. } => SINK_MS,
            Change::Replaced { .. } => SWAP_MS,
        };
        now - self.since >= duration
    }

    /// `now_there` is what stands there now, if anything does.
    pub fn draw(&self, now: f64, now_there: Option<(Shown, f64)>) -> Scenery {
        let (seed, ms) = (visual_hash(&self.key), f64::max(0.0, now - self.since));
        let mut scenery = Scenery::default();
        match self.change {
            Change::Finished => {
                let swing = exp(-ms / 170.0) * cos(ms / 62.0);
                scenery.shown.extend(now_there.map(|(shown, _)| Shown {
                    stretch: 1.0 - 0.17 * swing,
                    ..shown
                }));
                ring(seed, ms / BOUNCE_MS, &mut scenery.top);
                let height = around(now_there.map_or(0.0, |(_, height)| height));
                stars(seed, ms / BOUNCE_MS, height, &mut scenery.top);
            }
            Change::TornDown { before, height } => {
                let time = ms / SINK_MS;
                scenery.shown.extend(now_there.map(|(shown, _)| shown));
                let sunk = (height + 2.0) * time * time;
                let shake = sin(ms / 16.0) * 0.9 * (1.0 - time);
                scenery.shown.push(Shown {
                    at: before.at + Point::new(shake, sunk),
                    ..before.cut(Cut::Above(sunk))
                });
                dust(
                    seed,
                    ms * 1.6 + 2000.0,
                    1.3 * (1.0 - time * 0.8),
                    &mut scenery.top,
                );
                ring(seed, time, &mut scenery.top);
            }
            Change::Replaced { before, height } => {
                let time = ms / SWAP_MS;
                let after = now_there.map_or(0.0, |(_, height)| height);
                let highest = f64::max(height, after) + 1.0;
                let line = highest * share(time, (0.2, 0.8));
                scenery.shown.push(before.cut(Cut::Above(line)));
                scenery
                    .shown
                    .extend(now_there.map(|(shown, _)| shown.cut(Cut::Below(line))));
                let up = share(time, (0.0, 0.2)) - share(time, (0.85, 1.0));
                scaffolding(seed, around(highest) * up, &mut scenery.front);
                dust(seed, ms, 0.8 * up, &mut scenery.top);
            }
        }
        scenery
    }
}

/// Dust that spreads all around.
fn ring(seed: u32, time: f64, drawing: &mut Drawing) {
    if time >= 1.0 {
        return;
    }
    let reach = 0.42 + 0.3 * (1.0 - (1.0 - time).powi(3));
    for puff in 0..14 {
        let turn = f64::from(puff) / 14.0 * TAU + random(seed, puff);
        let (sin, cos) = (sin(turn), cos(turn));
        let at = away(cos * reach, sin * reach) - Point::new(0.0, 1.0 + time * 4.0);
        let radius = 2.2 + 2.6 * random(seed, puff + 50) + time * 2.5;
        cloud(at, radius, (1.0 - time).powi(2) * 0.9, drawing);
    }
}

/// They shine for a moment around something new.
fn stars(seed: u32, time: f64, height: f64, drawing: &mut Drawing) {
    for star in 0..7 {
        let start = 0.05 + 0.4 * random(seed, star + 70);
        let age = (time - start) / 0.45;
        if !(0.0..1.0).contains(&age) {
            continue;
        }
        let x = (random(seed, star + 80) - 0.5) * 50.0;
        let y = -height * (0.3 + 0.9 * random(seed, star + 90)) - age * 5.0;
        let size = 3.4 * sin(age * TAU / 2.0);
        let at = |dx: f64, dy: f64| Point::new(x + dx * size, y + dy * size);
        let color = solid(if star % 2 == 0 { 0xff_f3b8 } else { 0xff_ffff });
        for [dx, dy] in [[0.16, 1.0], [1.0, 0.16]] {
            let corners = [at(-dx, 0.0), at(0.0, -dy), at(dx, 0.0), at(0.0, dy)];
            drawing.polygon(&corners, color);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::art::Sheet;
    use super::*;

    fn work() -> Work {
        let picture = |slot| Picture {
            sheet: Sheet::Sites,
            slot,
        };
        Work {
            stages: [0, 1, 2, 3].map(picture),
            finished: Picture {
                sheet: Sheet::Homes,
                slot: 0,
            },
            dyes: [1, 2, 3],
            start: 10.0,
            end: 110.0,
            has_crane: false,
            heights: [4.0, 8.0, 20.0, 24.0, 30.0],
        }
    }

    fn at(tick: f64, is_still: bool) -> Scenery {
        let clock = Clock {
            ms: tick * TICK_MS,
            is_still,
        };
        work().draw("lot", Point::default(), clock)
    }

    /// The building of a cut picture and how high it is cut.
    fn cuts(scenery: &Scenery) -> Vec<(Picture, Cut)> {
        scenery
            .shown
            .iter()
            .map(|it| (it.picture, it.cut))
            .collect()
    }

    #[test]
    fn a_site_grows_without_steps_until_the_building_is_there() {
        let work = work();
        assert_eq!(cuts(&at(0.0, false)), [(work.stages[0], Cut::Whole)]);
        assert_eq!(cuts(&at(40.0, false)), [(work.stages[1], Cut::Whole)]);
        let mut last = 0.0;
        for tick in [89.0, 93.0, 97.0, 101.0, 105.0] {
            let cuts = cuts(&at(tick, false));
            let [(old, Cut::Above(above)), (new, Cut::Below(below))] = cuts[..] else {
                panic!("{tick}: {cuts:?}");
            };
            assert_eq!((old, new), (work.stages[3], work.finished));
            assert_eq!(above, below);
            assert!(above > last && above < 31.1);
            last = above;
        }
        assert_eq!(cuts(&at(110.0, false)), [(work.finished, Cut::Whole)]);
        assert_eq!(at(110.0, false).shown[0].dyes, work.dyes);
        assert_eq!(at(110.0, false).front, Drawing::default());
    }

    #[test]
    fn the_ground_of_a_site_is_never_missing() {
        let work = work();
        for tick in 0..=120 {
            let ms = f64::from(tick) * TICK_MS;
            let grounds = (0..5).map(|it| work.laid(it, false, ms));
            assert!(grounds.fold(0.0, f64::max) > 0.999, "{tick}");
            let shadows: f64 = (0..5).map(|it| work.laid(it, true, ms)).sum();
            assert!((shadows - 1.0).abs() < 1e-9, "{tick}");
        }
    }

    #[test]
    fn nothing_moves_for_who_wants_that() {
        let still = at(60.0, true);
        assert_eq!(still.top, Drawing::default());
        assert_eq!(still.people, at(60.2, true).people);
        assert_ne!(at(60.0, false).people, at(63.0, false).people);
    }

    #[test]
    fn a_torn_down_building_sinks_into_the_ground() {
        let before = Shown::new(work().finished, Point::new(5.0, 7.0));
        let happening = Happening {
            key: "a".into(),
            at: before.at,
            since: 100.0,
            change: Change::TornDown {
                before,
                height: 30.0,
            },
        };
        let sunk = |now: f64| {
            let shown = happening.draw(now, None).shown[0];
            let Cut::Above(cut) = shown.cut else {
                panic!("{shown:?}");
            };
            // The cut stays at the ground.
            assert!((shown.at.y - 7.0 - cut).abs() < 1e-9);
            cut
        };
        assert_eq!(sunk(100.0), 0.0);
        assert!(sunk(800.0) < sunk(1500.0));
        assert!(!happening.is_over(1599.0));
        assert!(happening.is_over(1600.0));
    }
}
