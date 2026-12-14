#pragma once

#include <civic/world/geometry/GeometryTypes.hpp>

namespace civic::world {

// Native counterpart of src/world/geometry/SegmentMath.ts (W001).
[[nodiscard]] bool pointOnSegment(const Point2& point, const Segment2& segment) noexcept;
[[nodiscard]] bool segmentsIntersect(const Segment2& first, const Segment2& second) noexcept;
[[nodiscard]] Point2 nearestPointOnSegment(const Point2& point, const Segment2& segment) noexcept;
[[nodiscard]] double polylineLength(const Polyline2& polyline) noexcept;

} // namespace civic::world
