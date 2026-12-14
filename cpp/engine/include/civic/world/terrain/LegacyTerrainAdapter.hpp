#pragma once

#include <cstdint>
#include <vector>

#include <civic/core/Error.hpp>
#include <civic/world/hydrology/HydrologyModel.hpp>
#include <civic/world/terrain/TerrainField.hpp>
#include <civic/world/terrain/TerrainGrid.hpp>

namespace civic::world {

// Native counterpart of src/world/terrain/LegacyTerrainAdapter.ts (W003).

struct LegacyTerrainSnapshot final {
    std::int64_t width{};
    std::int64_t height{};
    std::vector<TerrainCell> cells;
};

[[nodiscard]] LegacyTerrainSnapshot snapshotLegacyTerrain(const TerrainGrid& terrain);
[[nodiscard]] Result<TerrainGrid> materializeLegacyTerrain(const LegacyTerrainSnapshot& snapshot);
[[nodiscard]] Result<TerrainField> physicalTerrainFromLegacy(const LegacyTerrainSnapshot& snapshot);
[[nodiscard]] Result<TerrainGrid> generatedLegacyTerrain(const TerrainField& terrain, const HydrologyModel& hydrology);

} // namespace civic::world
