#pragma once

#include <array>
#include <cstdint>
#include <optional>
#include <string_view>
#include <vector>

#include <civic/core/Error.hpp>

namespace civic::world {

// Native counterpart of src/world/terrain/TerrainGrid.ts (W002): the legacy
// (pre-1R) cell terrain.

enum class TerrainBiome : unsigned char { grass, forest, rock, water };
inline constexpr std::array<std::string_view, 4> terrain_biome_names{"grass", "forest", "rock", "water"};
[[nodiscard]] constexpr std::string_view toString(TerrainBiome biome) noexcept { return terrain_biome_names[static_cast<std::size_t>(biome)]; }
[[nodiscard]] constexpr std::optional<TerrainBiome> parseTerrainBiome(std::string_view text) noexcept {
    for (std::size_t index = 0; index < terrain_biome_names.size(); ++index) {
        if (terrain_biome_names[index] == text) return static_cast<TerrainBiome>(index);
    }
    return std::nullopt;
}

struct TerrainCell final {
    double elevation{};
    bool water{};
    bool buildable{};
    TerrainBiome biome{TerrainBiome::grass};
    friend bool operator==(const TerrainCell&, const TerrainCell&) = default;
};

class TerrainGrid final {
public:
    [[nodiscard]] static Result<TerrainGrid> fromCells(std::int64_t width, std::int64_t height, std::vector<TerrainCell> cells);
    // `seed` is a JavaScript number: it is used both through ToInt32 (for the
    // RNG) and as a double (for the wave phase), exactly as in TypeScript.
    [[nodiscard]] static Result<TerrainGrid> generate(std::int64_t width, std::int64_t height, double seed);

    [[nodiscard]] std::int64_t width() const noexcept { return width_; }
    [[nodiscard]] std::int64_t height() const noexcept { return height_; }
    [[nodiscard]] bool inBounds(std::int64_t x, std::int64_t y) const noexcept { return x >= 0 && y >= 0 && x < width_ && y < height_; }
    [[nodiscard]] Result<TerrainCell> get(std::int64_t x, std::int64_t y) const;
    [[nodiscard]] bool isBuildable(std::int64_t x, std::int64_t y) const noexcept {
        return inBounds(x, y) && cells_[static_cast<std::size_t>(y * width_ + x)].buildable;
    }
    [[nodiscard]] const std::vector<TerrainCell>& snapshot() const noexcept { return cells_; }

private:
    TerrainGrid(std::int64_t width, std::int64_t height, std::vector<TerrainCell> cells) noexcept
        : width_(width), height_(height), cells_(std::move(cells)) {}

    std::int64_t width_{};
    std::int64_t height_{};
    std::vector<TerrainCell> cells_;
};

} // namespace civic::world
