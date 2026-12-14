#include <civic/world/geometry/GeometryIndex.hpp>

#include <algorithm>
#include <array>
#include <cmath>
#include <limits>
#include <set>

#include <civic/core/Utf16Ordinal.hpp>
#include <civic/jsmath/JsMath.hpp>
#include <civic/jsmath/JsString.hpp>
#include <civic/world/geometry/PolygonMath.hpp>

namespace civic::world {
namespace {

// GeometryIndex.ts carries its own epsilon-free helpers; they are ported
// separately from PolygonMath/SegmentMath on purpose.

bool validBounds(const BoundingBox2& bounds) noexcept {
    return std::isfinite(bounds.min_x) && std::isfinite(bounds.min_y) && std::isfinite(bounds.max_x) && std::isfinite(bounds.max_y)
        && bounds.max_x > bounds.min_x && bounds.max_y > bounds.min_y;
}

bool inBounds(const Point2& point, const BoundingBox2& bounds) noexcept {
    return point.x >= bounds.min_x && point.x <= bounds.max_x && point.y >= bounds.min_y && point.y <= bounds.max_y;
}

double cross(const Point2& a, const Point2& b, const Point2& c) noexcept {
    return (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
}

bool rawSegmentsIntersect(const Point2& a, const Point2& b, const Point2& c, const Point2& d) noexcept {
    const double o1 = cross(a, b, c);
    const double o2 = cross(a, b, d);
    const double o3 = cross(c, d, a);
    const double o4 = cross(c, d, b);
    return ((o1 >= 0 && o2 <= 0) || (o1 <= 0 && o2 >= 0)) && ((o3 >= 0 && o4 <= 0) || (o3 <= 0 && o4 >= 0));
}

bool rawPolygonIntersectsBounds(const Polygon2& polygon, const BoundingBox2& bounds) noexcept {
    const auto pb = polygonBounds(polygon);
    if (pb.max_x < bounds.min_x || pb.min_x > bounds.max_x || pb.max_y < bounds.min_y || pb.min_y > bounds.max_y) return false;
    for (const auto& point : polygon.points) if (inBounds(point, bounds)) return true;
    const std::array<Point2, 4> corners{{
        {bounds.min_x, bounds.min_y}, {bounds.max_x, bounds.min_y}, {bounds.max_x, bounds.max_y}, {bounds.min_x, bounds.max_y},
    }};
    for (const auto& corner : corners) if (pointInPolygon(corner, polygon, true)) return true;
    const auto& points = polygon.points;
    for (std::size_t i = 0; i < points.size(); ++i) {
        const auto& a = points[i];
        const auto& b = points[(i + 1) % points.size()];
        for (std::size_t j = 0; j < 4; ++j) if (rawSegmentsIntersect(a, b, corners[j], corners[(j + 1) % 4])) return true;
    }
    return false;
}

double distance(const Point2& a, const Point2& b) noexcept { return js::hypot(a.x - b.x, a.y - b.y); }

double pointSegmentDistance(const Point2& point, const Point2& a, const Point2& b) noexcept {
    const double dx = b.x - a.x;
    const double dy = b.y - a.y;
    const double length_squared = dx * dx + dy * dy;
    if (length_squared == 0) return distance(point, a);
    const double t = js::max(0.0, js::min(1.0, ((point.x - a.x) * dx + (point.y - a.y) * dy) / length_squared));
    return distance(point, {a.x + t * dx, a.y + t * dy});
}

// entitySort: deeper kinds first, then id.localeCompare.
bool entityBefore(const GeographyEntity& a, const GeographyEntity& b) noexcept {
    const int depth = geographyDepth(b.kind) - geographyDepth(a.kind);
    if (depth != 0) return depth < 0;
    return js::localeCompare(a.id, b.id) < 0;
}

template <class T>
bool idBefore(const T& a, const T& b) noexcept { return js::localeCompare(a.id, b.id) < 0; }

Error radiusError() { return make_error(ErrorCode::invalid_argument, "radius must be non-negative"); }

} // namespace

GeometryIndex::GeometryIndex(const BoundingBox2& world_bounds) noexcept
    : world_bounds_(world_bounds),
      grid_width_(js::max(1.0, js::round(world_bounds.max_x - world_bounds.min_x))),
      grid_height_(js::max(1.0, js::round(world_bounds.max_y - world_bounds.min_y))) {}

Result<GeometryIndex> GeometryIndex::create(const BoundingBox2& world_bounds) {
    if (!validBounds(world_bounds)) return std::unexpected(make_error(ErrorCode::invalid_argument, "invalid geometry index bounds"));
    return GeometryIndex(world_bounds);
}

double GeometryIndex::bucketX(double x) const noexcept { return std::floor((x - world_bounds_.min_x) / bucket_size_); }
double GeometryIndex::bucketY(double y) const noexcept { return std::floor((y - world_bounds_.min_y) / bucket_size_); }

const std::vector<std::string>* GeometryIndex::bucket(double bx, double by) const {
    // A NaN coordinate formats as the key "NaN,…" in TypeScript, which is never stored.
    if (std::isnan(bx) || std::isnan(by)) return nullptr;
    const auto found = entity_buckets_.find({bx, by});
    return found == entity_buckets_.end() ? nullptr : &found->second;
}

const GeographyEntity& GeometryIndex::entity(const std::string& id) const { return entity_by_id_.at(id); }

Result<void> GeometryIndex::rebuild(std::span<const GeographyEntity> entities, std::span<const ChannelSegment> channels, std::span<const IndexedPoint> points) {
    entity_by_id_.clear();
    entity_buckets_.clear();
    const double area = (world_bounds_.max_x - world_bounds_.min_x) * (world_bounds_.max_y - world_bounds_.min_y);
    bucket_size_ = js::max(4.0, js::sqrt(area / js::max(1.0, static_cast<double>(entities.size()))));
    std::vector<GeographyEntity> sorted(entities.begin(), entities.end());
    std::stable_sort(sorted.begin(), sorted.end(), idBefore<GeographyEntity>);
    const Utf16OrdinalLess utf16_less;
    for (auto& item : sorted) {
        if (entity_by_id_.contains(item.id)) return std::unexpected(make_error(ErrorCode::invalid_argument, "duplicate indexed entity: " + item.id));
        const auto bounds = polygonBounds(item.boundary);
        const std::string id = item.id;
        entity_by_id_.emplace(id, std::move(item));
        for (double by = bucketY(bounds.min_y); by <= bucketY(bounds.max_y); ++by) {
            for (double bx = bucketX(bounds.min_x); bx <= bucketX(bounds.max_x); ++bx) {
                auto& ids = entity_buckets_[{bx + 0.0, by + 0.0}];
                ids.push_back(id);
                std::stable_sort(ids.begin(), ids.end(), utf16_less);
            }
        }
    }
    points_.assign(points.begin(), points.end());
    std::stable_sort(points_.begin(), points_.end(), idBefore<IndexedPoint>);
    channels_.assign(channels.begin(), channels.end());
    std::stable_sort(channels_.begin(), channels_.end(), idBefore<ChannelSegment>);
    return {};
}

std::vector<GeographyEntity> GeometryIndex::entitiesAt(const Point2& point, std::optional<GeographyKind> kind) const {
    std::vector<GeographyEntity> output;
    if (const auto* ids = bucket(bucketX(point.x), bucketY(point.y))) {
        for (const auto& id : *ids) {
            const auto& candidate = entity(id);
            if ((!kind || candidate.kind == *kind) && pointInPolygon(point, candidate.boundary, true)) output.push_back(candidate);
        }
    }
    std::stable_sort(output.begin(), output.end(), entityBefore);
    return output;
}

Result<std::vector<GeographyEntity>> GeometryIndex::queryBounds(const BoundingBox2& bounds, std::optional<GeographyKind> kind) const {
    if (!validBounds(bounds)) return std::unexpected(make_error(ErrorCode::invalid_argument, "invalid geometry query bounds"));
    // Set<string> iteration order is insertion order.
    std::vector<std::string> candidates;
    std::set<std::string> seen;
    for (double by = bucketY(bounds.min_y); by <= bucketY(bounds.max_y); ++by) {
        for (double bx = bucketX(bounds.min_x); bx <= bucketX(bounds.max_x); ++bx) {
            if (const auto* ids = bucket(bx, by)) {
                for (const auto& id : *ids) if (seen.insert(id).second) candidates.push_back(id);
            }
        }
    }
    std::vector<GeographyEntity> output;
    for (const auto& id : candidates) {
        const auto& candidate = entity(id);
        if ((!kind || candidate.kind == *kind) && rawPolygonIntersectsBounds(candidate.boundary, bounds)) output.push_back(candidate);
    }
    std::stable_sort(output.begin(), output.end(), entityBefore);
    return output;
}

Result<std::vector<IndexedPoint>> GeometryIndex::nearbyPoints(const Point2& point, double radius, const std::optional<std::string>& category) const {
    if (!std::isfinite(radius) || radius < 0) return std::unexpected(radiusError());
    std::vector<std::pair<double, const IndexedPoint*>> matches;
    for (const auto& item : points_) {
        const double d = distance(point, item.point);
        if (d <= radius && (!category || item.category == *category)) matches.emplace_back(d, &item);
    }
    std::stable_sort(matches.begin(), matches.end(), [](const auto& a, const auto& b) {
        if (a.first != b.first) return a.first < b.first;
        return js::localeCompare(a.second->id, b.second->id) < 0;
    });
    std::vector<IndexedPoint> output;
    output.reserve(matches.size());
    for (const auto& match : matches) output.push_back(*match.second);
    return output;
}

Result<std::vector<std::string>> GeometryIndex::channelIdsNear(const Point2& point, double radius) const {
    if (!std::isfinite(radius) || radius < 0) return std::unexpected(radiusError());
    const double cells = grid_width_ * grid_height_;
    std::vector<std::pair<double, std::string>> matches;
    for (const auto& channel : channels_) {
        Point2 endpoints[2];
        const std::int64_t indices[2] = {channel.from_index, channel.to_index};
        for (int end = 0; end < 2; ++end) {
            const auto index = static_cast<double>(indices[end]);
            if (index < 0 || index >= cells) return std::unexpected(make_error(ErrorCode::invalid_argument, "channel index outside geometry bounds"));
            endpoints[end] = {world_bounds_.min_x + std::fmod(index, grid_width_) + 0.5, world_bounds_.min_y + std::floor(index / grid_width_) + 0.5};
        }
        const double d = pointSegmentDistance(point, endpoints[0], endpoints[1]);
        if (d <= radius) matches.emplace_back(d, channel.id);
    }
    std::stable_sort(matches.begin(), matches.end(), [](const auto& a, const auto& b) {
        if (a.first != b.first) return a.first < b.first;
        return js::localeCompare(a.second, b.second) < 0;
    });
    std::vector<std::string> output;
    output.reserve(matches.size());
    for (auto& match : matches) output.push_back(std::move(match.second));
    return output;
}

} // namespace civic::world
