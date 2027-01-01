//! Number rules that differ between JavaScript and Rust.

/// The largest integer that JavaScript holds exactly along with its neighbors.
pub const MAX_SAFE_INTEGER: f64 = 9_007_199_254_740_991.0;

/// The same as a whole number.
pub(crate) const JS_MAX_SAFE_INTEGER_U64: u64 = 9_007_199_254_740_991;

/// The sum of the values in order. Without any it is 0, while `Iterator::sum` gives -0.
#[must_use]
pub fn total(values: impl IntoIterator<Item = f64>) -> f64 {
    values.into_iter().fold(0.0, |sum, value| sum + value)
}

/// `Math.round`: halves go up, and what rounds to zero keeps its sign.
#[must_use]
pub fn round(value: f64) -> f64 {
    let floor = value.floor();
    let rounded = if value - floor >= 0.5 {
        floor + 1.0
    } else {
        floor
    };
    if rounded == 0.0 {
        0.0_f64.copysign(value)
    } else {
        rounded
    }
}

/// `Number.isSafeInteger`.
#[must_use]
pub fn is_safe_integer(value: f64) -> bool {
    value.fract() == 0.0 && value.abs() <= MAX_SAFE_INTEGER
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_adds_up_to_zero_without_a_sign() {
        assert!(total([]).is_sign_positive());
        assert_eq!(total([1.5, 2.0]), 3.5);
    }

    #[test]
    fn halves_round_up_and_near_halves_do_not() {
        assert_eq!(round(-2.5), -2.0);
        assert_eq!(round(2.5), 3.0);
        assert_eq!(round(0.499_999_999_999_999_94), 0.0);
        assert!(round(-0.4).is_sign_negative());
        assert!(round(-0.5).is_sign_negative());
        assert!(round(0.4).is_sign_positive());
    }

    #[test]
    fn unsafe_integers_are_told_apart() {
        assert!(is_safe_integer(MAX_SAFE_INTEGER));
        assert!(is_safe_integer(-3.0));
        for value in [MAX_SAFE_INTEGER + 1.0, 0.5, f64::NAN, f64::INFINITY] {
            assert!(!is_safe_integer(value), "{value}");
        }
    }
}
