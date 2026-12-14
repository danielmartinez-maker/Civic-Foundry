#pragma once

#include <array>
#include <optional>
#include <string>
#include <string_view>

namespace civic {

// Native counterpart of src/simulation/core/types.ts (K012).
// SpeedMode lives with SimulationClock in civic/core/Kernel.hpp.

struct CellCoord final {
    double x{};
    double y{};
    friend bool operator==(const CellCoord&, const CellCoord&) = default;
};

enum class ZoneType : unsigned char { residential, commercial, industrial };

inline constexpr std::array<std::string_view, 3> zone_type_names{"residential", "commercial", "industrial"};

[[nodiscard]] constexpr std::string_view toString(ZoneType zone) noexcept {
    return zone_type_names[static_cast<std::size_t>(zone)];
}
[[nodiscard]] std::optional<ZoneType> parseZoneType(std::string_view text) noexcept;

// `${x},${y}` using JavaScript Number-to-string formatting.
[[nodiscard]] std::string cellKey(double x, double y);
// Math.max(min, Math.min(max, value)), including NaN propagation.
[[nodiscard]] double clamp(double value, double min, double max) noexcept;
[[nodiscard]] double clamp01(double value) noexcept;

} // namespace civic
