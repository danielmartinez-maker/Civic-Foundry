//! Colors of map layers, also some that people with color blindness can tell apart.

use prism_world::js_math::clamp01;

use super::drawing::{Paint, Stroke, rgb, see_through, stroke};
use crate::overlays::{EconomyView, HousingView, TrafficView, TransitView, View};

/// Which colors the layers on the map have.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Colors {
    /// Many go from red to green.
    #[default]
    Usual,
    /// From orange to blue, with stripes where it is worst.
    Clear,
}

/// The share from which on something bad gets stripes.
const WORST: f64 = 2.0 / 3.0;

/// Red, green and blue from the worst to the best.
const STEPS: [[f64; 3]; 5] = [
    [222.0, 74.0, 0.0],
    [255.0, 170.0, 64.0],
    [255.0, 244.0, 196.0],
    [104.0, 190.0, 255.0],
    [26.0, 104.0, 246.0],
];
/// How much clear colors cover of a cell.
pub const COVER: f64 = 0.78;
const STRIPE: Paint = see_through(0x10_1c2c, 0.85);

/// The stripes of a cell, from and to, with its middle at 0 and as long as 1.
pub const STRIPES: [[(f64, f64); 2]; 3] = [
    [(-0.42, -0.25), (0.42, -0.25)],
    [(-0.42, 0.0), (0.42, 0.0)],
    [(-0.42, 0.25), (0.42, 0.25)],
];

/// Around a cell, inside of its edge.
pub const FRAME: [(f64, f64); 5] = [
    (-0.44, -0.44),
    (0.44, -0.44),
    (0.44, 0.44),
    (-0.44, 0.44),
    (-0.44, -0.44),
];

pub fn stripe(width: f64) -> Stroke {
    stroke(STRIPE, width)
}

impl Colors {
    /// The color of something between the worst, 0, and the best, 1.
    pub fn pick(self, good: f64, usual: u32) -> u32 {
        if self == Self::Usual {
            return usual;
        }
        let along = clamp01(good) * (STEPS.len() - 1) as f64;
        let step = f64::min(along.floor(), (STEPS.len() - 2) as f64);
        let (from, to) = (STEPS[step as usize], STEPS[step as usize + 1]);
        let share = along - step;
        let [red, green, blue] = [0, 1, 2].map(|it| from[it] + (to[it] - from[it]) * share);
        rgb(red, green, blue)
    }

    /// Whether something that bad, up to 1, gets stripes.
    pub fn is_striped(self, bad: f64) -> bool {
        self == Self::Clear && bad >= WORST
    }

    /// What the legend says with these colors.
    pub fn legend(self, view: View, legend: String) -> String {
        if self == Self::Usual {
            return legend;
        }
        let mut legend = legend;
        for (usual, clear) in WORDS {
            legend = legend.replace(usual, clear);
        }
        let note = match view {
            View::Service(_)
            | View::Traffic(TrafficView::Congestion | TrafficView::Speed)
            | View::Transit(TransitView::Crowding | TransitView::Reliability)
            | View::Economy(
                EconomyView::Health
                | EconomyView::Jobs
                | EconomyView::Production
                | EconomyView::Shortages
                | EconomyView::Clusters
                | EconomyView::PeopleNearby
                | EconomyView::LogisticsDelay,
            )
            | View::Housing(
                HousingView::Affordability
                | HousingView::Approval
                | HousingView::Names
                | HousingView::JobsNearby
                | HousingView::Relocation
                | HousingView::Redevelopment
                | HousingView::Poverty
                | HousingView::Stress,
            ) => "Orange with stripes is worst, blue is best.",
            View::Traffic(TrafficView::Volume)
            | View::Housing(HousingView::Occupancy | HousingView::Tenure) => {
                "Orange is most, blue is least."
            }
            View::Traffic(TrafficView::Bottlenecks) => "They are orange with stripes.",
            View::Transit(TransitView::Routes) => {
                "Buses have lines without gaps, trams short dashes, BRT longer ones and metro the longest."
            }
            _ => return legend,
        };
        let end = if legend.ends_with('.') { "" } else { "." };
        format!("{legend}{end} {note}")
    }
}

/// What legends say about the usual colors, and what about the clear ones.
const WORDS: [(&str, &str); 6] = [
    ("empty (green)", "empty"),
    ("full (red)", "full"),
    ("delay (red)", "delay"),
    ("time (green)", "time"),
    (
        "larger, redder markers mean",
        "larger markers, from blue to orange, mean",
    ),
    (
        "Amber = one link; teal = multiple; crossed red = none.",
        "Pale = one link; blue = multiple; crossed orange = none.",
    ),
];

#[cfg(test)]
mod tests {
    use prism_city::city::City;

    use super::super::drawing::hue;
    use super::*;
    use crate::overlays::{Overlay, ServiceView};

