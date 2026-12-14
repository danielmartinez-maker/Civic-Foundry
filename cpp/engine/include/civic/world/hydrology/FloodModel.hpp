#pragma once

#include <civic/core/Error.hpp>
#include <civic/world/hydrology/HydrologyModel.hpp>
#include <civic/world/hydrology/HydrologyTypes.hpp>
#include <civic/world/terrain/TerrainField.hpp>

namespace civic::world {

// Native counterpart of src/world/hydrology/FloodModel.ts (W003): design-storm
// infiltration and runoff routing with channel retention and overbank depth.
class FloodModel final {
public:
    [[nodiscard]] Result<FloodResult> run(const DesignStormEvent& event, const TerrainField& terrain, const HydrologyModel& hydrology,
                                          const FloodExternalSurface* external_surface = nullptr) const;
};

} // namespace civic::world
