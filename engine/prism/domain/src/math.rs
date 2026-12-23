//! `sin`, `exp`, `pow` and the like, the same on every machine.
//!
//! Browsers and operating systems differ in the last digit of these, and a city
//! grows from such digits. So the game brings its own instead of theirs.
//! Whatever a city or a map depends on must use these, not `f64::sin`.

pub use libm::{atan2, cos, exp, hypot, log1p, pow, sin};

#[cfg(test)]
mod tests {
    use super::*;

    /// Where the C library of Linux and the browsers give other last digits.
    #[test]
    fn last_digits_are_our_own() {
        assert_eq!(
            sin(0.947_504_289_056_515_5).to_bits(),
            4_605_488_716_403_359_141
        );
        assert_eq!(
            cos(0.281_508_904_956_196_74).to_bits(),
            4_606_827_871_568_261_197
        );
        assert_eq!(
            log1p(45.921_566_028_233_876).to_bits(),
            4_615_848_419_491_834_422
        );
        assert_eq!(
            pow(1.302_458_183_755_587_8, 4.0).to_bits(),
            4_613_662_566_943_540_557
        );
        assert_eq!(
            hypot(-0.082_172_297_644_649_93, -21.667_398_638_931_79).to_bits(),
            4_626_792_092_067_756_075
        );
    }
}
