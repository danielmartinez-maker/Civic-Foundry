#include <civic/core/CoreTypes.hpp>

#include <civic/jsmath/JsMath.hpp>

namespace civic {

std::optional<ZoneType> parseZoneType(std::string_view text) noexcept {
    for (std::size_t index = 0; index < zone_type_names.size(); ++index) {
        if (zone_type_names[index] == text) return static_cast<ZoneType>(index);
    }
    return std::nullopt;
}

std::string cellKey(double x, double y) { return js::toString(x) + "," + js::toString(y); }

double clamp(double value, double min, double max) noexcept { return js::max(min, js::min(max, value)); }

double clamp01(double value) noexcept { return clamp(value, 0.0, 1.0); }

} // namespace civic
