#pragma once

#include <cstdint>
#include <map>
#include <optional>
#include <span>
#include <string>
#include <utility>
#include <vector>

#include <civic/core/Error.hpp>
#include <civic/world/geography/GeographyTypes.hpp>
#include <civic/world/geometry/GeometryTypes.hpp>
#include <civic/world/hydrology/HydrologyTypes.hpp>

namespace civic::world {

// Native counterpart of src/world/geometry/GeometryIndex.ts (W001).

struct IndexedPoint final {
    std::string id;
    Point2 point;
    std::string category;
};

class GeometryIndex final {
public:
    [[nodiscard]] static Result<GeometryIndex> create(const BoundingBox2& world_bounds);

    // On error the index is left in the same partially rebuilt state as the
    // TypeScript implementation after it throws.
    [[nodiscard]] Result<void> rebuild(std::span<const GeographyEntity> entities, std::span<const ChannelSegment> channels,
                                       std::span<const IndexedPoint> points = {});
    [[nodiscard]] std::vector<GeographyEntity> entitiesAt(const Point2& point, std::optional<GeographyKind> kind = std::nullopt) const;
    [[nodiscard]] Result<std::vector<GeographyEntity>> queryBounds(const BoundingBox2& bounds, std::optional<GeographyKind> kind = std::nullopt) const;
    [[nodiscard]] Result<std::vector<IndexedPoint>> nearbyPoints(const Point2& point, double radius,
                                                                 const std::optional<std::string>& category = std::nullopt) const;
    [[nodiscard]] Result<std::vector<std::string>> channelIdsNear(const Point2& point, double radius) const;

    [[nodiscard]] double bucketSize() const noexcept { return bucket_size_; }

private:
    explicit GeometryIndex(const BoundingBox2& world_bounds) noexcept;
    using BucketKey = std::pair<double, double>;
    [[nodiscard]] double bucketX(double x) const noexcept;
    [[nodiscard]] double bucketY(double y) const noexcept;
    [[nodiscard]] const std::vector<std::string>* bucket(double bx, double by) const;
    [[nodiscard]] const GeographyEntity& entity(const std::string& id) const;

    BoundingBox2 world_bounds_;
    double bucket_size_{4.0};
    std::map<std::string, GeographyEntity> entity_by_id_;
    std::map<BucketKey, std::vector<std::string>> entity_buckets_;
    std::vector<IndexedPoint> points_;
    std::vector<ChannelSegment> channels_;
    double grid_width_{1.0};
    double grid_height_{1.0};
};

} // namespace civic::world
