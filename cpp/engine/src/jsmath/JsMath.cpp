#include <civic/jsmath/JsMath.hpp>

#include <array>
#include <bit>
#include <charconv>
#include <cmath>
#include <cstdint>
#include <limits>
#include <stdexcept>
#include <string>
#include <system_error>
#include <vector>

#include "v8_fdlibm.h"

namespace civic::js {

double sin(double x) noexcept { return jsmath::fdlibm::sin(x); }
double cos(double x) noexcept { return jsmath::fdlibm::cos(x); }
double exp(double x) noexcept { return jsmath::fdlibm::exp(x); }
double atan2(double y, double x) noexcept { return jsmath::fdlibm::atan2(y, x); }
double log1p(double x) noexcept { return jsmath::fdlibm::log1p(x); }
double pow(double base, double exponent) noexcept {
    // ECMAScript Number::exponentiate differs from C pow for these cases.
    if (std::isnan(exponent)) return std::numeric_limits<double>::quiet_NaN();
    if (exponent == 0.0) return 1.0;
    if ((base == 1.0 || base == -1.0) && std::isinf(exponent)) return std::numeric_limits<double>::quiet_NaN();
    return jsmath::fdlibm::pow(base, exponent);
}
double sqrt(double x) noexcept { return std::sqrt(x); }

double hypot(std::span<const double> values) noexcept {
    // Mirrors V8's MathHypot builtin (src/builtins/math.tq).
    if (values.empty()) return 0.0;
    bool one_arg_is_nan = false;
    double max_value = 0.0;
    for (const double value : values) {
        if (std::isnan(value)) {
            one_arg_is_nan = true;
        } else {
            const double absolute = std::fabs(value);
            if (absolute > max_value) max_value = absolute;
        }
    }
    if (max_value == std::numeric_limits<double>::infinity()) return max_value;
    if (one_arg_is_nan) return std::numeric_limits<double>::quiet_NaN();
    if (max_value == 0.0) return 0.0;
    double sum = 0.0;
    double compensation = 0.0;
    for (const double value : values) {
        const double n = (std::isnan(value) ? 0.0 : std::fabs(value)) / max_value;
        const double summand = n * n - compensation;
        const double preliminary = sum + summand;
        compensation = (preliminary - sum) - summand;
        sum = preliminary;
    }
    return std::sqrt(sum) * max_value;
}

double hypot(double a, double b) noexcept {
    const std::array<double, 2> values{a, b};
    return hypot(std::span<const double>(values));
}

double min(double a, double b) noexcept {
    if (std::isnan(a) || std::isnan(b)) return std::numeric_limits<double>::quiet_NaN();
    if (a == b) return std::signbit(a) ? a : b;
    return a < b ? a : b;
}

double max(double a, double b) noexcept {
    if (std::isnan(a) || std::isnan(b)) return std::numeric_limits<double>::quiet_NaN();
    if (a == b) return std::signbit(a) ? b : a;
    return a > b ? a : b;
}

double floor(double x) noexcept { return std::floor(x); }
double ceil(double x) noexcept { return std::ceil(x); }
double abs(double x) noexcept { return std::fabs(x); }

double round(double x) noexcept {
    if (!std::isfinite(x) || x == 0.0) return x;
    double result = std::floor(x);
    if (x - result >= 0.5) result += 1.0;
    if (result == 0.0 && std::signbit(x)) return -0.0;
    return result;
}

std::uint32_t toUint32(double x) noexcept {
    if (!std::isfinite(x)) return 0U;
    double modulo = std::fmod(std::trunc(x), 4294967296.0);
    if (modulo < 0) modulo += 4294967296.0;
    return static_cast<std::uint32_t>(modulo);
}

std::int32_t toInt32(double x) noexcept { return static_cast<std::int32_t>(toUint32(x)); }

bool isFinite(double x) noexcept { return std::isfinite(x); }
bool isInteger(double x) noexcept { return std::isfinite(x) && std::trunc(x) == x; }

namespace {

// Number of decimal fraction digits in the exact expansion of |x|.
int exactFractionDigits(double x) noexcept {
    const auto bits = std::bit_cast<std::uint64_t>(x);
    const auto biased = static_cast<int>((bits >> 52U) & 0x7ffU);
    std::uint64_t mantissa = bits & 0x000f'ffff'ffff'ffffULL;
    int exponent = 0;
    if (biased == 0) {
        exponent = -1074;
    } else {
        mantissa |= 0x0010'0000'0000'0000ULL;
        exponent = biased - 1075;
    }
    if (mantissa == 0U) return 0;
    exponent += std::countr_zero(mantissa);
    return exponent >= 0 ? 0 : -exponent;
}

} // namespace

std::string toString(double x) {
    if (std::isnan(x)) return "NaN";
    if (x == 0.0) return "0";
    if (std::isinf(x)) return x > 0 ? "Infinity" : "-Infinity";
    std::string sign = x < 0 ? "-" : "";
    const double magnitude = std::fabs(x);
    // Shortest round-trip digits and decimal exponent, per Number::toString.
    std::array<char, 64> buffer{};
    const auto [end, error] = std::to_chars(buffer.data(), buffer.data() + buffer.size(), magnitude, std::chars_format::scientific);
    if (error != std::errc{}) throw std::runtime_error("number formatting failed");
    const std::string scientific(buffer.data(), end);
    const auto e_pos = scientific.find('e');
    std::string digits;
    for (std::size_t i = 0; i < e_pos; ++i) if (scientific[i] != '.') digits.push_back(scientific[i]);
    const int k = static_cast<int>(digits.size());
    const int n = std::stoi(scientific.substr(e_pos + 1)) + 1;
    if (k <= n && n <= 21) return sign + digits + std::string(static_cast<std::size_t>(n - k), '0');
    if (0 < n && n <= 21) return sign + digits.substr(0, static_cast<std::size_t>(n)) + "." + digits.substr(static_cast<std::size_t>(n));
    if (-6 < n && n <= 0) return sign + "0." + std::string(static_cast<std::size_t>(-n), '0') + digits;
    const int exponent = n - 1;
    std::string mantissa = digits.substr(0, 1);
    if (k > 1) mantissa += "." + digits.substr(1);
    return sign + mantissa + "e" + (exponent < 0 ? "-" : "+") + std::to_string(exponent < 0 ? -exponent : exponent);
}

std::string toFixed(double x, int digits) {
    if (digits < 0 || digits > 100) throw std::range_error("toFixed() digits argument must be between 0 and 100");
    if (std::isnan(x)) return "NaN";
    if (std::fabs(x) >= 1e21) return toString(x);
    std::string sign;
    if (x < 0) sign = "-";
    // -0 formats as "0": ECMAScript only emits "-" for x < 0.
    x = std::fabs(x);
    // Exact decimal expansion with at least digits + 1 fraction digits.
    const int precision = std::max(digits + 1, exactFractionDigits(x));
    std::vector<char> buffer(static_cast<std::size_t>(precision) + 32U);
    const auto [end, error] = std::to_chars(buffer.data(), buffer.data() + buffer.size(), x, std::chars_format::fixed, precision);
    if (error != std::errc{}) throw std::runtime_error("number formatting failed");
    std::string exact(buffer.data(), end);
    const auto point = exact.find('.');
    std::string integer_part = exact.substr(0, point);
    std::string fraction = exact.substr(point + 1);
    // ECMAScript picks the larger n on a tie, i.e. round half up on |x|.
    const bool round_up = fraction[static_cast<std::size_t>(digits)] >= '5';
    std::string kept = integer_part + fraction.substr(0, static_cast<std::size_t>(digits));
    if (round_up) {
        std::size_t index = kept.size();
        while (index > 0) {
            --index;
            if (kept[index] == '9') {
                kept[index] = '0';
            } else {
                ++kept[index];
                break;
            }
            if (index == 0) kept.insert(kept.begin(), '1');
        }
    }
    const std::size_t integer_digits = kept.size() - static_cast<std::size_t>(digits);
    std::string result = sign + kept.substr(0, integer_digits);
    if (digits > 0) result += "." + kept.substr(integer_digits);
    return result;
}

double roundFixed(double x, int digits) {
    const std::string text = toFixed(x, digits);
    if (text == "NaN") return std::numeric_limits<double>::quiet_NaN();
    double value = 0.0;
    const char* first = text.data();
    const char* last = text.data() + text.size();
    const bool negative = !text.empty() && text.front() == '-';
    if (negative) ++first;
    const auto [ptr, error] = std::from_chars(first, last, value);
    if (error != std::errc{} || ptr != last) {
        // toFixed fell back to an Infinity/exponent string for |x| >= 1e21.
        return x;
    }
    return negative ? -value : value;
}

} // namespace civic::js
