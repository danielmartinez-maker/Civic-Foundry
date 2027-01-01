//! Says in words what can be heard, for those who cannot hear it or play without sound.

use super::{LAYERS, Layer, Mix, Voice};

/// What is quieter than this is not worth a word.
const AUDIBLE: f64 = 0.08;
/// What is louder than this is loud.
const LOUD: f64 = 0.6;
/// What is farther to a side than this comes from there.
const ASIDE: f64 = 0.3;

fn name(layer: Layer) -> &'static str {
    match layer {
        Layer::Traffic => "Traffic",
        Layer::Trams => "Trams",
        Layer::Works => "Building sites",
        Layer::People => "People",
        Layer::Rain => "Rain",
        Layer::Wind => "Wind",
        Layer::Sirens => "Sirens",
    }
}

fn caption(layer: Layer, voice: &Voice) -> String {
    let loud = (voice.volume > LOUD).then_some("loud");
    let side = if voice.side < -ASIDE {
        Some("on the left")
    } else if voice.side > ASIDE {
        Some("on the right")
    } else {
        None
    };
    let how: Vec<_> = loud.into_iter().chain(side).collect();
    if how.is_empty() {
        name(layer).to_owned()
    } else {
        format!("{} ({})", name(layer), how.join(", "))
    }
}

/// All that can be heard, the loudest first.
pub fn captions(mix: &Mix) -> String {
    let mut heard: Vec<_> = LAYERS
        .into_iter()
        .zip(mix)
        .filter(|(_, voice)| voice.volume > AUDIBLE)
        .collect();
    // What is equally loud stays in the order of the layers.
    heard.sort_by(|a, b| b.1.volume.total_cmp(&a.1.volume));
    if heard.is_empty() {
        return "Quiet".to_owned();
    }
    let all: Vec<_> = heard
        .iter()
        .map(|(it, voice)| caption(*it, voice))
        .collect();
    all.join(" · ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mix(all: &[(Layer, f64, f64)]) -> Mix {
        let mut mix = Mix::default();
        for &(layer, volume, side) in all {
            mix[layer as usize] = Voice { volume, side };
        }
        mix
    }

    #[test]
    fn captions_name_what_is_heard_with_the_loudest_first() {
        assert_eq!(captions(&Mix::default()), "Quiet");
        let all = mix(&[
            (Layer::Traffic, 0.3, -0.5),
            (Layer::People, 0.05, 0.0),
            (Layer::Trams, 0.4, 0.1),
            (Layer::Wind, 0.9, 0.0),
            (Layer::Works, 0.7, 0.7),
        ]);
        assert_eq!(
            captions(&all),
            "Wind (loud) · Building sites (loud, on the right) · Trams · Traffic (on the left)"
        );
    }

    #[test]
    fn every_sound_has_a_caption() {
        let mut names: Vec<_> = LAYERS
            .into_iter()
            .map(|it| captions(&mix(&[(it, 0.5, 0.0)])))
            .collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), LAYERS.len());
    }
}
