#include <civic/world/hydrology/HydrologyModel.hpp>

#include <algorithm>
#include <cmath>
#include <limits>
#include <string>

#include <civic/jsmath/JsMath.hpp>
#include <civic/world/hydrology/DrainageGraph.hpp>
#include <civic/world/hydrology/WatershedModel.hpp>

namespace civic::world {
namespace {

double clamp01(double value) noexcept { return js::max(0, js::min(1, value)); }

double channelDistanceFactor(std::int64_t index, std::int64_t width, const std::vector<ChannelSegment>& channels) noexcept {
    if (channels.empty()) return 0;
    const std::int64_t x = index % width;
    const std::int64_t y = index / width;
    std::int64_t best = std::numeric_limits<std::int64_t>::max();
    for (const auto& channel : channels) {
        for (const auto target : {channel.from_index, channel.to_index}) {
            const std::int64_t tx = target % width;
            const std::int64_t ty = target / width;
            const std::int64_t dx = x > tx ? x - tx : tx - x;
            const std::int64_t dy = y > ty ? y - ty : ty - y;
            best = std::min(best, std::max(dx, dy));
        }
    }
    return best <= 0 ? 1 : best == 1 ? 0.65 : best == 2 ? 0.3 : 0;
}

Error invalid(std::string message) { return make_error(ErrorCode::invalid_argument, std::move(message)); }

bool validArray(const std::vector<double>& values, std::size_t count) {
    if (values.size() != count) return false;
    for (const double value : values) if (!std::isfinite(value)) return false;
    return true;
}

} // namespace

Result<HydrologyModel> HydrologyModel::build(const TerrainField& terrain, std::span<const double> conditioned_elevation) {
    const auto count = static_cast<std::size_t>(terrain.width() * terrain.height());
    if (conditioned_elevation.size() != count) return std::unexpected(invalid("hydrology elevation dimensions do not match terrain"));
    for (const double value : conditioned_elevation) if (!std::isfinite(value)) return std::unexpected(invalid("conditioned elevation must be finite"));
    std::vector<std::uint8_t> water(count, 0);
    for (std::int64_t y = 0; y < terrain.height(); ++y) {
        for (std::int64_t x = 0; x < terrain.width(); ++x) {
            if (terrain.at(x, y).surface_water != SurfaceWaterClass::none) water[static_cast<std::size_t>(y * terrain.width() + x)] = 1;
        }
    }
    auto graph = DrainageGraph::build(terrain.width(), terrain.height(), conditioned_elevation, water);
    if (!graph) return std::unexpected(graph.error());
    auto computed = buildWatersheds(*graph, terrain.metersPerCell());
    double min_elevation = std::numeric_limits<double>::infinity();
    double max_elevation = -std::numeric_limits<double>::infinity();
    for (const double value : conditioned_elevation) {
        min_elevation = js::min(min_elevation, value);
        max_elevation = js::max(max_elevation, value);
    }
    const double range = js::max(1e-9, max_elevation - min_elevation);
    double max_accumulation = 1;
    for (const double value : computed.flow_accumulation) max_accumulation = js::max(max_accumulation, value);
    std::vector<double> susceptibility;
    susceptibility.reserve(count);
    for (std::size_t index = 0; index < count; ++index) {
        const double accumulation_factor = js::log1p(computed.flow_accumulation[index]) / js::log1p(max_accumulation);
        const double lowland_factor = 1 - (conditioned_elevation[index] - min_elevation) / range;
        const double channel_factor = channelDistanceFactor(static_cast<std::int64_t>(index), terrain.width(), computed.channels);
        susceptibility.push_back(js::roundFixed(clamp01(accumulation_factor * 0.52 + lowland_factor * 0.30 + channel_factor * 0.18), 6));
    }
    HydrologySnapshot snapshot;
    snapshot.width = terrain.width();
    snapshot.height = terrain.height();
    snapshot.conditioned_elevation_meters.assign(conditioned_elevation.begin(), conditioned_elevation.end());
    snapshot.receiver = graph->snapshotReceivers();
    snapshot.watersheds = std::move(computed.watersheds);
    snapshot.channels = std::move(computed.channels);
    snapshot.flow_accumulation = std::move(computed.flow_accumulation);
    snapshot.watershed_ids = std::move(computed.watershed_ids);
    snapshot.flood_susceptibility = std::move(susceptibility);
    return HydrologyModel(std::move(snapshot));
}

Result<HydrologySample> HydrologyModel::sampleAt(std::int64_t x, std::int64_t y) const {
    if (x < 0 || y < 0 || x >= snapshot_.width || y >= snapshot_.height) {
        return std::unexpected(invalid("hydrology coordinate out of bounds: " + std::to_string(x) + "," + std::to_string(y)));
    }
    const auto index = static_cast<std::size_t>(y * snapshot_.width + x);
    return HydrologySample{snapshot_.conditioned_elevation_meters[index], snapshot_.watershed_ids[index], snapshot_.flow_accumulation[index],
                           snapshot_.flood_susceptibility[index]};
}

Result<HydrologyModel> HydrologyModel::restore(HydrologySnapshot snapshot) {
    if (snapshot.width <= 0 || snapshot.height <= 0) return std::unexpected(invalid("invalid hydrology dimensions"));
    const auto count = static_cast<std::size_t>(snapshot.width * snapshot.height);
    if (!validArray(snapshot.conditioned_elevation_meters, count)) return std::unexpected(invalid("invalid hydrology conditioned elevation"));
    if (!validArray(snapshot.flow_accumulation, count)) return std::unexpected(invalid("invalid hydrology flow accumulation"));
    if (!validArray(snapshot.flood_susceptibility, count)) return std::unexpected(invalid("invalid hydrology flood susceptibility"));
    if (snapshot.receiver.size() != count || snapshot.watershed_ids.size() != count) return std::unexpected(invalid("invalid hydrology cell arrays"));
    for (const auto& receiver : snapshot.receiver) {
        if (receiver && (*receiver < 0 || *receiver >= static_cast<std::int64_t>(count))) return std::unexpected(invalid("invalid hydrology receiver"));
    }
    for (const double value : snapshot.flood_susceptibility) if (value < 0 || value > 1) return std::unexpected(invalid("invalid flood susceptibility"));
    return HydrologyModel(std::move(snapshot));
}

} // namespace civic::world
