#include <civic/world/geometry/PolygonMath.hpp>

#include <algorithm>
#include <array>
#include <cmath>
#include <limits>

#include <civic/jsmath/JsMath.hpp>
#include <civic/world/geometry/GeometryTolerance.hpp>
#include <civic/world/geometry/SegmentMath.hpp>

namespace civic::world {
namespace {

constexpr double eps = geometry_epsilon;

const Point2& wrapped(const std::vector<Point2>& points, std::size_t index) noexcept {
    return points[(index + 1) % points.size()];
}

bool pointInBounds(const Point2& point, const BoundingBox2& bounds) noexcept {
    return point.x >= bounds.min_x - eps && point.x <= bounds.max_x + eps
        && point.y >= bounds.min_y - eps && point.y <= bounds.max_y + eps;
}

double collinearOverlapLength(const Segment2& first, const Segment2& second) noexcept {
    const double dx = first.b.x - first.a.x;
    const double dy = first.b.y - first.a.y;
    const double length = js::hypot(dx, dy);
    if (length <= eps) return 0.0;
    const double cross_a = dx * (second.a.y - first.a.y) - dy * (second.a.x - first.a.x);
    const double cross_b = dx * (second.b.y - first.a.y) - dy * (second.b.x - first.a.x);
    if (std::fabs(cross_a) > eps || std::fabs(cross_b) > eps) return 0.0;
    const double ux = dx / length;
    const double uy = dy / length;
    const auto project = [&](const Point2& point) { return (point.x - first.a.x) * ux + (point.y - first.a.y) * uy; };
    const double a = project(second.a);
    const double b = project(second.b);
    const double low = js::max(0.0, js::min(a, b));
    const double high = js::min(length, js::max(a, b));
    return js::max(0.0, high - low);
}

} // namespace

double polygonSignedArea(const Polygon2& polygon) noexcept {
    double twice_area = 0.0;
    for (std::size_t index = 0; index < polygon.points.size(); ++index) {
        const auto& a = polygon.points[index];
        const auto& b = wrapped(polygon.points, index);
        twice_area += a.x * b.y - b.x * a.y;
    }
    return twice_area / 2.0;
}

Result<Polygon2> normalizePolygon(std::span<const Point2> input) {
    std::vector<Point2> points(input.begin(), input.end());
    for (const auto& point : points) {
        if (!std::isfinite(point.x) || !std::isfinite(point.y)) {
            return std::unexpected(make_error(ErrorCode::invalid_argument, "polygon coordinates must be finite"));
        }
    }
    if (points.size() > 1 && pointsNearlyEqual(points.front(), points.back())) points.pop_back();
    if (points.size() < 3) return std::unexpected(make_error(ErrorCode::invalid_argument, "polygon requires at least three unique vertices"));
    for (std::size_t i = 0; i < points.size(); ++i) {
        for (std::size_t j = i + 1; j < points.size(); ++j) {
            if (pointsNearlyEqual(points[i], points[j])) return std::unexpected(make_error(ErrorCode::invalid_argument, "polygon contains duplicate vertex"));
        }
    }
    for (std::size_t i = 0; i < points.size(); ++i) {
        const Segment2 edge_a{points[i], wrapped(points, i)};
        for (std::size_t j = i + 1; j < points.size(); ++j) {
            if (j == i + 1 || (i == 0 && j == points.size() - 1)) continue;
            const Segment2 edge_b{points[j], wrapped(points, j)};
            if (segmentsIntersect(edge_a, edge_b)) return std::unexpected(make_error(ErrorCode::invalid_argument, "polygon self-intersection"));
        }
    }
    Polygon2 polygon{std::move(points)};
    const double signed_area = polygonSignedArea(polygon);
    if (std::fabs(signed_area) <= eps) return std::unexpected(make_error(ErrorCode::invalid_argument, "polygon has zero area"));
    if (!(signed_area > 0)) std::reverse(polygon.points.begin(), polygon.points.end());
    return polygon;
}

double polygonArea(const Polygon2& polygon) noexcept { return std::fabs(polygonSignedArea(polygon)); }

double polygonPerimeter(const Polygon2& polygon) noexcept {
    double total = 0.0;
    for (std::size_t index = 0; index < polygon.points.size(); ++index) {
        const auto& a = polygon.points[index];
        const auto& b = wrapped(polygon.points, index);
        total += js::hypot(b.x - a.x, b.y - a.y);
    }
    return total;
}

Result<Point2> polygonCentroid(const Polygon2& polygon) {
    double cross_sum = 0.0;
    double x_sum = 0.0;
    double y_sum = 0.0;
    for (std::size_t index = 0; index < polygon.points.size(); ++index) {
        const auto& a = polygon.points[index];
        const auto& b = wrapped(polygon.points, index);
        const double factor = a.x * b.y - b.x * a.y;
        cross_sum += factor;
        x_sum += (a.x + b.x) * factor;
        y_sum += (a.y + b.y) * factor;
    }
    if (std::fabs(cross_sum) <= eps) return std::unexpected(make_error(ErrorCode::invalid_argument, "polygon has zero area"));
    return Point2{x_sum / (3.0 * cross_sum), y_sum / (3.0 * cross_sum)};
}

BoundingBox2 polygonBounds(const Polygon2& polygon) noexcept {
    constexpr double inf = std::numeric_limits<double>::infinity();
    BoundingBox2 bounds{inf, inf, -inf, -inf};
    for (const auto& point : polygon.points) {
        bounds.min_x = js::min(bounds.min_x, point.x);
        bounds.min_y = js::min(bounds.min_y, point.y);
        bounds.max_x = js::max(bounds.max_x, point.x);
        bounds.max_y = js::max(bounds.max_y, point.y);
    }
    return bounds;
}

bool pointInPolygon(const Point2& point, const Polygon2& polygon, bool include_boundary) noexcept {
    bool inside = false;
    const auto& points = polygon.points;
    if (points.empty()) return false;
    for (std::size_t i = 0, j = points.size() - 1; i < points.size(); j = i++) {
        const auto& a = points[j];
        const auto& b = points[i];
        if (pointOnSegment(point, {a, b})) return include_boundary;
        const bool intersects = ((a.y > point.y) != (b.y > point.y))
            && point.x < ((b.x - a.x) * (point.y - a.y)) / (b.y - a.y) + a.x;
        if (intersects) inside = !inside;
    }
    return inside;
}

bool polygonIntersectsBounds(const Polygon2& polygon, const BoundingBox2& bounds) noexcept {
    const auto pb = polygonBounds(polygon);
    if (pb.max_x < bounds.min_x - eps || pb.min_x > bounds.max_x + eps || pb.max_y < bounds.min_y - eps || pb.min_y > bounds.max_y + eps) return false;
    for (const auto& point : polygon.points) if (pointInBounds(point, bounds)) return true;
    const std::array<Point2, 4> corners{{
        {bounds.min_x, bounds.min_y}, {bounds.max_x, bounds.min_y}, {bounds.max_x, bounds.max_y}, {bounds.min_x, bounds.max_y},
    }};
    for (const auto& corner : corners) if (pointInPolygon(corner, polygon)) return true;
    for (std::size_t index = 0; index < polygon.points.size(); ++index) {
        const Segment2 edge{polygon.points[index], wrapped(polygon.points, index)};
        for (std::size_t corner = 0; corner < corners.size(); ++corner) {
            if (segmentsIntersect(edge, {corners[corner], corners[(corner + 1) % corners.size()]})) return true;
        }
    }
    return false;
}

double frontageOverlapLength(const Polygon2& polygon, const Polyline2& frontage) noexcept {
    double total = 0.0;
    for (std::size_t frontage_index = 1; frontage_index < frontage.points.size(); ++frontage_index) {
        const Segment2 segment{frontage.points[frontage_index - 1], frontage.points[frontage_index]};
        for (std::size_t polygon_index = 0; polygon_index < polygon.points.size(); ++polygon_index) {
            total += collinearOverlapLength({polygon.points[polygon_index], wrapped(polygon.points, polygon_index)}, segment);
        }
    }
    return total;
}

} // namespace civic::world
