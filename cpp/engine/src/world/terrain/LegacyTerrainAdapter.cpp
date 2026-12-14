#include <civic/world/terrain/LegacyTerrainAdapter.hpp>

#include <limits>

#include <civic/jsmath/JsMath.hpp>

namespace civic::world {

LegacyTerrainSnapshot snapshotLegacyTerrain(const TerrainGrid& terrain) { return {terrain.width(), terrain.height(), terrain.snapshot()}; }

Result<TerrainGrid> materializeLegacyTerrain(const LegacyTerrainSnapshot& snapshot) {
    return TerrainGrid::fromCells(snapshot.width, snapshot.height, snapshot.cells);
}

Result<TerrainField> physicalTerrainFromLegacy(const LegacyTerrainSnapshot& snapshot) {
    std::vector<TerrainPhysicalSample> samples;
    samples.reserve(snapshot.cells.size());
    for (const auto& cell : snapshot.cells) {
        samples.push_back({
            .elevation_meters = cell.elevation * 100,
            .slope = 0,
            .aspect_radians = 0,
            .soil_class = SoilClass::loam,
            .soil_depth_meters = 2,
            .bearing_capacity_kpa = 160,
            .bedrock_depth_meters = 8,
            .groundwater_depth_meters = 5,
            .vegetation_class = cell.biome == TerrainBiome::forest ? VegetationClass::forest : VegetationClass::grass,
            .contamination_index = 0,
            .land_preparation_multiplier = 1,
            .surface_water = cell.water ? SurfaceWaterClass::lake : SurfaceWaterClass::none,
            .buildable = cell.buildable,
        });
    }
    return TerrainField::fromSamples(snapshot.width, snapshot.height, 30, std::move(samples));
}

Result<TerrainGrid> generatedLegacyTerrain(const TerrainField& terrain, const HydrologyModel& hydrology) {
    if (terrain.width() != hydrology.width() || terrain.height() != hydrology.height()) {
        return std::unexpected(make_error(ErrorCode::invalid_argument, "generated legacy terrain dimensions do not match hydrology"));
    }
    const auto physical = terrain.snapshotAuthoritative().samples;
    double min = std::numeric_limits<double>::infinity();
    double max = -std::numeric_limits<double>::infinity();
    for (const auto& sample : physical) {
        min = js::min(min, sample.elevation_meters);
        max = js::max(max, sample.elevation_meters);
    }
    const double range = js::max(1e-9, max - min);
    std::vector<TerrainCell> cells;
    cells.reserve(physical.size());
    for (const auto& sample : physical) {
        const bool water = sample.surface_water != SurfaceWaterClass::none;
        TerrainBiome biome = TerrainBiome::grass;
        if (water) biome = TerrainBiome::water;
        else if (!sample.buildable && sample.soil_class == SoilClass::rock) biome = TerrainBiome::rock;
        else if (sample.vegetation_class == VegetationClass::forest) biome = TerrainBiome::forest;
        cells.push_back({js::roundFixed((sample.elevation_meters - min) / range, 6), water, sample.buildable, biome});
    }
    return TerrainGrid::fromCells(terrain.width(), terrain.height(), std::move(cells));
}

} // namespace civic::world
