#pragma once

#include <array>
#include <cstdint>
#include <optional>
#include <string>
#include <string_view>
#include <vector>

namespace civic::world {

// Native counterpart of src/world/terrain/TerrainTypes.ts (W002).

enum class SoilClass : unsigned char { rock, gravel, sand, loam, clay, alluvium, peat, fill_disturbed };
enum class VegetationClass : unsigned char { none, grass, forest, scrub, wetland };
enum class SurfaceWaterClass : unsigned char { none, lake, river, coast };

inline constexpr std::array<std::string_view, 8> soil_class_names{"rock", "gravel", "sand", "loam", "clay", "alluvium", "peat", "fill_disturbed"};
inline constexpr std::array<std::string_view, 5> vegetation_class_names{"none", "grass", "forest", "scrub", "wetland"};
inline constexpr std::array<std::string_view, 4> surface_water_class_names{"none", "lake", "river", "coast"};

[[nodiscard]] constexpr std::string_view toString(SoilClass value) noexcept { return soil_class_names[static_cast<std::size_t>(value)]; }
[[nodiscard]] constexpr std::string_view toString(VegetationClass value) noexcept { return vegetation_class_names[static_cast<std::size_t>(value)]; }
[[nodiscard]] constexpr std::string_view toString(SurfaceWaterClass value) noexcept { return surface_water_class_names[static_cast<std::size_t>(value)]; }

template <class Enum, std::size_t N>
[[nodiscard]] constexpr std::optional<Enum> parseEnumName(const std::array<std::string_view, N>& names, std::string_view text) noexcept {
    for (std::size_t index = 0; index < N; ++index) if (names[index] == text) return static_cast<Enum>(index);
    return std::nullopt;
}
[[nodiscard]] constexpr std::optional<SoilClass> parseSoilClass(std::string_view text) noexcept { return parseEnumName<SoilClass>(soil_class_names, text); }
[[nodiscard]] constexpr std::optional<VegetationClass> parseVegetationClass(std::string_view text) noexcept {
    return parseEnumName<VegetationClass>(vegetation_class_names, text);
}
[[nodiscard]] constexpr std::optional<SurfaceWaterClass> parseSurfaceWaterClass(std::string_view text) noexcept {
    return parseEnumName<SurfaceWaterClass>(surface_water_class_names, text);
}

using WatershedIdText = std::string;

struct TerrainPhysicalSample final {
    double elevation_meters{};
    double slope{};
    double aspect_radians{};
    SoilClass soil_class{SoilClass::loam};
    double soil_depth_meters{};
    double bearing_capacity_kpa{};
    double bedrock_depth_meters{};
    double groundwater_depth_meters{};
    VegetationClass vegetation_class{VegetationClass::none};
    double contamination_index{};
    double land_preparation_multiplier{};
    SurfaceWaterClass surface_water{SurfaceWaterClass::none};
    bool buildable{};
    friend bool operator==(const TerrainPhysicalSample&, const TerrainPhysicalSample&) = default;
};

struct TerrainSample final {
    TerrainPhysicalSample physical;
    double conditioned_elevation_meters{};
    WatershedIdText watershed_id;
    double flow_accumulation{};
    double flood_susceptibility{};
};

struct TerrainFieldSnapshot final {
    std::int64_t width{};
    std::int64_t height{};
    double meters_per_cell{};
    std::vector<TerrainPhysicalSample> samples;
};

} // namespace civic::world
