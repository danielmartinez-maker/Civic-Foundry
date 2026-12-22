//! `Number(value.toFixed(digits))` as JavaScript defines it.

/// Rounds to `digits` decimals, at most 8, from the exact binary value. Ties
/// round away from zero; Rust's own formatting rounds them to even.
pub fn to_fixed(value: f64, digits: u32) -> f64 {
    debug_assert!(digits <= 8);
    const SIGNIFICAND_BITS: u32 = 52;
    let magnitude = value.abs();
    // Every double this large is already an integer. NaN also passes through.
    if magnitude.is_nan() || magnitude >= (1_u64 << SIGNIFICAND_BITS) as f64 {
        return value;
    }
    let bits = magnitude.to_bits();
    let exponent = (bits >> SIGNIFICAND_BITS) as i32;
    if exponent == 0 {
        return if value < 0.0 { -0.0 } else { 0.0 };
    }
    let significand = (bits & ((1 << SIGNIFICAND_BITS) - 1)) | (1 << SIGNIFICAND_BITS);
    // magnitude == significand / 2^shift, with shift at least 1 here.
    let shift = (1075 - exponent) as u32;
    let power = 10_u64.pow(digits);
    let scaled = u128::from(significand) * u128::from(power);
    // `scaled` is below 2^80, so a larger shift always rounds to zero.
    let rounded = if shift > 100 {
        0
    } else {
        (scaled + (1_u128 << (shift - 1))) >> shift
    };
    let result = if rounded < 1 << 53 {
        // Both operands are exact, so this division rounds correctly.
        rounded as f64 / power as f64
    } else {
        parse_decimal(rounded, power, digits)
    };
    if value < 0.0 { -result } else { result }
}

fn parse_decimal(rounded: u128, power: u64, digits: u32) -> f64 {
    let power = u128::from(power);
    format!(
        "{}.{:0width$}",
        rounded / power,
        rounded % power,
        width = digits as usize
    )
    .parse()
    .expect("digits around one decimal point always parse")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_values_recorded_from_node() {
        let cases = [
            (0.0078125, 6, 0.007813),
            (-0.0078125, 6, -0.007813),
            (1.005, 2, 1.0),
            (-1e-9, 6, -0.0),
            (-0.0, 6, 0.0),
            (0.5, 0, 1.0),
            (2.5, 0, 3.0),
            (123456789.12345678, 5, 123456789.12346),
            (1e20, 2, 1e20),
            (98765432109.12346, 6, 98765432109.12346),
            (5e-324, 8, 0.0),
        ];
        for (value, digits, expected) in cases {
            let actual = to_fixed(value, digits);
            assert_eq!(
                actual.to_bits(),
                f64::to_bits(expected),
                "{value} to {digits} digits gave {actual}"
            );
        }
    }
}
