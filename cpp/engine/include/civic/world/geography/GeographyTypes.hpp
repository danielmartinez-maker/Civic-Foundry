#pragma once

#include <array>
#include <optional>
#include <string>
#include <string_view>
#include <vector>

#include <civic/world/geometry/GeometryTypes.hpp>

namespace civic::world {

// Native counterpart of src/world/geography/GeographyTypes.ts (W001).

enum class GeographyKind : unsigned char { region, municipality, district, neighborhood, block };

inline constexpr std::array<std::string_view, 5> geography_kind_names{"region", "municipality", "district", "neighborhood", "block"};

[[nodiscard]] constexpr std::string_view toString(GeographyKind kind) noexcept {
    return geography_kind_names[static_cast<std::size_t>(kind)];
}
[[nodiscard]] constexpr std::optional<GeographyKind> parseGeographyKind(std::string_view text) noexcept {
    for (std::size_t index = 0; index < geography_kind_names.size(); ++index) {
        if (geography_kind_names[index] == text) return static_cast<GeographyKind>(index);
    }
    return std::nullopt;
}
// Nesting depth: region 0 ... block 4.
[[nodiscard]] constexpr int geographyDepth(GeographyKind kind) noexcept { return static_cast<int>(kind); }

struct GeographyEntity final {
    std::string id;
    GeographyKind kind{GeographyKind::region};
    std::optional<std::string> parent_id;
    Polygon2 boundary;
    std::optional<std::string> name;
    std::string sort_key;
};

struct GeographySnapshot final {
    std::vector<GeographyEntity> entities;
};

} // namespace civic::world
