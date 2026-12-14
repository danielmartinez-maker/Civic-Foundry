#pragma once

#include <array>

#include <civic/core/Error.hpp>
#include <civic/world/terrain/TerrainTypes.hpp>

namespace civic::world {

// Native counterpart of src/world/terrain/SoilModel.ts (W002).

struct SoilEngineeringProperties final {
    double infiltration_mm_per_hour{};
    double bearing_capacity_kpa{};
    double erodibility{};
    double preparation_base{};
};

// Indexed by SoilClass.
inline constexpr std::array<SoilEngineeringProperties, 8> soil_properties{{
    {4, 600, 0.10, 1.05},   // rock
    {35, 300, 0.20, 0.90},  // gravel
    {28, 180, 0.45, 1.00},  // sand
    {18, 160, 0.35, 1.00},  // loam
    {5, 120, 0.25, 1.18},   // clay
    {12, 90, 0.55, 1.28},   // alluvium
    {8, 35, 0.30, 1.70},    // peat
    {10, 80, 0.50, 1.35},   // fill_disturbed
}};

[[nodiscard]] constexpr const SoilEngineeringProperties& soilProperties(SoilClass soil) noexcept {
    return soil_properties[static_cast<std::size_t>(soil)];
}

struct LandPreparationInputs final {
    double slope{};
    SoilClass soil_class{SoilClass::loam};
    double bedrock_depth_meters{};
    double groundwater_depth_meters{};
    double contamination_index{};
    double flood_susceptibility{};
};

[[nodiscard]] Result<double> calculateLandPreparationMultiplier(const LandPreparationInputs& input);

} // namespace civic::world
