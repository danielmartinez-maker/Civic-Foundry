#pragma once

#include <array>
#include <cstdint>
#include <optional>
#include <string>
#include <string_view>

#include <civic/core/Error.hpp>

namespace civic::world {

// Native counterpart of src/world/generation/WorldGenerationConfig.ts (W002).

enum class WorldFormPreset : unsigned char { plain, river_valley, basin, rolling_uplands, ridge_edge, coastal_lowland };
inline constexpr std::array<std::string_view, 6> world_form_preset_names{"plain", "river_valley", "basin", "rolling_uplands", "ridge_edge", "coastal_lowland"};
[[nodiscard]] constexpr std::string_view toString(WorldFormPreset preset) noexcept {
    return world_form_preset_names[static_cast<std::size_t>(preset)];
}

struct WorldGenerationConfig final {
    std::int64_t width{40};
    std::int64_t height{24};
    double meters_per_cell{30};
    WorldFormPreset preset{WorldFormPreset::rolling_uplands};
    friend bool operator==(const WorldGenerationConfig&, const WorldGenerationConfig&) = default;
};

// Partial<WorldGenerationConfig>. Dimensions are doubles so non-integer
// input is rejected with the TypeScript message; the preset is text so
// unknown names are too.
struct WorldGenerationConfigInput final {
    std::optional<double> width;
    std::optional<double> height;
    std::optional<double> meters_per_cell;
    std::optional<std::string> preset;
};

[[nodiscard]] Result<WorldGenerationConfig> resolveWorldGenerationConfig(const WorldGenerationConfigInput& input = {});

} // namespace civic::world
