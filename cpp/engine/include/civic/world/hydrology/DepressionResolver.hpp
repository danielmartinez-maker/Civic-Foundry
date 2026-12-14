#pragma once

#include <cstdint>
#include <span>
#include <vector>

#include <civic/core/Error.hpp>

namespace civic::world {

// Native counterpart of src/world/hydrology/DepressionResolver.ts (W003):
// priority-flood depression filling seeded from the border and permanent water.
[[nodiscard]] Result<std::vector<double>> resolveDepressions(std::int64_t width, std::int64_t height, std::span<const double> raw_elevation,
                                                             std::span<const std::uint8_t> permanent_water);

} // namespace civic::world
