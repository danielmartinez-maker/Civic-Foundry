#include <civic/world/generation/WorldGenerationConfig.hpp>

#include <cmath>

#include <civic/jsmath/JsMath.hpp>

namespace civic::world {

Result<WorldGenerationConfig> resolveWorldGenerationConfig(const WorldGenerationConfigInput& input) {
    const double width = input.width.value_or(40);
    const double height = input.height.value_or(24);
    const double meters_per_cell = input.meters_per_cell.value_or(30);
    const std::string preset = input.preset.value_or("rolling_uplands");
    if (!js::isInteger(width) || width <= 0) return std::unexpected(make_error(ErrorCode::invalid_argument, "world width must be a positive integer"));
    if (!js::isInteger(height) || height <= 0) return std::unexpected(make_error(ErrorCode::invalid_argument, "world height must be a positive integer"));
    if (!std::isfinite(meters_per_cell) || meters_per_cell <= 0) {
        return std::unexpected(make_error(ErrorCode::invalid_argument, "metersPerCell must be positive and finite"));
    }
    for (std::size_t index = 0; index < world_form_preset_names.size(); ++index) {
        if (world_form_preset_names[index] == preset) {
            return WorldGenerationConfig{static_cast<std::int64_t>(width), static_cast<std::int64_t>(height), meters_per_cell, static_cast<WorldFormPreset>(index)};
        }
    }
    return std::unexpected(make_error(ErrorCode::invalid_argument, "invalid world preset: " + preset));
}

} // namespace civic::world
