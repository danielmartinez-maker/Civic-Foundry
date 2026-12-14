#include <civic/world/terrain/TerrainGrid.hpp>

#include <string>

#include <civic/core/SeededRandom.hpp>
#include <civic/jsmath/JsMath.hpp>

namespace civic::world {
namespace {

Error invalidDimensions() { return make_error(ErrorCode::invalid_argument, "invalid terrain dimensions"); }

} // namespace

Result<TerrainGrid> TerrainGrid::fromCells(std::int64_t width, std::int64_t height, std::vector<TerrainCell> cells) {
    if (width <= 0 || height <= 0 || static_cast<std::int64_t>(cells.size()) != width * height) return std::unexpected(invalidDimensions());
    return TerrainGrid(width, height, std::move(cells));
}

Result<TerrainGrid> TerrainGrid::generate(std::int64_t width, std::int64_t height, double seed) {
    if (width <= 0 || height <= 0) return std::unexpected(invalidDimensions());
    // new SeededRandom(seed ^ 0x91e10da5): `^` applies ToInt32 to both sides.
    SeededRandom rng(static_cast<std::uint32_t>(js::toInt32(seed) ^ js::toInt32(static_cast<double>(0x91e10da5U))));
    std::vector<TerrainCell> cells;
    cells.reserve(static_cast<std::size_t>(width * height));
    const double cx = static_cast<double>(width - 1) / 2;
    const double cy = static_cast<double>(height - 1) / 2;
    const double scale = static_cast<double>(width > height ? width : height);
    for (std::int64_t y = 0; y < height; ++y) {
        for (std::int64_t x = 0; x < width; ++x) {
            const double fx = static_cast<double>(x);
            const double fy = static_cast<double>(y);
            const double radial = js::hypot(fx - cx, fy - cy) / scale;
            const double wave = js::sin((fx + seed * 0.01) * 0.53) * 0.12 + js::cos((fy - seed * 0.01) * 0.47) * 0.1;
            const double elevation = js::roundFixed(0.47 + wave + (rng.next() - 0.5) * 0.16 - radial * 0.12, 5);
            const bool water = elevation < 0.31;
            const bool rock = elevation > 0.68;
            const bool buildable = !water && !rock;
            TerrainBiome biome = TerrainBiome::grass;
            if (water) biome = TerrainBiome::water;
            else if (rock) biome = TerrainBiome::rock;
            else biome = rng.next() < 0.18 ? TerrainBiome::forest : TerrainBiome::grass;
            cells.push_back({elevation, water, buildable, biome});
        }
    }
    return TerrainGrid(width, height, std::move(cells));
}

Result<TerrainCell> TerrainGrid::get(std::int64_t x, std::int64_t y) const {
    if (!inBounds(x, y)) {
        return std::unexpected(make_error(ErrorCode::invalid_argument, "terrain coordinate out of bounds: " + std::to_string(x) + "," + std::to_string(y)));
    }
    return cells_[static_cast<std::size_t>(y * width_ + x)];
}

} // namespace civic::world
