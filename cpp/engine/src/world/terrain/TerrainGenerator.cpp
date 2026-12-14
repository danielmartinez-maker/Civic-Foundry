#include <civic/world/terrain/TerrainGenerator.hpp>

#include <array>
#include <cmath>
#include <limits>
#include <vector>

#include <civic/jsmath/JsMath.hpp>
#include <civic/world/terrain/SoilModel.hpp>

namespace civic::world {
namespace {

struct NoiseOctave final {
    double frequency{};
    double amplitude{};
    double phase_x{};
    double phase_y{};
    double phase_d{};
};

std::array<NoiseOctave, 4> makeOctaves(SeededRandom& rng) noexcept {
    std::array<NoiseOctave, 4> octaves{};
    const std::array<double, 4> frequencies{1, 2, 4, 8};
    for (std::size_t index = 0; index < octaves.size(); ++index) {
        auto& octave = octaves[index];
        octave.frequency = frequencies[index];
        octave.amplitude = 1 / js::pow(1.9, static_cast<double>(index));
        octave.phase_x = rng.next() * js::pi * 2;
        octave.phase_y = rng.next() * js::pi * 2;
        octave.phase_d = rng.next() * js::pi * 2;
    }
    return octaves;
}

double continuousNoise(double nx, double ny, const std::array<NoiseOctave, 4>& octaves) noexcept {
    double value = 0;
    double weight = 0;
    for (const auto& octave : octaves) {
        const double f = octave.frequency * js::pi * 2;
        const double component = js::sin(nx * f + octave.phase_x) * 0.48
            + js::cos(ny * f + octave.phase_y) * 0.37
            + js::sin((nx + ny) * f * 0.67 + octave.phase_d) * 0.15;
        value += component * octave.amplitude;
        weight += octave.amplitude;
    }
    return weight > 0 ? value / weight : 0;
}

double presetElevation(const WorldGenerationConfig& config, double nx, double ny, double noise, double river_phase) noexcept {
    const double dx = nx - 0.5;
    const double dy = ny - 0.5;
    const double radial = js::min(1, js::hypot(dx, dy) / js::sqrt1_2);
    switch (config.preset) {
    case WorldFormPreset::plain: return 95 + noise * 8;
    case WorldFormPreset::river_valley: {
        const double river_x = 0.5 + js::sin(ny * js::pi * 2 + river_phase) * 0.08;
        const double distance = std::fabs(nx - river_x);
        return 135 + noise * 18 + (0.5 - ny) * 12 - js::exp(-(distance * distance) / 0.012) * 58;
    }
    case WorldFormPreset::basin: return 78 + radial * 62 + noise * 16;
    case WorldFormPreset::rolling_uplands: return 118 + noise * 34 + radial * 8;
    case WorldFormPreset::ridge_edge: return 92 + (1 - nx) * 78 + noise * 22;
    case WorldFormPreset::coastal_lowland: return 8 + (1 - nx) * 95 + noise * 10 + dy * 4;
    }
    return 0;
}

std::array<double, 2> gradient(const std::vector<double>& values, std::int64_t width, std::int64_t height, std::int64_t x, std::int64_t y, double cell_size) noexcept {
    const auto value = [&](std::int64_t vx, std::int64_t vy) { return values[static_cast<std::size_t>(vy * width + vx)]; };
    const double left = value(x > 0 ? x - 1 : 0, y);
    const double right = value(x + 1 < width ? x + 1 : width - 1, y);
    const double up = value(x, y > 0 ? y - 1 : 0);
    const double down = value(x, y + 1 < height ? y + 1 : height - 1);
    const double dx_cells = x == 0 || x == width - 1 ? 1 : 2;
    const double dy_cells = y == 0 || y == height - 1 ? 1 : 2;
    return {(right - left) / (dx_cells * cell_size), (down - up) / (dy_cells * cell_size)};
}

SoilClass chooseSoil(double slope, double groundwater, double normalized_elevation, SeededRandom& rng) noexcept {
    const double roll = rng.next();
    if (slope > 0.48 || normalized_elevation > 0.88) return SoilClass::rock;
    if (groundwater < 0.9 && normalized_elevation < 0.40) return roll < 0.28 ? SoilClass::peat : SoilClass::alluvium;
    if (normalized_elevation < 0.28 && roll < 0.42) return SoilClass::alluvium;
    if (roll < 0.16) return SoilClass::gravel;
    if (roll < 0.36) return SoilClass::sand;
    if (roll < 0.68) return SoilClass::loam;
    return SoilClass::clay;
}

VegetationClass chooseVegetation(SurfaceWaterClass surface_water, double groundwater, double slope, SeededRandom& rng) noexcept {
    if (surface_water != SurfaceWaterClass::none) return surface_water == SurfaceWaterClass::coast ? VegetationClass::none : VegetationClass::wetland;
    if (groundwater < 1.2 && slope < 0.20) return VegetationClass::wetland;
    const double roll = rng.next();
    if (roll < 0.18 && slope < 0.45) return VegetationClass::forest;
    if (roll < 0.36) return VegetationClass::scrub;
    return VegetationClass::grass;
}

} // namespace

Result<TerrainField> generatePhysicalTerrain(const WorldGenerationConfig& config, const TerrainGenerationStreams& streams) {
    const auto octaves = makeOctaves(streams.topography);
    const double river_phase = streams.topography.next() * js::pi * 2;
    const std::int64_t width = config.width;
    const std::int64_t height = config.height;
    std::vector<double> elevation;
    elevation.reserve(static_cast<std::size_t>(width * height));
    for (std::int64_t y = 0; y < height; ++y) {
        const double ny = height == 1 ? 0.5 : static_cast<double>(y) / static_cast<double>(height - 1);
        for (std::int64_t x = 0; x < width; ++x) {
            const double nx = width == 1 ? 0.5 : static_cast<double>(x) / static_cast<double>(width - 1);
            const double noise = continuousNoise(nx, ny, octaves);
            elevation.push_back(js::roundFixed(presetElevation(config, nx, ny, noise, river_phase), 6));
        }
    }
    double min_elevation = std::numeric_limits<double>::infinity();
    double max_elevation = -std::numeric_limits<double>::infinity();
    for (const double value : elevation) {
        min_elevation = js::min(min_elevation, value);
        max_elevation = js::max(max_elevation, value);
    }
    const double range = js::max(1e-9, max_elevation - min_elevation);
    const double last_column = js::max(1, static_cast<double>(width - 1));
    std::vector<TerrainPhysicalSample> samples;
    samples.reserve(elevation.size());
    for (std::int64_t y = 0; y < height; ++y) {
        for (std::int64_t x = 0; x < width; ++x) {
            const double e = elevation[static_cast<std::size_t>(y * width + x)];
            const auto [gx, gy] = gradient(elevation, width, height, x, y, config.meters_per_cell);
            const double slope = js::hypot(gx, gy);
            const double aspect_radians = js::atan2(gy, gx);
            const double normalized_elevation = (e - min_elevation) / range;
            const double fx = static_cast<double>(x);
            double groundwater = 1.2 + streams.groundwater.next() * 8.5 + normalized_elevation * 2.5;
            if (config.preset == WorldFormPreset::river_valley) {
                groundwater = js::max(0.35, groundwater - 2.2 * (1 - std::fabs(fx / last_column - 0.5) * 2));
            }
            if (config.preset == WorldFormPreset::coastal_lowland) groundwater = js::max(0.25, groundwater - (fx / last_column) * 4.5);
            groundwater = js::roundFixed(groundwater, 5);
            const SurfaceWaterClass surface_water = config.preset == WorldFormPreset::coastal_lowland && fx >= js::ceil(static_cast<double>(width) * 0.90)
                ? SurfaceWaterClass::coast
                : SurfaceWaterClass::none;
            const SoilClass soil_class = chooseSoil(slope, groundwater, normalized_elevation, streams.soils);
            const auto& soil = soilProperties(soil_class);
            const double soil_depth = js::roundFixed(0.6 + streams.soils.next() * 3.8 + (soil_class == SoilClass::alluvium ? 1.4 : 0), 5);
            const double bedrock_depth = js::roundFixed(1.5 + streams.soils.next() * 10 + soil_depth * 0.6, 5);
            const double bearing_capacity = js::roundFixed(soil.bearing_capacity_kpa * (0.9 + streams.soils.next() * 0.2), 5);
            const double contamination_index = 0;
            const auto preparation = calculateLandPreparationMultiplier({slope, soil_class, bedrock_depth, groundwater, contamination_index, 0});
            if (!preparation) return std::unexpected(preparation.error());
            const VegetationClass vegetation = chooseVegetation(surface_water, groundwater, slope, streams.vegetation);
            samples.push_back({
                .elevation_meters = e,
                .slope = js::roundFixed(slope, 8),
                .aspect_radians = js::roundFixed(aspect_radians, 8),
                .soil_class = soil_class,
                .soil_depth_meters = soil_depth,
                .bearing_capacity_kpa = bearing_capacity,
                .bedrock_depth_meters = bedrock_depth,
                .groundwater_depth_meters = groundwater,
                .vegetation_class = vegetation,
                .contamination_index = contamination_index,
                .land_preparation_multiplier = js::roundFixed(*preparation, 6),
                .surface_water = surface_water,
                .buildable = true,
            });
        }
    }
    return TerrainField::fromSamples(width, height, config.meters_per_cell, std::move(samples));
}

} // namespace civic::world
