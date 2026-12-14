#include <civic/world/hydrology/WatershedModel.hpp>

#include <algorithm>
#include <map>
#include <set>
#include <string>

#include <civic/jsmath/JsMath.hpp>
#include <civic/jsmath/JsString.hpp>

namespace civic::world {
namespace {

// index.toString().padStart(width, '0')
std::string ordinal(std::int64_t index, std::size_t width = 4) {
    std::string text = std::to_string(index);
    if (text.size() < width) text.insert(0, width - text.size(), '0');
    return text;
}

} // namespace

std::vector<double> computeAccumulation(const DrainageGraph& graph) {
    const auto& receiver = graph.snapshotReceivers();
    std::vector<double> accumulation(receiver.size(), 1.0);
    for (const auto index : graph.topologicalOrder()) {
        if (const auto& target = receiver[static_cast<std::size_t>(index)]) {
            accumulation[static_cast<std::size_t>(*target)] += accumulation[static_cast<std::size_t>(index)];
        }
    }
    return accumulation;
}

WatershedComputation buildWatersheds(const DrainageGraph& graph, double meters_per_cell) {
    const auto& receiver = graph.snapshotReceivers();
    const auto count = receiver.size();
    auto accumulation = computeAccumulation(graph);
    std::vector<std::int64_t> outlet_by_index(count, -1);

    const auto resolve_outlet = [&](std::int64_t start) {
        if (outlet_by_index[static_cast<std::size_t>(start)] >= 0) return outlet_by_index[static_cast<std::size_t>(start)];
        std::vector<std::int64_t> path;
        std::int64_t current = start;
        while (outlet_by_index[static_cast<std::size_t>(current)] < 0) {
            path.push_back(current);
            const auto& target = receiver[static_cast<std::size_t>(current)];
            if (!target) {
                outlet_by_index[static_cast<std::size_t>(current)] = current;
                break;
            }
            current = *target;
        }
        const auto outlet = outlet_by_index[static_cast<std::size_t>(current)];
        for (const auto index : path) outlet_by_index[static_cast<std::size_t>(index)] = outlet;
        return outlet;
    };

    std::set<std::int64_t> outlet_set;
    for (std::size_t index = 0; index < count; ++index) outlet_set.insert(resolve_outlet(static_cast<std::int64_t>(index)));
    const std::vector<std::int64_t> outlets(outlet_set.begin(), outlet_set.end());
    std::map<std::int64_t, WatershedId> id_by_outlet;
    for (std::size_t index = 0; index < outlets.size(); ++index) id_by_outlet[outlets[index]] = "watershed:" + ordinal(static_cast<std::int64_t>(index));
    std::vector<WatershedId> watershed_ids;
    watershed_ids.reserve(count);
    for (std::size_t index = 0; index < count; ++index) watershed_ids.push_back(id_by_outlet.at(outlet_by_index[index]));

    const double channel_threshold = js::max(12, js::floor(static_cast<double>(count) * 0.015));
    const double cell_area_m2 = meters_per_cell * meters_per_cell;
    std::vector<ChannelSegment> channels;
    for (std::size_t index = 0; index < count; ++index) {
        const auto& target = receiver[index];
        if (!target || accumulation[index] < channel_threshold) continue;
        channels.push_back({
            "channel:" + ordinal(static_cast<std::int64_t>(index), 6),
            static_cast<std::int64_t>(index),
            *target,
            accumulation[index],
            js::roundFixed(cell_area_m2 * 0.02 * js::sqrt(accumulation[index]), 6),
        });
    }
    // Already in fromIndex order; the TypeScript sort is a stable no-op.

    std::vector<WatershedRecord> watersheds;
    watersheds.reserve(outlets.size());
    for (const auto outlet : outlets) {
        const auto& id = id_by_outlet.at(outlet);
        std::int64_t member_count = 0;
        for (const auto& item : watershed_ids) if (item == id) ++member_count;
        std::vector<const ChannelSegment*> candidates;
        for (const auto& channel : channels) if (watershed_ids[static_cast<std::size_t>(channel.from_index)] == id) candidates.push_back(&channel);
        std::stable_sort(candidates.begin(), candidates.end(), [](const ChannelSegment* a, const ChannelSegment* b) {
            if (b->accumulation != a->accumulation) return b->accumulation < a->accumulation;
            return js::localeCompare(a->id, b->id) < 0;
        });
        watersheds.push_back({id, outlet, member_count, accumulation[static_cast<std::size_t>(outlet)],
                              candidates.empty() ? std::nullopt : std::optional<std::string>(candidates.front()->id)});
    }
    return {std::move(accumulation), std::move(watershed_ids), std::move(watersheds), std::move(channels)};
}

} // namespace civic::world
