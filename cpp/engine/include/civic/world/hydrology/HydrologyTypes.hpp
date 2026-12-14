#pragma once

#include <array>
#include <cstdint>
#include <optional>
#include <string>
#include <vector>

namespace civic::world {

// Native counterpart of src/world/hydrology/HydrologyTypes.ts (W003).

inline constexpr double hydrology_epsilon = 1e-9;

// D8 neighbour offsets, clockwise from north: N, NE, E, SE, S, SW, W, NW.
inline constexpr std::array<std::array<int, 2>, 8> d8_clockwise{{
    {0, -1}, {1, -1}, {1, 0}, {1, 1}, {0, 1}, {-1, 1}, {-1, 0}, {-1, -1},
}};

using WatershedId = std::string;

struct WatershedRecord final {
    WatershedId id;
    std::int64_t outlet_index{};
    std::int64_t member_count{};
    double upstream_area_cells{};
    std::optional<std::string> primary_channel_id;
    friend bool operator==(const WatershedRecord&, const WatershedRecord&) = default;
};

struct ChannelSegment final {
    std::string id;
    std::int64_t from_index{};
    std::int64_t to_index{};
    double accumulation{};
    double capacity_volume_m3{};
    friend bool operator==(const ChannelSegment&, const ChannelSegment&) = default;
};

struct HydrologySample final {
    double conditioned_elevation_meters{};
    WatershedId watershed_id;
    double flow_accumulation{};
    double flood_susceptibility{};
};

struct HydrologySnapshot final {
    std::int64_t width{};
    std::int64_t height{};
    std::vector<double> conditioned_elevation_meters;
    std::vector<std::optional<std::int64_t>> receiver;
    std::vector<WatershedRecord> watersheds;
    std::vector<ChannelSegment> channels;
    std::vector<double> flow_accumulation;
    std::vector<WatershedId> watershed_ids;
    std::vector<double> flood_susceptibility;
};

struct DesignStormEvent final {
    std::string id;
    double rainfall_mm{};
    double duration_hours{};
    std::optional<double> saturation_factor;
};

// Callback form of FloodExternalSurface.imperviousFractionAt(x, y).
struct FloodExternalSurface {
    virtual ~FloodExternalSurface() = default;
    [[nodiscard]] virtual double imperviousFractionAt(std::int64_t x, std::int64_t y) const = 0;
};

struct FloodResult final {
    std::string event_id;
    std::vector<double> depth_meters;
    double rainfall_volume{};
    double infiltration_volume{};
    double retained_channel_surface_volume{};
    double overbank_flood_volume{};
    double exported_volume{};
    double balance_error{};
};

} // namespace civic::world
