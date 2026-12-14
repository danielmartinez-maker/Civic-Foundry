#pragma once

#include <cstdint>
#include <span>
#include <string>

namespace civic::js {

// JavaScript-faithful numeric primitives.
//
// The TypeScript reference runs on Node.js 22 (V8 12.4). Every function here
// returns exactly the IEEE-754 double that the corresponding JavaScript
// expression produces there, on every native platform. Transcendental
// functions route through the vendored V8 fdlibm port
// (cpp/third_party/v8-fdlibm); never call <cmath> transcendentals from code
// that must match TypeScript.

[[nodiscard]] double sin(double x) noexcept;
[[nodiscard]] double cos(double x) noexcept;
[[nodiscard]] double exp(double x) noexcept;
[[nodiscard]] double atan2(double y, double x) noexcept;
[[nodiscard]] double log1p(double x) noexcept;
[[nodiscard]] double pow(double base, double exponent) noexcept;
// Math.sqrt is correctly rounded on every IEEE-754 platform.
[[nodiscard]] double sqrt(double x) noexcept;
// Math.hypot, using V8's scaled Kahan-summation algorithm.
[[nodiscard]] double hypot(double a, double b) noexcept;
[[nodiscard]] double hypot(std::span<const double> values) noexcept;
// Math.min / Math.max over two values (NaN-propagating, -0 < +0).
[[nodiscard]] double min(double a, double b) noexcept;
[[nodiscard]] double max(double a, double b) noexcept;
// Math.floor / Math.ceil / Math.abs / Math.round.
[[nodiscard]] double floor(double x) noexcept;
[[nodiscard]] double ceil(double x) noexcept;
[[nodiscard]] double abs(double x) noexcept;
[[nodiscard]] double round(double x) noexcept;
// Number.isInteger / Number.isFinite.
[[nodiscard]] bool isInteger(double x) noexcept;
[[nodiscard]] bool isFinite(double x) noexcept;

// ECMAScript ToInt32 / ToUint32 (the conversions behind `^`, `|`, `>>> 0`).
[[nodiscard]] std::int32_t toInt32(double x) noexcept;
[[nodiscard]] std::uint32_t toUint32(double x) noexcept;

// Number.prototype.toFixed(digits) for digits in [0, 100].
[[nodiscard]] std::string toFixed(double x, int digits);
// Number(x.toFixed(digits)): the idiom the TypeScript code uses to quantize.
[[nodiscard]] double roundFixed(double x, int digits);
// Number.prototype.toString() for finite values (shortest round-trip form).
[[nodiscard]] std::string toString(double x);

inline constexpr double pi = 3.141592653589793;
inline constexpr double sqrt2 = 1.4142135623730951;
inline constexpr double sqrt1_2 = 0.7071067811865476;

} // namespace civic::js
