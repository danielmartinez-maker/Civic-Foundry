//! Makes the sounds of the city out of noise and tones, without recordings. Each goes round
//! without a gap.

use std::f64::consts::TAU;

use prism_domain::math::{exp, sin};
use prism_world::random::SeededRandom;

use super::Layer;

/// Samples in each second.
pub const RATE: u32 = 22_050;
const SECONDS: usize = 6;
/// How many samples a sound has before it starts over.
pub const LENGTH: usize = RATE as usize * SECONDS;

/// How loud each sound is on average, and at most.
const POWER: f64 = 0.1;
const PEAK: f64 = 0.9;

/// One round of a sound, from -1 to 1.
pub fn round_of(layer: Layer) -> Vec<f32> {
    let sound = match layer {
        Layer::Traffic => traffic(),
        Layer::Trams => trams(),
        Layer::Works => works(),
        Layer::People => people(),
        Layer::Rain => rain(),
        Layer::Wind => wind(),
        Layer::Sirens => sirens(),
    };
    leveled(&sound)
}

fn leveled(sound: &[f64]) -> Vec<f32> {
    let count = sound.len() as f64;
    let middle = sound.iter().sum::<f64>() / count;
    let power = sound.iter().map(|it| (it - middle) * (it - middle));
    let power = (power.sum::<f64>() / count).sqrt();
    let scale = POWER / power;
    let level = |it: &f64| ((it - middle) * scale).clamp(-PEAK, PEAK) as f32;
    sound.iter().map(level).collect()
}

/// The time of a sample, in seconds.
fn seconds(at: usize) -> f64 {
    at as f64 / f64::from(RATE)
}

/// Goes up and down between 0 and 1, a whole number of times in each round.
fn swell(at: usize, times: f64, shift: f64) -> f64 {
    0.5 + 0.5 * sin(TAU * (times * at as f64 / LENGTH as f64 + shift))
}

/// A tone that fits into the round.
fn tone(at: usize, hertz: f64) -> f64 {
    let times = (hertz * SECONDS as f64).round();
    sin(TAU * (times * at as f64 / LENGTH as f64))
}

fn noise(seed: u32) -> Vec<f64> {
    let mut random = SeededRandom::new(seed);
    (0..LENGTH).map(|_| random.next_f64() * 2.0 - 1.0).collect()
}

/// What a filter lets through.
#[derive(Clone, Copy)]
enum Pass {
    Low,
    Band,
    High,
}

/// Filters a sound around a pitch, which may change. A narrow filter rings at that pitch.
/// It first goes round once without being heard, so that the end leads into the start.
fn filtered(sound: &[f64], pass: Pass, width: f64, pitch: impl Fn(usize) -> f64) -> Vec<f64> {
    let (mut low, mut band) = (0.0, 0.0);
    let mut out = vec![0.0; sound.len()];
    for _ in 0..2 {
        for (at, (it, out)) in sound.iter().zip(&mut out).enumerate() {
            let step = 2.0 * sin(TAU / 2.0 * pitch(at) / f64::from(RATE));
            low += step * band;
            let high = it - low - width * band;
            band += step * high;
            *out = match pass {
                Pass::Low => low,
                Pass::Band => band,
                Pass::High => high,
            };
        }
    }
    out
}

/// Adds something that starts at a time and may go on into the next round.
fn add(sound: &mut [f64], start: f64, length: f64, value: impl Fn(f64) -> f64) {
    let first = (start * f64::from(RATE)) as usize;
    for at in 0..(length * f64::from(RATE)) as usize {
        sound[(first + at) % LENGTH] += value(seconds(at));
    }
}

/// The hum of a street, with some cars that pass close by.
fn traffic() -> Vec<f64> {
    let street = filtered(&noise(1), Pass::Low, 1.2, |_| 260.0);
    let tires = filtered(&noise(2), Pass::Band, 1.4, |_| 750.0);
    let sound = street.iter().zip(&tires).enumerate();
    sound
        .map(|(at, (street, tires))| {
            let passing = [(1.0, 0.1), (1.0, 0.55), (2.0, 0.3)];
            let passing = passing.map(|(times, shift)| {
                let near = swell(at, times, shift);
                near * near * near * near
            });
            let engines = 0.03 * tone(at, 62.0) + 0.02 * tone(at, 93.0);
            let hum = 0.7 + 0.3 * swell(at, 3.0, 0.2);
            street * hum + engines + tires * 0.35 * passing.iter().sum::<f64>()
        })
        .collect()
}

