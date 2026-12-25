//! How large texts and panels are, and how much they stand out.

/// How large texts and panels are. The map stays as it is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Size {
    #[default]
    Usual,
    Larger,
    Large,
    Largest,
}

impl Size {
    pub const ALL: [Self; 4] = [Self::Usual, Self::Larger, Self::Large, Self::Largest];

    pub fn id(self) -> &'static str {
        match self {
            Self::Usual => "100",
            Self::Larger => "115",
            Self::Large => "130",
            Self::Largest => "150",
        }
    }

    pub fn of_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|it| it.id() == id)
    }

    /// How many times as large as usual.
    pub fn factor(self) -> f64 {
        match self {
            Self::Usual => 1.0,
            Self::Larger => 1.15,
            Self::Large => 1.3,
            Self::Largest => 1.5,
        }
    }
}

/// The widths at which the page leaves something out or moves panels, in pixels.
const WIDTHS: [u32; 4] = [1500, 1280, 980, 800];
const HEIGHTS: [u32; 2] = [700, 600];

/// Which rules for small windows hold, as `data-room` for the styles. Larger panels leave
/// less room, so they count as a smaller window.
pub fn room(width: f64, height: f64, size: Size) -> String {
    let fit = |pixels: f64, most: u32| pixels <= f64::from(most) * size.factor();
    let widths = WIDTHS.into_iter().filter(|it| fit(width, *it));
    let heights = HEIGHTS.into_iter().filter(|it| fit(height, *it));
    let names = widths.map(|it| format!("width-{it}"));
    let names = names.chain(heights.map(|it| format!("height-{it}")));
    names.collect::<Vec<_>>().join(" ")
}

/// How much texts and panels stand out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Contrast {
    #[default]
    Usual,
    Strong,
}

impl Contrast {
    const ALL: [Self; 2] = [Self::Usual, Self::Strong];

    pub fn id(self) -> &'static str {
        match self {
            Self::Usual => "standard",
            Self::Strong => "strong",
        }
    }

    /// What players chose here, or else what they chose for their whole system.
    pub fn chosen(id: Option<&str>, wants_more: bool) -> Self {
        let chosen = id.and_then(|id| Self::ALL.into_iter().find(|it| it.id() == id));
        chosen.unwrap_or(if wants_more {
            Self::Strong
        } else {
            Self::Usual
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_only_grow_and_keep_their_names() {
        let factors = Size::ALL.map(Size::factor);
        assert!(factors.is_sorted_by(|a, b| a < b));
        assert_eq!(factors[0], 1.0);
        for size in Size::ALL {
            assert_eq!(Size::of_id(size.id()), Some(size));
            let percent = (size.factor() * 100.0).round();
            assert_eq!(size.id(), percent.to_string());
        }
        assert_eq!(Size::of_id("7000"), None);
    }

    #[test]
    fn large_panels_make_a_window_small() {
        assert_eq!(room(1680.0, 1050.0, Size::Usual), "");
        assert_eq!(room(1500.0, 701.0, Size::Usual), "width-1500");
        assert_eq!(room(1501.0, 700.0, Size::Usual), "height-700");
        let smallest = room(1100.0, 700.0, Size::Usual);
        assert_eq!(smallest, "width-1500 width-1280 height-700");
        let same = room(1100.0 * 1.3, 700.0 * 1.3, Size::Large);
        assert_eq!(same, smallest);
        assert_eq!(
            room(1100.0, 700.0, Size::Largest),
            "width-1500 width-1280 width-980 width-800 height-700 height-600"
        );
    }

    #[test]
    fn the_system_decides_about_contrast_until_the_player_does() {
        assert_eq!(Contrast::chosen(None, false), Contrast::Usual);
        assert_eq!(Contrast::chosen(None, true), Contrast::Strong);
        assert_eq!(Contrast::chosen(Some("standard"), true), Contrast::Usual);
        assert_eq!(Contrast::chosen(Some("strong"), false), Contrast::Strong);
        assert_eq!(Contrast::chosen(Some("odd"), true), Contrast::Strong);
    }
}
