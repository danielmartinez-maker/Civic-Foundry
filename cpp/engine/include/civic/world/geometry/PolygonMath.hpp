#pragma once

#include <span>

#include <civic/core/Error.hpp>
#include <civic/world/geometry/GeometryTypes.hpp>

namespace civic::world {

// Native counterpart of src/world/geometry/PolygonMath.ts (W001).
// TypeScript exceptions become Result errors carrying the same message.
[[nodiscard]] double polygonSignedArea(const Polygon2& polygon) noexcept;
[[nodiscard]] Result<Polygon2> normalizePolygon(std::span<const Point2> input);
[[nodiscard]] double polygonArea(const Polygon2& polygon) noexcept;
[[nodiscard]] double polygonPerimeter(const Polygon2& polygon) noexcept;
[[nodiscard]] Result<Point2> polygonCentroid(const Polygon2& polygon);
[[nodiscard]] BoundingBox2 polygonBounds(const Polygon2& polygon) noexcept;
[[nodiscard]] bool pointInPolygon(const Point2& point, const Polygon2& polygon, bool include_boundary = true) noexcept;
[[nodiscard]] bool polygonIntersectsBounds(const Polygon2& polygon, const BoundingBox2& bounds) noexcept;
[[nodiscard]] double frontageOverlapLength(const Polygon2& polygon, const Polyline2& frontage) noexcept;

} // namespace civic::world
