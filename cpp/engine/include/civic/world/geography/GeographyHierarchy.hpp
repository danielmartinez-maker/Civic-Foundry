#pragma once

#include <optional>
#include <string>
#include <string_view>
#include <unordered_map>
#include <vector>

#include <civic/core/Error.hpp>
#include <civic/world/geography/GeographyTypes.hpp>

namespace civic::world {

// Native counterpart of src/world/geography/GeographyHierarchy.ts (W004).
//
// `create` performs the TypeScript constructor's validation in the same order
// (insertion order of the input), so the first reported error matches. Query
// results are returned by value; pointers stay valid for the hierarchy's life.
class GeographyHierarchy final {
public:
    [[nodiscard]] static Result<GeographyHierarchy> create(const std::vector<GeographyEntity>& entities);
    [[nodiscard]] static Result<GeographyHierarchy> restore(const GeographySnapshot& snapshot) { return create(snapshot.entities); }

    [[nodiscard]] const GeographyEntity* get(std::string_view id) const;
    [[nodiscard]] std::vector<GeographyEntity> list(std::optional<GeographyKind> kind = std::nullopt) const;
    [[nodiscard]] std::vector<GeographyEntity> childrenOf(std::string_view id) const;
    [[nodiscard]] const GeographyEntity* parentOf(std::string_view id) const;
    [[nodiscard]] const GeographyEntity* entityAt(const Point2& point, std::optional<GeographyKind> kind = std::nullopt) const;
    [[nodiscard]] GeographySnapshot snapshot() const;

private:
    GeographyHierarchy() = default;
    // Entities in canonical order (sortKey, then id; UTF-16 code-unit order).
    std::vector<GeographyEntity> ordered_;
    std::unordered_map<std::string, std::size_t> index_;
};

} // namespace civic::world
