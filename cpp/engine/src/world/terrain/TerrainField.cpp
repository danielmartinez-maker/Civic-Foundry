#include <civic/world/terrain/TerrainField.hpp>

#include <cmath>
#include <string>
#include <utility>

#include <civic/jsmath/JsMath.hpp>

namespace civic::world {
namespace {

Error invalid(std::string message) { return make_error(ErrorCode::invalid_argument, std::move(message)); }

Result<void> normalizeSample(TerrainPhysicalSample& sample) {
    const std::pair<const char*, double> numeric[] = {
        {"elevationMeters", sample.elevation_meters},
        {"slope", sample.slope},
        {"aspectRadians", sample.aspect_radians},
        {"soilDepthMeters", sample.soil_depth_meters},
        {"bearingCapacityKpa", sample.bearing_capacity_kpa},
        {"bedrockDepthMeters", sample.bedrock_depth_meters},
        {"groundwaterDepthMeters", sample.groundwater_depth_meters},
        {"contaminationIndex", sample.contamination_index},
        {"landPreparationMultiplier", sample.land_preparation_multiplier},
    };
    for (const auto& [name, value] : numeric) {
        if (!std::isfinite(value)) return std::unexpected(invalid(std::string(name) + " must be finite"));
    }
    if (sample.slope < 0 || sample.soil_depth_meters < 0 || sample.bearing_capacity_kpa <= 0 || sample.bedrock_depth_meters < 0 || sample.groundwater_depth_meters < 0) {
        return std::unexpected(invalid("invalid terrain physical value"));
    }
    if (sample.contamination_index < 0 || sample.contamination_index > 1) return std::unexpected(invalid("contaminationIndex must be within [0, 1]"));
    if (sample.land_preparation_multiplier <= 0) return std::unexpected(invalid("landPreparationMultiplier must be positive"));
    sample.buildable = sample.buildable && sample.surface_water == SurfaceWaterClass::none && sample.slope <= TerrainField::max_buildable_slope;
    return {};
}

std::string coordinateError(std::int64_t x, std::int64_t y) {
    return "terrain coordinate out of bounds: " + std::to_string(x) + "," + std::to_string(y);
}

} // namespace

Result<TerrainField> TerrainField::fromSamples(std::int64_t width, std::int64_t height, double meters_per_cell, std::vector<TerrainPhysicalSample> samples) {
    if (width <= 0 || height <= 0) return std::unexpected(invalid("invalid terrain dimensions"));
    if (!std::isfinite(meters_per_cell) || meters_per_cell <= 0) return std::unexpected(invalid("metersPerCell must be positive and finite"));
    if (static_cast<std::int64_t>(samples.size()) != width * height) return std::unexpected(invalid("terrain sample count does not match dimensions"));
    for (auto& sample : samples) {
        if (auto normalized = normalizeSample(sample); !normalized) return std::unexpected(normalized.error());
    }
    return TerrainField(width, height, meters_per_cell, std::move(samples));
}

Result<TerrainField> TerrainField::restore(const TerrainFieldSnapshot& snapshot) {
    return fromSamples(snapshot.width, snapshot.height, snapshot.meters_per_cell, snapshot.samples);
}

Result<TerrainPhysicalSample> TerrainField::getPhysical(std::int64_t x, std::int64_t y) const {
    if (!inBounds(x, y)) return std::unexpected(invalid(coordinateError(x, y)));
    return at(x, y);
}

Result<double> TerrainField::preparationMultiplierAt(std::int64_t x, std::int64_t y) const {
    if (!inBounds(x, y)) return std::unexpected(invalid(coordinateError(x, y)));
    return at(x, y).land_preparation_multiplier;
}

TerrainFieldSnapshot TerrainField::snapshotAuthoritative() const { return {width_, height_, meters_per_cell_, samples_}; }

} // namespace civic::world
