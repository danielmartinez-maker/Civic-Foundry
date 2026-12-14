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
