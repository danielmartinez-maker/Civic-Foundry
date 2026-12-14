#pragma once

#include <cmath>

#include <civic/world/geometry/GeometryTypes.hpp>

namespace civic::world {

// Native counterpart of src/world/geometry/GeometryTolerance.ts (W001).
inline constexpr double geometry_epsilon = 1e-9;

[[nodiscard]] inline bool nearlyEqual(double a, double b) noexcept { return std::fabs(a - b) <= geometry_epsilon; }
[[nodiscard]] inline bool pointsNearlyEqual(const Point2& a, const Point2& b) noexcept {
    return nearlyEqual(a.x, b.x) && nearlyEqual(a.y, b.y);
}

} // namespace civic::world
