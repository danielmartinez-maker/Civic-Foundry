#include <civic/world/geography/AdministrativeBoundaryGenerator.hpp>

#include <algorithm>
#include <cmath>
#include <optional>
#include <string>
#include <utility>

#include <civic/jsmath/JsMath.hpp>
#include <civic/world/geometry/GeometryTolerance.hpp>
#include <civic/world/geometry/PolygonMath.hpp>

namespace civic::world {
namespace {

using PolygonPair = std::pair<Polygon2, Polygon2>;

std::string padded(int value) {
    std::string text = std::to_string(value);
    if (text.size() < 3) text.insert(0, 3 - text.size(), '0');
    return text;
}

double signedDistance(const Point2& point, double nx, double ny, double c) noexcept { return nx * point.x + ny * point.y - c; }

std::vector<Point2> clean(const std::vector<Point2>& points) {
    std::vector<Point2> output;
    for (const auto& point : points) {
        if (output.empty() || !pointsNearlyEqual(output.back(), point)) output.push_back(point);
    }
    if (output.size() > 1 && pointsNearlyEqual(output.front(), output.back())) output.pop_back();
    return output;
}

std::vector<Point2> clipHalfPlane(const Polygon2& polygon, double nx, double ny, double c, bool keep_positive) {
    std::vector<Point2> output;
    const auto inside = [keep_positive](double d) { return keep_positive ? d >= -geometry_epsilon : d <= geometry_epsilon; };
    const auto count = polygon.points.size();
    for (std::size_t index = 0; index < count; ++index) {
        const Point2& a = polygon.points[index];
        const Point2& b = polygon.points[(index + 1) % count];
        const double da = signedDistance(a, nx, ny, c);
        const double db = signedDistance(b, nx, ny, c);
        const bool a_in = inside(da);
        const bool b_in = inside(db);
        if (a_in) output.push_back(a);
        if (a_in != b_in) {
            const double denominator = da - db;
            const double t = std::fabs(denominator) <= geometry_epsilon ? 0.5 : da / denominator;
            output.push_back({a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t});
        }
    }
    return clean(output);
}

// Ok(nullopt) mirrors the TypeScript `null` return; errors are the uncaught
// centroid exception.
Result<std::optional<PolygonPair>> trySplit(const Polygon2& polygon, double angle, double offset) {
    auto centroid = polygonCentroid(polygon);
    if (!centroid) return std::unexpected(centroid.error());
    const double nx = js::cos(angle);
    const double ny = js::sin(angle);
    const double c = nx * centroid->x + ny * centroid->y + offset;
    const auto first = clipHalfPlane(polygon, nx, ny, c, false);
    const auto second = clipHalfPlane(polygon, nx, ny, c, true);
    if (first.size() < 3 || second.size() < 3) return std::optional<PolygonPair>{};
    auto a = normalizePolygon(first);
    if (!a) return std::optional<PolygonPair>{};
    auto b = normalizePolygon(second);
    if (!b) return std::optional<PolygonPair>{};
    const double min_area = polygonArea(polygon) * 0.08;
    if (polygonArea(*a) >= min_area && polygonArea(*b) >= min_area) return std::optional<PolygonPair>{PolygonPair{std::move(*a), std::move(*b)}};
    return std::optional<PolygonPair>{};
}

Result<PolygonPair> splitPolygon(const Polygon2& polygon, SeededRandom& rng) {
    const auto bounds = polygonBounds(polygon);
    const double width = bounds.max_x - bounds.min_x;
    const double height = bounds.max_y - bounds.min_y;
    const double base_angle = width >= height ? 0.0 : js::pi / 2.0;
    const double scale = js::max(width, height);
    for (int attempt = 0; attempt < 8; ++attempt) {
        const double angle = base_angle + (rng.next() - 0.5) * 0.9;
        const double offset = (rng.next() - 0.5) * scale * 0.16;
        auto split = trySplit(polygon, angle, offset);
        if (!split) return std::unexpected(split.error());
        if (*split) return std::move(**split);
    }
    auto fallback = trySplit(polygon, base_angle, 0.0);
    if (!fallback) return std::unexpected(fallback.error());
    if (!*fallback) return std::unexpected(make_error(ErrorCode::invalid_argument, "failed deterministic administrative split"));
    return std::move(**fallback);
}

Result<std::vector<Polygon2>> partition(const Polygon2& polygon, std::uint32_t count, SeededRandom& rng) {
    std::vector<Polygon2> parts{polygon};
    while (parts.size() < count) {
        std::size_t index = 0;
        for (std::size_t i = 1; i < parts.size(); ++i) {
            if (polygonArea(parts[i]) > polygonArea(parts[index])) index = i;
        }
        const Polygon2 source = parts[index];
        parts.erase(parts.begin() + static_cast<std::ptrdiff_t>(index));
        auto split = splitPolygon(source, rng);
        if (!split) return std::unexpected(split.error());
        parts.push_back(std::move(split->first));
        parts.push_back(std::move(split->second));
    }
    // Every part is a normalized split result, so the centroids exist; they are
    // computed once up front instead of inside the comparator.
    std::vector<std::pair<Point2, Polygon2>> keyed;
    keyed.reserve(parts.size());
    for (auto& part : parts) {
        auto centroid = polygonCentroid(part);
        if (!centroid) return std::unexpected(centroid.error());
        keyed.emplace_back(*centroid, std::move(part));
    }
    // JS: `ca.x - cb.x || ca.y - cb.y` with a stable sort.
    std::stable_sort(keyed.begin(), keyed.end(), [](const auto& left, const auto& right) {
        const double dx = left.first.x - right.first.x;
        const double order = (dx != 0.0 && !std::isnan(dx)) ? dx : left.first.y - right.first.y;
        return order < 0.0;
    });
    std::vector<Polygon2> output;
    output.reserve(keyed.size());
    for (auto& [centroid, part] : keyed) output.push_back(std::move(part));
    return output;
}

GeographyEntity makeEntity(GeographyKind kind, const std::optional<std::string>& parent_id, int ordinal, Polygon2 boundary,
                           const std::string& parent_sort) {
    const std::string ord = padded(ordinal);
    GeographyEntity entity;
    entity.id = kind == GeographyKind::region ? std::string("region:0")
                                              : std::string(toString(kind)) + ":" + parent_id.value_or("null") + ":" + ord;
    entity.kind = kind;
    entity.parent_id = parent_id;
    entity.boundary = std::move(boundary);
    entity.sort_key = parent_sort + "." + ord;
    return entity;
}

std::uint32_t childCount(SeededRandom& rng, std::uint32_t spread) { return 2U + rng.nextInt(spread).value(); }

} // namespace

Result<std::vector<GeographyEntity>> generateAdministrativeHierarchy(const Polygon2& root, SeededRandom& rng) {
    std::vector<GeographyEntity> entities;
    const auto region = makeEntity(GeographyKind::region, std::nullopt, 0, root, "");
    entities.push_back(region);
    const auto municipality = makeEntity(GeographyKind::municipality, region.id, 0, root, region.sort_key);
    entities.push_back(municipality);
    const auto district_count = childCount(rng, 3);
    auto districts = partition(root, district_count, rng);
    if (!districts) return std::unexpected(districts.error());
    for (std::size_t district_index = 0; district_index < districts->size(); ++district_index) {
        auto district = makeEntity(GeographyKind::district, municipality.id, static_cast<int>(district_index), (*districts)[district_index],
                                   municipality.sort_key);
        entities.push_back(district);
        const auto neighborhood_count = childCount(rng, 3);
        auto neighborhoods = partition(district.boundary, neighborhood_count, rng);
        if (!neighborhoods) return std::unexpected(neighborhoods.error());
        for (std::size_t neighborhood_index = 0; neighborhood_index < neighborhoods->size(); ++neighborhood_index) {
            auto neighborhood = makeEntity(GeographyKind::neighborhood, district.id, static_cast<int>(neighborhood_index),
                                           (*neighborhoods)[neighborhood_index], district.sort_key);
            entities.push_back(neighborhood);
            const auto block_count = childCount(rng, 5);
            auto blocks = partition(neighborhood.boundary, block_count, rng);
            if (!blocks) return std::unexpected(blocks.error());
            for (std::size_t block_index = 0; block_index < blocks->size(); ++block_index) {
                entities.push_back(makeEntity(GeographyKind::block, neighborhood.id, static_cast<int>(block_index),
                                              std::move((*blocks)[block_index]), neighborhood.sort_key));
            }
        }
    }
    return entities;
}

} // namespace civic::world