/// Wheels that roll and cross the joints of the rails, and a motor.
fn trams() -> Vec<f64> {
    let mut sound = filtered(&noise(3), Pass::Low, 1.0, |_| 170.0);
    for (at, it) in sound.iter_mut().enumerate() {
        let motor = tone(at, 118.0) + 0.5 * tone(at, 236.0) + 0.2 * tone(at, 354.0);
        *it += 0.025 * motor * (0.6 + 0.4 * swell(at, 2.0, 0.0));
    }
    let clack = filtered(&noise(4), Pass::Band, 0.5, |_| 520.0);
    for joint in 0..6 {
        for wheel in [0.0, 0.13] {
            let start = 0.1 + f64::from(joint) + wheel;
            add(&mut sound, start, 0.2, |time| {
                let at = (time * f64::from(RATE)) as usize;
                0.9 * exp(-time * 38.0) * clack[at]
            });
        }
    }
    sound
}

/// Hammers, a saw and an engine.
fn works() -> Vec<f64> {
    let engine = filtered(&noise(5), Pass::Low, 1.0, |_| 190.0);
    let engine = engine.iter().enumerate();
    let mut sound: Vec<f64> = engine
        .map(|(at, it)| it * (0.35 + 0.65 * swell(at, 17.0 * SECONDS as f64, 0.0)))
        .collect();
    let knock = noise(6);
    let hits = [0.15, 0.6, 1.05, 1.5, 3.55, 3.9, 4.25, 5.3, 5.75];
    for (number, &start) in hits.iter().enumerate() {
        let is_near = number < 4;
        let (loud, pitch) = if is_near { (0.5, 1.0) } else { (0.3, 1.32) };
        add(&mut sound, start, 0.4, |time| {
            let ring = |hertz: f64, fade: f64| exp(-time * fade) * sin(TAU * hertz * pitch * time);
            let at = (time * f64::from(RATE)) as usize;
            let ring = ring(410.0, 30.0) + 0.5 * ring(1_130.0, 24.0) + 0.25 * ring(1_870.0, 32.0);
            loud * (ring + 0.7 * exp(-time * 150.0) * knock[at])
        });
    }
    let teeth = filtered(&noise(7), Pass::Band, 0.4, |_| 1_500.0);
    add(&mut sound, 2.15, 1.0, |time| {
        let at = (time * f64::from(RATE)) as usize;
        let push = sin(TAU / 2.0 * time);
        0.16 * push * teeth[at] * (0.6 + 0.4 * sin(TAU * 90.0 * time))
    });
    sound
}

/// Many who talk at once, too far away to understand.
fn people() -> Vec<f64> {
    let mut sound = vec![0.0; LENGTH];
    let breath = noise(8);
    let voices = [104.0, 118.0, 131.0, 178.0, 196.0, 215.0, 232.0];
    for (number, hertz) in voices.into_iter().enumerate() {
        let mut random = SeededRandom::new(100 + number as u32);
        let mut throat = vec![0.0; LENGTH];
        let mut vowels = vec![500.0; LENGTH];
        let mut time = random.next_f64() * 0.4;
        while time < SECONDS as f64 {
            let length = 0.11 + 0.12 * random.next_f64();
            let loud = 0.4 + 0.6 * random.next_f64();
            let pitch = hertz * (0.92 + 0.16 * random.next_f64());
            let vowel = 380.0 + 420.0 * random.next_f64();
            add(&mut throat, time, length, |it| {
                let turn = (pitch * it).fract();
                let open = sin(TAU / 2.0 * it / length);
                loud * open * open * (1.0 - 2.0 * turn)
            });
            let from = (time * f64::from(RATE)) as usize;
            let to = ((time + length) * f64::from(RATE)) as usize;
            for at in from..to {
                vowels[at % LENGTH] = vowel;
            }
            let has_paused = random.next_f64() < 0.18;
            time += length * 1.05 + if has_paused { 0.5 } else { 0.02 };
        }
        for (it, breath) in throat.iter_mut().zip(&breath) {
            *it += it.abs() * 0.3 * breath;
        }
        let first = filtered(&throat, Pass::Band, 0.35, |at| vowels[at]);
        let second = filtered(&throat, Pass::Band, 0.25, |at| 900.0 + vowels[at]);
        for (it, (first, second)) in sound.iter_mut().zip(first.iter().zip(&second)) {
            *it += first + 0.4 * second;
        }
    }
    let room = filtered(&noise(9), Pass::Band, 1.2, |_| 420.0);
    for (it, room) in sound.iter_mut().zip(&room) {
        *it += 0.12 * room;
    }
    sound
}

