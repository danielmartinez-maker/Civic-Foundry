#include <civic/world/geometry/SegmentMath.hpp>

#include <cmath>

#include <civic/jsmath/JsMath.hpp>
#include <civic/world/geometry/GeometryTolerance.hpp>

namespace civic::world {
namespace {

double cross(const Point2& a, const Point2& b, const Point2& c) noexcept {
    return (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
}

} // namespace

bool pointOnSegment(const Point2& point, const Segment2& segment) noexcept {
    if (std::fabs(cross(segment.a, segment.b, point)) > geometry_epsilon) return false;
    return point.x >= js::min(segment.a.x, segment.b.x) - geometry_epsilon
        && point.x <= js::max(segment.a.x, segment.b.x) + geometry_epsilon
        && point.y >= js::min(segment.a.y, segment.b.y) - geometry_epsilon
        && point.y <= js::max(segment.a.y, segment.b.y) + geometry_epsilon;
}

bool segmentsIntersect(const Segment2& first, const Segment2& second) noexcept {
    const double c1 = cross(first.a, first.b, second.a);
    const double c2 = cross(first.a, first.b, second.b);
    const double c3 = cross(second.a, second.b, first.a);
    const double c4 = cross(second.a, second.b, first.b);
    constexpr double eps = geometry_epsilon;
    if (((c1 > eps && c2 < -eps) || (c1 < -eps && c2 > eps)) && ((c3 > eps && c4 < -eps) || (c3 < -eps && c4 > eps))) return true;
    return (std::fabs(c1) <= eps && pointOnSegment(second.a, first))
        || (std::fabs(c2) <= eps && pointOnSegment(second.b, first))
        || (std::fabs(c3) <= eps && pointOnSegment(first.a, second))
        || (std::fabs(c4) <= eps && pointOnSegment(first.b, second));
}

Point2 nearestPointOnSegment(const Point2& point, const Segment2& segment) noexcept {
    const double dx = segment.b.x - segment.a.x;
    const double dy = segment.b.y - segment.a.y;
    const double length_squared = dx * dx + dy * dy;
    if (length_squared <= geometry_epsilon) return segment.a;
    const double t = js::max(0.0, js::min(1.0, ((point.x - segment.a.x) * dx + (point.y - segment.a.y) * dy) / length_squared));
    return {segment.a.x + t * dx, segment.a.y + t * dy};
}

double polylineLength(const Polyline2& polyline) noexcept {
    double total = 0.0;
    for (std::size_t index = 1; index < polyline.points.size(); ++index) {
        const auto& a = polyline.points[index - 1];
        const auto& b = polyline.points[index];
        total += js::hypot(b.x - a.x, b.y - a.y);
    }
    return total;
}

} // namespace civic::world
