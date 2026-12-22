//! `Math.min`, `Math.max` and other number rules as JavaScript defines them.
//!
//! Rust's `f64::min` and `f64::max` drop NaN and leave the sign of zero
//! unspecified. JavaScript propagates NaN and orders -0 below +0.

pub use prism_domain::js_math::{MAX_SAFE_INTEGER, is_safe_integer, round};

pub fn min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a == b {
        if a.is_sign_negative() { a } else { b }
    } else if a < b {
        a
    } else {
        b
    }
}

pub fn max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a == b {
        if a.is_sign_negative() { b } else { a }
    } else if a > b {
        a
    } else {
        b
    }
}

pub fn clamp(value: f64, least: f64, most: f64) -> f64 {
    max(least, min(most, value))
}

pub fn clamp01(value: f64) -> f64 {
    clamp(value, 0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nan_propagates_from_either_side() {
        for f in [min, max] {
            assert!(f(f64::NAN, 1.0).is_nan());
            assert!(f(1.0, f64::NAN).is_nan());
        }
    }

    #[test]
    fn negative_zero_sorts_below_positive_zero() {
        for (a, b) in [(0.0, -0.0), (-0.0, 0.0)] {
            assert!(min(a, b).is_sign_negative());
            assert!(max(a, b).is_sign_positive());
        }
    }

    #[test]
    fn clamp_limits_both_ends() {
        assert_eq!(clamp01(-2.0), 0.0);
        assert_eq!(clamp01(0.25), 0.25);
        assert_eq!(clamp01(2.0), 1.0);
    }
}
