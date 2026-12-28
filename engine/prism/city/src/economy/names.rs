//! Numbers and places in names. The game goes through things in the order of their
//! names as texts.

use std::cmp::Ordering;

use prism_domain::js_math::MAX_SAFE_INTEGER;
use prism_world::drainage::Grid;

use crate::records::given_number;

/// The number in a name like `firm:12`. As texts, 12 comes before 2.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Deserialize, serde::Serialize)]
pub struct Number(pub u64);

impl Number {
    /// Reads a name that the game gave.
    pub fn read(prefix: &str, name: &str) -> Option<Self> {
        given_number(prefix, name)
            .filter(|&number| number <= MAX_SAFE_INTEGER)
            .map(|number| Self(number as u64))
    }
}

impl Ord for Number {
    fn cmp(&self, other: &Self) -> Ordering {
        let powers = [self, other].map(|number| number.0.checked_ilog10().unwrap_or(0));
        if powers[0] == powers[1] {
            return self.0.cmp(&other.0);
        }
        let most = powers[0].max(powers[1]);
        let by_digits = if most < u64::MAX.ilog10() {
            let padded = |at: usize, number: &Self| number.0 * 10_u64.pow(most - powers[at]);
            padded(0, self).cmp(&padded(1, other))
        } else {
            let padded =
                |at: usize, number: &Self| u128::from(number.0) * 10_u128.pow(most - powers[at]);
            padded(0, self).cmp(&padded(1, other))
        };
        by_digits.then(powers[0].cmp(&powers[1]))
    }
}

impl PartialOrd for Number {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// A cell in the order of names that hold it as `x,y` or `x:y`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Place {
    x: Number,
    y: Number,
}

impl Place {
    pub fn of(cell: usize, width: usize) -> Self {
        Self {
            x: Number((cell % width) as u64),
            y: Number((cell / width) as u64),
        }
    }

    pub fn cell(self, width: usize) -> usize {
        self.x.0 as usize + self.y.0 as usize * width
    }

    pub fn is_on_border(self, grid: &Grid) -> bool {
        let (x, y) = (self.x.0 as usize, self.y.0 as usize);
        x == 0 || y == 0 || x + 1 == grid.width || y + 1 == grid.height
    }

    /// Reads the name of a gateway on the border of the map.
    pub fn read_gateway(name: &str, grid: &Grid) -> Option<Self> {
        let (x, y) = name.strip_prefix("gateway:")?.split_once(':')?;
        let cell = grid.cell_at(x.parse().ok()?, y.parse().ok()?)?;
        let place = Self::of(cell, grid.width);
        (place.is_on_border(grid) && place.gateway_id() == name).then_some(place)
    }

    pub fn gateway_id(self) -> String {
        format!("gateway:{}:{}", self.x.0, self.y.0)
    }
}

/// Who sends or gets goods.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Partner {
    Firm(Number),
    Gateway(Place),
}

impl Partner {
    pub fn firm(self) -> Option<Number> {
        match self {
            Self::Firm(number) => Some(number),
            Self::Gateway(_) => None,
        }
    }

    pub fn gateway(self) -> Option<Place> {
        match self {
            Self::Firm(_) => None,
            Self::Gateway(place) => Some(place),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_in_the_order_of_their_texts() {
        let mut numbers: Vec<_> = (0..1200).map(Number).collect();
        let mut texts: Vec<_> = numbers.iter().map(|number| number.0.to_string()).collect();
        numbers.sort();
        texts.sort();
        let sorted: Vec<_> = numbers.iter().map(|number| number.0.to_string()).collect();
        assert_eq!(sorted, texts);
        assert!(Number(u64::MAX) > Number(10));
        // All lengths, around where a number gets another digit.
        let long = (0..20).flat_map(|digits| {
            let power = 10_u64.pow(digits);
            [power - 1, power, power + 1, 9 * (power / 10)].map(Number)
        });
        let long: Vec<_> = long.collect();
        for a in &long {
            for b in &long {
                let expected = a.0.to_string().cmp(&b.0.to_string());
                assert_eq!(a.cmp(b), expected, "{} and {}", a.0, b.0);
            }
        }
    }

    #[test]
    fn only_given_names_are_read() {
        assert_eq!(Number::read("firm:", "firm:12"), Some(Number(12)));
        for name in [
            "firm:012",
            "firm:0",
            "shop:1",
            "firm:9007199254740993",
            "firm:-1",
        ] {
            assert_eq!(Number::read("firm:", name), None, "{name}");
        }
        let grid = Grid {
            width: 4,
            height: 3,
        };
        let gate = Place::read_gateway("gateway:3:1", &grid).unwrap();
        assert_eq!(gate.cell(4), 7);
        for name in ["gateway:1:1", "gateway:4:0", "gateway:03:1", "gateway:3"] {
            assert_eq!(Place::read_gateway(name, &grid), None, "{name}");
        }
    }
}
