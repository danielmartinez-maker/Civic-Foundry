#include <civic/world/geography/GeographyHierarchy.hpp>

#include <algorithm>
#include <cstdint>
#include <unordered_set>

#include <civic/core/Utf16Ordinal.hpp>
#include <civic/world/geometry/GeometryTolerance.hpp>
#include <civic/world/geometry/PolygonMath.hpp>

namespace civic::world {
namespace {

Error fail(std::string message) { return make_error(ErrorCode::invalid_argument, std::move(message)); }

std::optional<GeographyKind> parentKind(GeographyKind kind) noexcept {
    switch (kind) {
    case GeographyKind::municipality: return GeographyKind::region;
    case GeographyKind::district: return GeographyKind::municipality;
    case GeographyKind::neighborhood: return GeographyKind::district;
    case GeographyKind::block: return GeographyKind::neighborhood;
    case GeographyKind::region: return std::nullopt;
    }
    return std::nullopt;
}

int ordinalCompare(std::string_view a, std::string_view b) {
    const Utf16OrdinalLess less;
    return less(a, b) ? -1 : less(b, a) ? 1 : 0;
}

// ECMAScript WhiteSpace + LineTerminator code points (String.prototype.trim).
bool isJsTrimmable(std::uint32_t cp) noexcept {
    return (cp >= 0x09 && cp <= 0x0d) || cp == 0x20 || cp == 0xa0 || cp == 0x1680 || (cp >= 0x2000 && cp <= 0x200a) || cp == 0x2028
        || cp == 0x2029 || cp == 0x202f || cp == 0x205f || cp == 0x3000 || cp == 0xfeff;
}

// `id.trim().length === 0` for UTF-8 input. Malformed UTF-8 is never blank.
bool isBlank(std::string_view text) noexcept {
    std::size_t offset = 0;
    while (offset < text.size()) {
        std::uint32_t cp = 0;
        if (!utf16_detail::nextCodePoint(text, offset, cp)) return false;
        if (!isJsTrimmable(cp)) return false;
    }
    return true;
}

double properCross(const Point2& a, const Point2& b, const Point2& c) noexcept { return (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x); }

bool edgesProperlyCross(const Point2& a0, const Point2& a1, const Point2& b0, const Point2& b1) noexcept {
    constexpr double eps = geometry_epsilon;
    const double c1 = properCross(a0, a1, b0);
    const double c2 = properCross(a0, a1, b1);
    const double c3 = properCross(b0, b1, a0);
    const double c4 = properCross(b0, b1, a1);
    return ((c1 > eps && c2 < -eps) || (c1 < -eps && c2 > eps)) && ((c3 > eps && c4 < -eps) || (c3 < -eps && c4 > eps));
}

Point2 midpoint(const Point2& a, const Point2& b) noexcept { return {(a.x + b.x) / 2, (a.y + b.y) / 2}; }

Result<bool> materiallyOverlap(const Polygon2& a, const Polygon2& b) {
    for (const auto& point : a.points) {
        if (pointInPolygon(point, b, false)) return true;
    }
    for (const auto& point : b.points) {
        if (pointInPolygon(point, a, false)) return true;
    }
    auto centroid_a = polygonCentroid(a);
    if (!centroid_a) return std::unexpected(centroid_a.error());
    auto centroid_b = polygonCentroid(b);
    if (!centroid_b) return std::unexpected(centroid_b.error());
    if (pointInPolygon(*centroid_a, b, false) || pointInPolygon(*centroid_b, a, false)) return true;
    const auto na = a.points.size();
    const auto nb = b.points.size();
    for (std::size_t i = 0; i < na; ++i) {
        const auto& a0 = a.points[i];
        const auto& a1 = a.points[(i + 1) % na];
        if (pointInPolygon(midpoint(a0, a1), b, false)) return true;
        for (std::size_t j = 0; j < nb; ++j) {
            if (edgesProperlyCross(a0, a1, b.points[j], b.points[(j + 1) % nb])) return true;
        }
    }
    for (std::size_t i = 0; i < nb; ++i) {
        if (pointInPolygon(midpoint(b.points[i], b.points[(i + 1) % nb]), a, false)) return true;
    }
    return false;
}

Result<bool> childInsideParent(const Polygon2& child, const Polygon2& parent) {
    for (const auto& point : child.points) {
        if (!pointInPolygon(point, parent, true)) return false;
    }
    auto centroid = polygonCentroid(child);
    if (!centroid) return std::unexpected(centroid.error());
    return pointInPolygon(*centroid, parent, true);
}

} // namespace

Result<GeographyHierarchy> GeographyHierarchy::create(const std::vector<GeographyEntity>& entities) {
    // Insertion-ordered storage, mirroring the TypeScript Map.
    std::vector<GeographyEntity> inserted;
    std::unordered_map<std::string, std::size_t> by_id;
    for (const auto& source : entities) {
        if (isBlank(source.id)) return std::unexpected(fail("geography id must not be empty"));
        if (by_id.contains(source.id)) return std::unexpected(fail("duplicate geography id: " + source.id));
        by_id.emplace(source.id, inserted.size());
        inserted.push_back(source);
    }
    const auto roots = std::count_if(inserted.begin(), inserted.end(),
                                     [](const auto& entity) { return entity.kind == GeographyKind::region && !entity.parent_id; });
    if (roots != 1) return std::unexpected(fail("geography requires exactly one region root"));
    for (const auto& entity : inserted) {
        if (entity.kind == GeographyKind::region) {
            if (entity.parent_id) return std::unexpected(fail("region parent kind is invalid"));
            continue;
        }
        if (!entity.parent_id) return std::unexpected(fail("orphan geography: " + entity.id));
        const auto parent = by_id.find(*entity.parent_id);
        if (parent == by_id.end()) return std::unexpected(fail("orphan geography: " + entity.id));
        const auto& parent_entity = inserted[parent->second];
        if (parent_entity.kind != parentKind(entity.kind)) return std::unexpected(fail("invalid parent kind for " + entity.id));
        auto inside = childInsideParent(entity.boundary, parent_entity.boundary);
        if (!inside) return std::unexpected(inside.error());
        if (!*inside) return std::unexpected(fail("geography outside parent: " + entity.id));
    }
    for (const auto& entity : inserted) {
        std::unordered_set<std::string> seen;
        const GeographyEntity* current = &entity;
        while (current->parent_id) {
            if (seen.contains(current->id)) return std::unexpected(fail("geography cycle: " + entity.id));
            seen.insert(current->id);
            const auto next = by_id.find(*current->parent_id);
            if (next == by_id.end()) break;
            current = &inserted[next->second];
        }
    }
    // Sibling groups keyed by parent id in first-seen order, members in insertion order.
    std::vector<std::vector<std::size_t>> groups;
    std::unordered_map<std::string, std::size_t> group_of;
    for (std::size_t index = 0; index < inserted.size(); ++index) {
        const auto& parent_id = inserted[index].parent_id;
        if (!parent_id) continue;
        auto [slot, created] = group_of.try_emplace(*parent_id, groups.size());
        if (created) groups.emplace_back();
        groups[slot->second].push_back(index);
    }
    for (const auto& siblings : groups) {
        for (std::size_t i = 0; i < siblings.size(); ++i) {
            for (std::size_t j = i + 1; j < siblings.size(); ++j) {
                const auto& first = inserted[siblings[i]];
                const auto& second = inserted[siblings[j]];
                auto overlap = materiallyOverlap(first.boundary, second.boundary);
                if (!overlap) return std::unexpected(overlap.error());
                if (*overlap) return std::unexpected(fail("sibling overlap: " + first.id + " / " + second.id));
            }
        }
    }
    std::stable_sort(inserted.begin(), inserted.end(), [](const auto& a, const auto& b) {
        const int order = ordinalCompare(a.sort_key, b.sort_key);
        return (order != 0 ? order : ordinalCompare(a.id, b.id)) < 0;
    });
    GeographyHierarchy hierarchy;
    hierarchy.ordered_ = std::move(inserted);
    for (std::size_t index = 0; index < hierarchy.ordered_.size(); ++index) hierarchy.index_.emplace(hierarchy.ordered_[index].id, index);
    return hierarchy;
}

const GeographyEntity* GeographyHierarchy::get(std::string_view id) const {
    const auto found = index_.find(std::string(id));
    return found == index_.end() ? nullptr : &ordered_[found->second];
}

std::vector<GeographyEntity> GeographyHierarchy::list(std::optional<GeographyKind> kind) const {
    std::vector<GeographyEntity> output;
    for (const auto& entity : ordered_) {
        if (!kind || entity.kind == *kind) output.push_back(entity);
    }
    return output;
}

std::vector<GeographyEntity> GeographyHierarchy::childrenOf(std::string_view id) const {
    std::vector<GeographyEntity> output;
    for (const auto& entity : ordered_) {
        if (entity.parent_id && *entity.parent_id == id) output.push_back(entity);
    }
    return output;
}

const GeographyEntity* GeographyHierarchy::parentOf(std::string_view id) const {
    const auto* entity = get(id);
    if (entity == nullptr || !entity->parent_id) return nullptr;
    return get(*entity->parent_id);
}

const GeographyEntity* GeographyHierarchy::entityAt(const Point2& point, std::optional<GeographyKind> kind) const {
    // TS sorts matches by depth (deepest first) then id and takes the first;
    // ids are unique so the minimum under that order is the same entity.
    const GeographyEntity* best = nullptr;
    for (const auto& entity : ordered_) {
        if (kind && entity.kind != *kind) continue;
        if (!pointInPolygon(point, entity.boundary, true)) continue;
        const int deeper = geographyDepth(entity.kind) - (best == nullptr ? -1 : geographyDepth(best->kind));
        if (deeper > 0 || (deeper == 0 && ordinalCompare(entity.id, best->id) < 0)) best = &entity;
    }
    return best;
}

GeographySnapshot GeographyHierarchy::snapshot() const { return {ordered_}; }

} // namespace civic::world
