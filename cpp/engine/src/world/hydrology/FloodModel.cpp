#include <civic/world/hydrology/FloodModel.hpp>

#include <cmath>
#include <map>
#include <string>

#include <civic/core/Utf16Ordinal.hpp>
#include <civic/jsmath/JsMath.hpp>
#include <civic/world/hydrology/DrainageGraph.hpp>
#include <civic/world/terrain/SoilModel.hpp>

namespace civic::world {
namespace {

Error invalid(std::string message) { return make_error(ErrorCode::invalid_argument, std::move(message)); }

double clamp01(double value) noexcept { return js::max(0, js::min(1, value)); }

// event.id.trim().length === 0 with ECMAScript whitespace semantics.
bool isBlank(std::string_view text) noexcept {
    std::size_t offset = 0;
    std::uint32_t code_point = 0;
    while (offset < text.size()) {
        if (!utf16_detail::nextCodePoint(text, offset, code_point)) return false;
        if (!utf16_detail::isEcmaTrimCodePoint(code_point)) return false;
    }
    return true;
}

Result<void> validateEvent(const DesignStormEvent& event) {
    if (isBlank(event.id)) return std::unexpected(invalid("flood event id must not be empty"));
    if (!std::isfinite(event.rainfall_mm) || event.rainfall_mm < 0) return std::unexpected(invalid("rainfallMm must be finite and non-negative"));
    if (!std::isfinite(event.duration_hours) || event.duration_hours < 0) return std::unexpected(invalid("durationHours must be finite and non-negative"));
    if (event.saturation_factor && (!std::isfinite(*event.saturation_factor) || *event.saturation_factor < 0 || *event.saturation_factor > 1)) {
        return std::unexpected(invalid("saturationFactor must be within [0, 1]"));
    }
    return {};
}

} // namespace

Result<FloodResult> FloodModel::run(const DesignStormEvent& event, const TerrainField& terrain, const HydrologyModel& hydrology,
                                    const FloodExternalSurface* external_surface) const {
    if (auto valid = validateEvent(event); !valid) return std::unexpected(valid.error());
    if (terrain.width() != hydrology.width() || terrain.height() != hydrology.height()) {
        return std::unexpected(invalid("flood terrain/hydrology dimensions do not match"));
    }
    const auto count = static_cast<std::size_t>(terrain.width() * terrain.height());
    const double cell_area = terrain.metersPerCell() * terrain.metersPerCell();
    const double rainfall_per_cell = event.rainfall_mm / 1000 * cell_area;
    const double rainfall_volume = rainfall_per_cell * static_cast<double>(count);
    FloodResult result;
    result.event_id = event.id;
    if (rainfall_volume == 0) {
        result.depth_meters.assign(count, 0.0);
        return result;
    }

    const auto& snapshot = hydrology.snapshotAuthoritative();
    std::vector<double> incoming(count, 0.0);
    std::vector<double> local_runoff(count, 0.0);
    double infiltration_volume = 0;
    const double saturation = event.saturation_factor.value_or(1);
    for (std::int64_t y = 0; y < terrain.height(); ++y) {
        for (std::int64_t x = 0; x < terrain.width(); ++x) {
            const auto index = static_cast<std::size_t>(y * terrain.width() + x);
            const auto& physical = terrain.at(x, y);
            double impervious = 0;
            if (external_surface != nullptr) {
                impervious = external_surface->imperviousFractionAt(x, y);
                if (!std::isfinite(impervious)) return std::unexpected(invalid("impervious surface fraction must be finite"));
                impervious = clamp01(impervious);
            }
            const double capacity_mm = soilProperties(physical.soil_class).infiltration_mm_per_hour * event.duration_hours * saturation * (1 - impervious);
            const double infiltration_mm = js::min(event.rainfall_mm, js::max(0, capacity_mm));
            const double infiltration = infiltration_mm / 1000 * cell_area;
            infiltration_volume += infiltration;
            local_runoff[index] = js::max(0, rainfall_per_cell - infiltration);
        }
    }

    std::map<std::int64_t, double> channel_capacity;
    for (const auto& channel : snapshot.channels) channel_capacity[channel.from_index] = channel.capacity_volume_m3;
    std::vector<double> depth(count, 0.0);
    double retained = 0;
    double overbank = 0;
    double exported = 0;
    const auto order = receiverTopologicalOrder(snapshot.receiver);
    if (order.size() != count) return std::unexpected(make_error(ErrorCode::invariant_failure, "hydrology receiver cycle during flood routing"));
    for (const auto signed_index : order) {
        const auto index = static_cast<std::size_t>(signed_index);
        const double volume = local_runoff[index] + incoming[index];
        if (volume <= 0) continue;
        const std::int64_t x = signed_index % terrain.width();
        const std::int64_t y = signed_index / terrain.width();
        if (terrain.at(x, y).surface_water != SurfaceWaterClass::none) {
            retained += volume;
            continue;
        }
        if (const auto capacity = channel_capacity.find(signed_index); capacity != channel_capacity.end()) {
            const double kept = js::min(volume, capacity->second);
            retained += kept;
            const double overflow = js::max(0, volume - kept);
            if (overflow > 0) {
                overbank += overflow;
                depth[index] = overflow / cell_area;
            }
            continue;
        }
        const auto& receiver = snapshot.receiver[index];
        if (!receiver) exported += volume;
        else incoming[static_cast<std::size_t>(*receiver)] += volume;
    }
    const double accounted = infiltration_volume + retained + overbank + exported;
    result.depth_meters = std::move(depth);
    result.rainfall_volume = rainfall_volume;
    result.infiltration_volume = infiltration_volume;
    result.retained_channel_surface_volume = retained;
    result.overbank_flood_volume = overbank;
    result.exported_volume = exported;
    result.balance_error = rainfall_volume - accounted;
    return result;
}

} // namespace civic::world