/// A hiss, and single drops.
fn rain() -> Vec<f64> {
    let mut sound = filtered(&noise(10), Pass::High, 1.2, |_| 1_400.0);
    for it in &mut sound {
        *it *= 0.3;
    }
    let mut random = SeededRandom::new(11);
    for _ in 0..900 {
        let start = random.next_f64() * SECONDS as f64;
        let hertz = 1_200.0 + 3_200.0 * random.next_f64();
        let loud = random.next_f64();
        let loud = 0.9 * loud * loud * loud;
        add(&mut sound, start, 0.03, |time| {
            loud * exp(-time * 260.0) * sin(TAU * hertz * time)
        });
    }
    sound
}

/// Gusts that howl.
fn wind() -> Vec<f64> {
    let gust = |at: usize| {
        0.5 * swell(at, 1.0, 0.1) + 0.3 * swell(at, 2.0, 0.6) + 0.2 * swell(at, 5.0, 0.0)
    };
    let howl = filtered(&noise(12), Pass::Band, 0.25, |at| 240.0 + 380.0 * gust(at));
    let rush = filtered(&noise(13), Pass::Low, 1.2, |_| 330.0);
    let sound = howl.iter().zip(&rush).enumerate();
    sound
        .map(|(at, (howl, rush))| (0.3 + 0.7 * gust(at)) * (0.5 * howl + rush))
        .collect()
}

/// Two tones in turn, as they come over the roofs. One is a little softer, and far walls
/// throw both back.
fn sirens() -> Vec<f64> {
    const TURNS: f64 = 5.0;
    let high = |at: usize| swell(at, TURNS, 0.0) > 0.5;
    let horn = |at: usize| {
        let hertz = if high(at) { 585.0 } else { 440.0 };
        let loud = if high(at) { 1.0 } else { 0.85 };
        // Each tone begins and ends softly.
        let edge = (2.0 * swell(at, TURNS, 0.0) - 1.0).abs();
        let soft = f64::min(1.0, edge * 6.0);
        let sound = tone(at, hertz) + 0.35 * tone(at, 2.0 * hertz) + 0.15 * tone(at, 3.0 * hertz);
        loud * soft * sound
    };
    let echo = (0.21 * f64::from(RATE)) as usize;
    (0..LENGTH)
        .map(|at| horn(at) + 0.3 * horn((at + LENGTH - echo) % LENGTH))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sound::LAYERS;

    fn mean(values: impl Iterator<Item = f64>) -> f64 {
        values.sum::<f64>() / LENGTH as f64
    }

    /// How many times a sound goes through 0, which is more for higher ones.
    fn crossings(sound: &[f32]) -> usize {
        let pairs = sound.windows(2);
        pairs.filter(|it| (it[0] < 0.0) != (it[1] < 0.0)).count()
    }

    #[test]
    fn sounds_are_even_and_never_clip() {
        for layer in LAYERS {
            let sound = round_of(layer);
            assert_eq!(sound.len(), LENGTH);
            assert!(sound.iter().all(|it| it.abs() <= 0.95), "{layer:?}");
            let power = mean(sound.iter().map(|&it| f64::from(it * it))).sqrt();
            assert!((0.04..0.2).contains(&power), "{layer:?}: {power}");
            let middle = mean(sound.iter().map(|&it| f64::from(it)));
            assert!(middle.abs() < 0.005, "{layer:?}: {middle}");
        }
    }

    /// Otherwise it clicks each time.
    #[test]
    fn sounds_go_round_without_a_gap() {
        for layer in LAYERS {
            let sound = round_of(layer);
            let steps = sound.windows(2).map(|it| (it[1] - it[0]).abs());
            let largest = steps.fold(0.0, f32::max);
            let gap = (sound[0] - sound[LENGTH - 1]).abs();
            assert!(largest > 0.0 && gap <= largest, "{layer:?}: {gap}");
            // Nor does it start or end with silence.
            let power = |part: &[f32]| part.iter().map(|it| it * it).sum::<f32>();
            let part = LENGTH / 6;
            assert!(power(&sound[..part]) > 0.0 && power(&sound[LENGTH - part..]) > 0.0);
        }
    }

    #[test]
    fn sounds_differ_and_stay_the_same() {
        let pitch = |layer| crossings(&round_of(layer));
        assert!(pitch(Layer::Rain) > 2 * pitch(Layer::Traffic));
        assert!(pitch(Layer::Rain) > 2 * pitch(Layer::Wind));
        assert!(pitch(Layer::People) > pitch(Layer::Trams));
        assert!(pitch(Layer::Sirens) > pitch(Layer::Trams));
        assert_eq!(round_of(Layer::Works), round_of(Layer::Works));
    }
}
