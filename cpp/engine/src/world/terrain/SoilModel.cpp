#include <civic/world/terrain/SoilModel.hpp>

#include <cmath>
#include <string>

#include <civic/jsmath/JsMath.hpp>

namespace civic::world {
namespace {

double clamp(double value, double min, double max) noexcept { return js::max(min, js::min(max, value)); }

} // namespace

Result<double> calculateLandPreparationMultiplier(const LandPreparationInputs& input) {
    const std::pair<const char*, double> finite_checks[] = {
        {"slope", input.slope},
        {"bedrockDepthMeters", input.bedrock_depth_meters},
        {"groundwaterDepthMeters", input.groundwater_depth_meters},
        {"contaminationIndex", input.contamination_index},
        {"floodSusceptibility", input.flood_susceptibility},
    };
    for (const auto& [name, value] : finite_checks) {
        if (!std::isfinite(value)) return std::unexpected(make_error(ErrorCode::invalid_argument, std::string(name) + " must be finite"));
    }
    if (input.slope < 0 || input.bedrock_depth_meters < 0 || input.groundwater_depth_meters < 0) {
        return std::unexpected(make_error(ErrorCode::invalid_argument, "terrain preparation depths and slope must be non-negative"));
    }
    const auto& soil = soilProperties(input.soil_class);
    const double slope_factor = 1 + clamp(input.slope, 0, 1.5) * 0.85;
    const double groundwater_factor = 1 + clamp((2.5 - input.groundwater_depth_meters) / 2.5, 0, 1) * 0.35;
    const double contamination_factor = 1 + clamp(input.contamination_index, 0, 1) * 0.60;
    const double bedrock_factor = 1 + clamp((input.bedrock_depth_meters - 5) / 15, 0, 1) * 0.18;
    const double flood_factor = 1 + clamp(input.flood_susceptibility, 0, 1) * 0.40;
    return clamp(soil.preparation_base * slope_factor * groundwater_factor * contamination_factor * bedrock_factor * flood_factor, 0.75, 3.0);
}

} // namespace civic::world
