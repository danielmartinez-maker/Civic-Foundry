#include <civic/world/hydrology/DepressionResolver.hpp>

#include <cmath>
#include <queue>

#include <civic/jsmath/JsMath.hpp>
#include <civic/world/hydrology/HydrologyTypes.hpp>

namespace civic::world {
namespace {

struct HeapEntry final {
    double elevation{};
    std::int64_t index{};
};

// The TypeScript MinHeap orders by (elevation, index); that is a total order
// over distinct indices, so any correct priority queue pops the same sequence.
struct PopsLater {
    bool operator()(const HeapEntry& a, const HeapEntry& b) const noexcept {
        return b.elevation < a.elevation || (b.elevation == a.elevation && b.index < a.index);
    }
};

} // namespace

Result<std::vector<double>> resolveDepressions(std::int64_t width, std::int64_t height, std::span<const double> raw_elevation,
                                               std::span<const std::uint8_t> permanent_water) {
    if (width <= 0 || height <= 0) return std::unexpected(make_error(ErrorCode::invalid_argument, "invalid hydrology dimensions"));
    const auto count = static_cast<std::size_t>(width * height);
    if (raw_elevation.size() != count || permanent_water.size() != count) {
        return std::unexpected(make_error(ErrorCode::invalid_argument, "hydrology field length mismatch"));
    }
    for (const double value : raw_elevation) {
        if (!std::isfinite(value)) return std::unexpected(make_error(ErrorCode::invalid_argument, "elevation must be finite"));
    }
    std::vector<double> conditioned(raw_elevation.begin(), raw_elevation.end());
    std::vector<std::uint8_t> visited(count, 0);
    std::priority_queue<HeapEntry, std::vector<HeapEntry>, PopsLater> heap;
    for (std::int64_t y = 0; y < height; ++y) {
        for (std::int64_t x = 0; x < width; ++x) {
            const auto index = static_cast<std::size_t>(y * width + x);
            if (x == 0 || y == 0 || x == width - 1 || y == height - 1 || permanent_water[index] != 0) {
                if (visited[index] != 0) continue;
                visited[index] = 1;
                heap.push({conditioned[index], static_cast<std::int64_t>(index)});
            }
        }
    }
    while (!heap.empty()) {
        const auto entry = heap.top();
        heap.pop();
        const std::int64_t x = entry.index % width;
        const std::int64_t y = entry.index / width;
        for (const auto& [dx, dy] : d8_clockwise) {
            const std::int64_t nx = x + dx;
            const std::int64_t ny = y + dy;
            if (nx < 0 || ny < 0 || nx >= width || ny >= height) continue;
            const auto neighbor = static_cast<std::size_t>(ny * width + nx);
            if (visited[neighbor] != 0) continue;
            visited[neighbor] = 1;
            conditioned[neighbor] = js::max(raw_elevation[neighbor], entry.elevation);
            heap.push({conditioned[neighbor], static_cast<std::int64_t>(neighbor)});
        }
    }
    return conditioned;
}

} // namespace civic::world