    type Matrix = [[f64; 3]; 3];
    /// No red, no green and no blue cones, after Machado and others (2009).
    const BLINDNESS: [Matrix; 3] = [
        [
            [0.152_286, 1.052_583, -0.204_868],
            [0.114_503, 0.786_281, 0.099_216],
            [-0.003_882, -0.048_116, 1.051_998],
        ],
        [
            [0.367_322, 0.860_646, -0.227_968],
            [0.280_085, 0.672_501, 0.047_413],
            [-0.011_820, 0.042_940, 0.968_881],
        ],
        [
            [1.255_528, -0.076_749, -0.178_779],
            [-0.078_411, 0.930_809, 0.147_602],
            [0.004_733, 0.691_367, 0.303_900],
        ],
    ];
    const ALL_CONES: Matrix = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    const TO_XYZ: Matrix = [
        [0.4124, 0.3576, 0.1805],
        [0.2126, 0.7152, 0.0722],
        [0.0193, 0.1192, 0.9505],
    ];

    fn times(matrix: &Matrix, it: [f64; 3]) -> [f64; 3] {
        matrix.map(|row| row[0] * it[0] + row[1] * it[1] + row[2] * it[2])
    }

    /// Lightness and the two other axes of CIELAB, as somebody sees it.
    fn seen(color: u32, eyes: &Matrix) -> [f64; 3] {
        let [_, red, green, blue] = color.to_be_bytes();
        let linear = [red, green, blue].map(|it| {
            let it = f64::from(it) / 255.0;
            if it <= 0.040_45 {
                it / 12.92
            } else {
                ((it + 0.055) / 1.055).powf(2.4)
            }
        });
        let [x, y, z] = times(&TO_XYZ, times(eyes, linear).map(|it| it.clamp(0.0, 1.0)));
        let bend = |it: f64| {
            if it > 0.008_856 {
                it.cbrt()
            } else {
                7.787 * it + 16.0 / 116.0
            }
        };
        let (x, y, z) = (bend(x / 0.9505), bend(y), bend(z / 1.089));
        [116.0 * y - 16.0, 500.0 * (x - y), 200.0 * (y - z)]
    }

    /// The least difference between two of five steps from the worst to the best. From about
    /// 2 on, people can see one.
    fn least(colors: Colors, eyes: &Matrix) -> f64 {
        let steps = [0.0, 0.25, 0.5, 0.75, 1.0];
        let steps = steps.map(|it| seen(colors.pick(it, hue(120.0 * it, 82.0, 52.0)), eyes));
        let mut least = f64::INFINITY;
        for (at, a) in steps.iter().enumerate() {
            for b in &steps[..at] {
                let away = a.iter().zip(b).map(|(a, b)| (a - b).powi(2));
                least = least.min(away.sum::<f64>().sqrt());
            }
        }
        least
    }

    #[test]
    fn everyone_can_tell_clear_colors_apart() {
        for eyes in BLINDNESS.iter().chain([&ALL_CONES]) {
            let clear = least(Colors::Clear, eyes);
            assert!(clear > 15.0, "{clear} for {eyes:?}");
        }
        // This is why there are others than the usual ones.
        let usual = least(Colors::Usual, &BLINDNESS[1]);
        assert!(usual < 10.0, "{usual}");
    }

    #[test]
    fn only_clear_colors_come_with_stripes() {
        assert!(Colors::Clear.is_striped(1.0));
        assert!(Colors::Clear.is_striped(WORST));
        assert!(!Colors::Clear.is_striped(0.6));
        assert!(!Colors::Clear.is_striped(f64::NAN));
        assert!(!Colors::Usual.is_striped(1.0));
    }

    #[test]
    fn legends_tell_about_the_colors_on_the_map() {
        let city = City::starter().ok().unwrap();
        for view in (0..).map_while(View::from_code) {
            let usual = Overlay::of(&city, view).legend;
            assert_eq!(Colors::Usual.legend(view, usual.clone()), usual);
            let clear = Colors::Clear.legend(view, usual);
            if view == View::Transit(TransitView::Routes) {
                assert!(clear.contains("dashes"), "{clear}");
                continue;
            }
            // Trees and grass stay green.
            let clear = clear.replace("green nearby", "");
            for gone in ["red", "green", "teal", "Amber"] {
                let words = clear.split(|it: char| !it.is_alphabetic());
                let mut words = words.filter(|it| it.starts_with(gone));
                assert_eq!(words.next(), None, "{view:?}: {clear}");
            }
        }
        let fire = View::Service(ServiceView::Fire);
        let told = Colors::Clear.legend(fire, "Fire.".to_owned());
        assert_eq!(told, "Fire. Orange with stripes is worst, blue is best.");
    }
}
