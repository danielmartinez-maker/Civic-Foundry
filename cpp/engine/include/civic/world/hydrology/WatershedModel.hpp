#pragma once

#include <vector>

#include <civic/world/hydrology/DrainageGraph.hpp>
#include <civic/world/hydrology/HydrologyTypes.hpp>

namespace civic::world {

// Native counterpart of src/world/hydrology/WatershedModel.ts (W003).
struct WatershedComputation final {
    std::vector<double> flow_accumulation;
    std::vector<WatershedId> watershed_ids;
    std::vector<WatershedRecord> watersheds;
    std::vector<ChannelSegment> channels;
};

[[nodiscard]] std::vector<double> computeAccumulation(const DrainageGraph& graph);
[[nodiscard]] WatershedComputation buildWatersheds(const DrainageGraph& graph, double meters_per_cell);

} // namespace civic::world
