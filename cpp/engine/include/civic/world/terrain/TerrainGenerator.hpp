#pragma once

#include <civic/core/Error.hpp>
#include <civic/core/SeededRandom.hpp>
#include <civic/world/generation/WorldGenerationConfig.hpp>
#include <civic/world/terrain/TerrainField.hpp>

namespace civic::world {

// Native counterpart of src/world/terrain/TerrainGenerator.ts (W002).
struct TerrainGenerationStreams final {
    SeededRandom& topography;
    SeededRandom& soils;
    SeededRandom& groundwater;
    SeededRandom& vegetation;
};

[[nodiscard]] Result<TerrainField> generatePhysicalTerrain(const WorldGenerationConfig& config, const TerrainGenerationStreams& streams);

} // namespace civic::world
