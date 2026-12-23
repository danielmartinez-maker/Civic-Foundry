//! Colors and what they are painted on.

use serde::Serialize;

/// Red, green and blue, 8 bits each.
pub type Rgb = u32;

fn channels(color: Rgb) -> [f64; 3] {
    let [_, red, green, blue] = color.to_be_bytes();
    [red, green, blue].map(|it| f64::from(it) / 255.0)
}

fn whole(channels: [f64; 3]) -> Rgb {
    let [red, green, blue] = channels.map(|it| (it.clamp(0.0, 1.0) * 255.0).round() as u8);
    u32::from_be_bytes([0, red, green, blue])
}

pub fn mixed(from: Rgb, to: Rgb, share: f64) -> Rgb {
    let (from, to) = (channels(from), channels(to));
    whole([0, 1, 2].map(|at| from[at] * (1.0 - share) + to[at] * share))
}

/// Darker below 1 and lighter above.
pub fn shade(color: Rgb, factor: f64) -> Rgb {
    if factor > 1.0 {
        mixed(color, 0xff_ffff, factor - 1.0)
    } else {
        mixed(0, color, factor)
    }
}

/// How much light a color returns.
pub fn linear(color: Rgb) -> [f64; 3] {
    channels(color).map(|it| {
        if it <= 0.04045 {
            it / 12.92
        } else {
            ((it + 0.055) / 1.055).powf(2.4)
        }
    })
}

/// Street furniture and playgrounds have the colors of an older and grayer map.
pub fn vivid(color: Rgb) -> Rgb {
    let rgb = channels(color);
    let high = rgb.into_iter().fold(0.0, f64::max);
    let low = rgb.into_iter().fold(1.0, f64::min);
    let (middle, spread) = ((high + low) / 2.0, high - low);
    if spread == 0.0 {
        return whole([(middle * 1.12).min(0.93); 3]);
    }
    let saturation = spread / (1.0 - (2.0 * middle - 1.0).abs());
    let light = (middle * 1.12).min(0.93);
    let wanted = (saturation * 1.6).min(1.0) * (1.0 - (2.0 * light - 1.0).abs());
    whole(rgb.map(|it| light + (it - middle) / spread * wanted))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Finish {
    Matte,
    Satin,
    Metal,
    Glass,
    Water,
    Siding,
    Brick,
    Glow,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Paint {
    pub color: Rgb,
    pub finish: Finish,
}

impl From<Rgb> for Paint {
    fn from(color: Rgb) -> Self {
        Finish::Matte.on(color)
    }
}

impl Finish {
    pub const fn on(self, color: Rgb) -> Paint {
        Paint {
            color,
            finish: self,
        }
    }
}
