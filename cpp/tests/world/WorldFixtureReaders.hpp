#pragma once

// JSON readers for the world-foundation parity fixtures.

#include <optional>
#include <string>
#include <vector>

#include <civic/world/geography/GeographyTypes.hpp>
#include <civic/world/geometry/GeometryIndex.hpp>
#include <civic/world/geometry/GeometryTypes.hpp>
#include <civic/world/hydrology/HydrologyTypes.hpp>

#include "../support/ParityFixture.hpp"

namespace civic::test {

[[nodiscard]] inline world::Point2 point(json_object* value) { return {number(member(value, "x")), number(member(value, "y"))}; }

[[nodiscard]] inline std::vector<world::Point2> points(json_object* array) {
    std::vector<world::Point2> output;
    for (std::size_t index = 0; index < length(array); ++index) output.push_back(point(at(array, index)));
    return output;
}

[[nodiscard]] inline world::BoundingBox2 bounds(json_object* value) {
    return {number(member(value, "minX")), number(member(value, "minY")), number(member(value, "maxX")), number(member(value, "maxY"))};
}

[[nodiscard]] inline std::vector<std::string> strings(json_object* array) {
    std::vector<std::string> output;
    for (std::size_t index = 0; index < length(array); ++index) output.push_back(string(at(array, index)));
    return output;
}

[[nodiscard]] inline std::vector<double> numbers(json_object* array) {
    std::vector<double> output;
    for (std::size_t index = 0; index < length(array); ++index) output.push_back(number(at(array, index)));
    return output;
}

[[nodiscard]] inline std::optional<std::string> optionalString(json_object* object, const char* key) {
    if (!hasMember(object, key) || isNull(member(object, key))) return std::nullopt;
    return string(member(object, key));
}

[[nodiscard]] inline world::GeographyEntity entity(json_object* value) {
    world::GeographyEntity output;
    output.id = string(member(value, "id"));
    output.kind = world::parseGeographyKind(string(member(value, "kind"))).value();
    output.parent_id = optionalString(value, "parentId");
    output.boundary.points = points(member(member(value, "boundary"), "points"));
    output.name = optionalString(value, "name");
    output.sort_key = string(member(value, "sortKey"));
    return output;
}

[[nodiscard]] inline world::ChannelSegment channel(json_object* value) {
    return {string(member(value, "id")), integer(member(value, "fromIndex")), integer(member(value, "toIndex")),
            number(member(value, "accumulation")), number(member(value, "capacityVolumeM3"))};
}

template <class T>
[[nodiscard]] std::vector<std::string> ids(const std::vector<T>& items) {
    std::vector<std::string> output;
    for (const auto& item : items) output.push_back(item.id);
    return output;
}

} // namespace civic::test

#include <civic/core/RandomStreamRegistry.hpp>
#include <civic/world/terrain/TerrainGenerator.hpp>
#include <civic/world/terrain/TerrainTypes.hpp>

namespace civic::test {

// Row arrays in the generator's SAMPLE_FIELDS order.
[[nodiscard]] inline world::TerrainPhysicalSample sampleRow(json_object* row) {
    world::TerrainPhysicalSample sample;
    sample.elevation_meters = number(at(row, 0));
    sample.slope = number(at(row, 1));
    sample.aspect_radians = number(at(row, 2));
    sample.soil_class = world::parseSoilClass(string(at(row, 3))).value();
    sample.soil_depth_meters = number(at(row, 4));
    sample.bearing_capacity_kpa = number(at(row, 5));
    sample.bedrock_depth_meters = number(at(row, 6));
    sample.groundwater_depth_meters = number(at(row, 7));
    sample.vegetation_class = world::parseVegetationClass(string(at(row, 8))).value();
    sample.contamination_index = number(at(row, 9));
    sample.land_preparation_multiplier = number(at(row, 10));
    sample.surface_water = world::parseSurfaceWaterClass(string(at(row, 11))).value();
    sample.buildable = boolean(at(row, 12));
    return sample;
}

[[nodiscard]] inline std::vector<world::TerrainPhysicalSample> sampleRows(json_object* rows) {
    std::vector<world::TerrainPhysicalSample> output;
    for (std::size_t index = 0; index < length(rows); ++index) output.push_back(sampleRow(at(rows, index)));
    return output;
}

[[nodiscard]] inline world::WorldGenerationConfig worldConfig(json_object* value) {
    world::WorldGenerationConfig config;
    config.width = integer(member(value, "width"));
    config.height = integer(member(value, "height"));
    config.meters_per_cell = number(member(value, "metersPerCell"));
    const auto preset = string(member(value, "preset"));
    for (std::size_t index = 0; index < world::world_form_preset_names.size(); ++index) {
        if (world::world_form_preset_names[index] == preset) config.preset = static_cast<world::WorldFormPreset>(index);
    }
    return config;
}

// The production stream wiring from WorldGenerator.ts.
struct TerrainStreams {
    RandomStreamRegistry registry;
    world::TerrainGenerationStreams streams;
    explicit TerrainStreams(std::uint32_t seed) : registry(seed), streams{*registry.stream("world.topography").value(), *registry.stream("world.soils").value(),
                                                                         *registry.stream("world.groundwater").value(), *registry.stream("world.vegetation").value()} {}
};

inline std::string describe(const world::TerrainPhysicalSample& s) {
    return std::to_string(s.elevation_meters) + "/" + std::to_string(s.slope) + "/" + std::string(world::toString(s.soil_class)) + "/" +
           std::string(world::toString(s.vegetation_class));
}

} // namespace civic::test
