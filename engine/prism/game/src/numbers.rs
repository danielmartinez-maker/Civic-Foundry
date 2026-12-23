//! Numbers as text, the way JavaScript writes them.

use prism_world::js_math::round;

/// Doubles this large are integers.
const INTEGERS_FROM: f64 = (1_u64 << 52) as f64;

/// The shortest digits that give the number, and the power of ten of the first one.
fn shortest(magnitude: f64) -> (String, i32) {
    let text = format!("{magnitude:e}");
    let (digits, power) = text.split_once('e').expect("`e` is in this format");
    let power = power.parse().expect("the power is an integer");
    (digits.replace('.', ""), power)
}

/// `String(value)`.
pub fn plain(value: f64) -> String {
    if value.is_nan() {
        return "NaN".to_owned();
    }
    if value == 0.0 {
        return "0".to_owned();
    }
    let sign = if value < 0.0 { "-" } else { "" };
    if value.is_infinite() {
        return format!("{sign}Infinity");
    }
    let (digits, power) = shortest(value.abs());
    if (-6..21).contains(&power) {
        // This never uses an exponent.
        return format!("{value}");
    }
    let (first, rest) = digits.split_at(1);
    let point = if rest.is_empty() { "" } else { "." };
    format!("{sign}{first}{point}{rest}e{power:+}")
}

/// `value.toFixed(digits)`.
pub fn fixed(value: f64, digits: usize) -> String {
    let magnitude = value.abs();
    if magnitude.is_nan() || magnitude >= 1e21 {
        return plain(value);
    }
    let sign = if value < 0.0 { "-" } else { "" };
    if magnitude >= INTEGERS_FROM {
        return format!("{sign}{magnitude:.digits$}");
    }
    // Rust rounds halves to even here, but writes every digit of the number if asked.
    // No double has more than 1,074 digits after the point.
    let exact = format!("{magnitude:.1074}");
    let point = exact.find('.').expect("there are digits after the point");
    format!("{sign}{}", rounded(&exact, point, digits))
}

/// Cuts a decimal off after some digits, and rounds halves up.
fn rounded(decimal: &str, point: usize, digits: usize) -> String {
    let end = point + 1 + digits;
    let is_up = decimal
        .as_bytes()
        .get(end)
        .is_some_and(|&next| next >= b'5');
    let mut kept: Vec<u8> = decimal.bytes().take(end).collect();
    if digits == 0 {
        kept.truncate(point);
    }
    if is_up {
        let mut at = kept.len();
        loop {
            if at == 0 {
                kept.insert(0, b'1');
                break;
            }
            at -= 1;
            match kept[at] {
                b'.' => {}
                b'9' => kept[at] = b'0',
                _ => {
                    kept[at] += 1;
                    break;
                }
            }
        }
    }
    String::from_utf8(kept).expect("digits are ASCII")
}

/// `value.toLocaleString("en-US")` with this many digits after the point.
pub fn grouped(value: f64, least: usize, most: usize) -> String {
    let sign = if value.is_sign_negative() { "-" } else { "" };
    if !value.is_finite() {
        let name = if value.is_nan() { "NaN" } else { "∞" };
        return format!("{sign}{name}");
    }
    // This starts from the shortest digits, unlike `toFixed`.
    let mut text = format!("{}", value.abs());
    if !text.contains('.') {
        text.push('.');
    }
    let point = text.find('.').expect("it was just added");
    text.push_str(&"0".repeat((point + 1 + most).saturating_sub(text.len())));
    let mut text = rounded(&text, point, most);
    if let Some(point) = text.find('.') {
        while text.len() > point + 1 + least && text.ends_with('0') {
            text.pop();
        }
        if text.ends_with('.') {
            text.pop();
        }
    }
    let point = text.find('.').unwrap_or(text.len());
    for comma in (1..point).rev().filter(|at| (point - at).is_multiple_of(3)) {
        text.insert(comma, ',');
    }
    format!("{sign}{text}")
}

/// Dollars, with cents and up to `most` digits after the point.
pub fn dollars(value: f64, most: usize) -> String {
    let text = grouped(value, 2, most);
    match text.strip_prefix('-') {
        Some(text) => format!("-${text}"),
        None => format!("${text}"),
    }
}

/// `Math.round(value)`.
pub fn whole(value: f64) -> String {
    plain(round(value))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_numbers_match_node() {
        let cases = [
            (0.0, "0"),
            (-0.0, "0"),
            (0.1 + 0.2, "0.30000000000000004"),
            (-12.5, "-12.5"),
            (1e20, "100000000000000000000"),
            (1e21, "1e+21"),
            (-1.25e22, "-1.25e+22"),
            (0.000_001, "0.000001"),
            (0.000_000_15, "1.5e-7"),
            (5e-324, "5e-324"),
            (f64::NAN, "NaN"),
            (f64::NEG_INFINITY, "-Infinity"),
        ];
        for (value, text) in cases {
            assert_eq!(plain(value), text);
        }
    }

    #[test]
    fn fixed_digits_match_node() {
        let cases = [
            (2.5, 0, "3"),
            (0.5, 0, "1"),
            (1.005, 2, "1.00"),
            (99.95, 1, "100.0"),
            (9.96, 1, "10.0"),
            (0.25, 1, "0.3"),
            (-0.04, 1, "-0.0"),
            (-0.0, 1, "0.0"),
            (-1.45, 1, "-1.4"),
            (1e-10, 2, "0.00"),
            (4_503_599_627_370_497.0, 1, "4503599627370497.0"),
            (1e21, 2, "1e+21"),
            (f64::INFINITY, 1, "Infinity"),
        ];
        for (value, digits, text) in cases {
            assert_eq!(fixed(value, digits), text, "{value} with {digits}");
        }
    }

    #[test]
    fn grouped_numbers_match_node() {
        let cases = [
            (0.0, 0, 3, "0"),
            (-0.0, 0, 3, "-0"),
            (999.0, 0, 3, "999"),
            (1_234_567.891_2, 0, 3, "1,234,567.891"),
            (999_999.999_9, 0, 3, "1,000,000"),
            (1.000_05, 2, 4, "1.0001"),
            (1.5, 2, 4, "1.50"),
            (0.5, 0, 0, "1"),
        ];
        for (value, least, most, text) in cases {
            assert_eq!(grouped(value, least, most), text);
        }
        assert_eq!(dollars(-1234.5, 4), "-$1,234.50");
        assert_eq!(dollars(0.12345, 4), "$0.1235");
    }
}
