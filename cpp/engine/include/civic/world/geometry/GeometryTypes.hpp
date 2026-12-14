#pragma once

#include <vector>

namespace civic::world {

// Native counterpart of src/world/geometry/GeometryTypes.ts (W001).

struct Point2 final {
    double x{};
    double y{};
    friend bool operator==(const Point2&, const Point2&) = default;
};

struct Segment2 final {
    Point2 a;
    Point2 b;
};

struct Polyline2 final {
    std::vector<Point2> points;
};

struct Polygon2 final {
    std::vector<Point2> points;
    friend bool operator==(const Polygon2&, const Polygon2&) = default;
};

struct BoundingBox2 final {
    double min_x{};
    double min_y{};
    double max_x{};
    double max_y{};
    friend bool operator==(const BoundingBox2&, const BoundingBox2&) = default;
};

} // namespace civic::world
