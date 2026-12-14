#pragma once

#include <cstdint>
#include <vector>

#include <civic/core/Error.hpp>
#include <civic/world/terrain/TerrainTypes.hpp>

namespace civic::world {

// Native counterpart of src/world/terrain/TerrainField.ts (W002).
class TerrainField final {
public:
    static constexpr double max_buildable_slope = 0.70;

    [[nodiscard]] static Result<TerrainField> fromSamples(std::int64_t width, std::int64_t height, double meters_per_cell,
                                                          std::vector<TerrainPhysicalSample> samples);
    [[nodiscard]] static Result<TerrainField> restore(const TerrainFieldSnapshot& snapshot);

    [[nodiscard]] std::int64_t width() const noexcept { return width_; }
    [[nodiscard]] std::int64_t height() const noexcept { return height_; }
    [[nodiscard]] double metersPerCell() const noexcept { return meters_per_cell_; }
    [[nodiscard]] bool inBounds(std::int64_t x, std::int64_t y) const noexcept { return x >= 0 && y >= 0 && x < width_ && y < height_; }
    [[nodiscard]] Result<TerrainPhysicalSample> getPhysical(std::int64_t x, std::int64_t y) const;
    // Unchecked access for callers that already iterate within bounds.
    [[nodiscard]] const TerrainPhysicalSample& at(std::int64_t x, std::int64_t y) const noexcept {
        return samples_[static_cast<std::size_t>(y * width_ + x)];
    }
    [[nodiscard]] bool isBuildable(std::int64_t x, std::int64_t y) const noexcept { return inBounds(x, y) && at(x, y).buildable; }
    [[nodiscard]] Result<double> preparationMultiplierAt(std::int64_t x, std::int64_t y) const;
    [[nodiscard]] TerrainFieldSnapshot snapshotAuthoritative() const;

private:
    TerrainField(std::int64_t width, std::int64_t height, double meters_per_cell, std::vector<TerrainPhysicalSample> samples) noexcept
        : width_(width), height_(height), meters_per_cell_(meters_per_cell), samples_(std::move(samples)) {}

    std::int64_t width_{};
    std::int64_t height_{};
    double meters_per_cell_{};
    std::vector<TerrainPhysicalSample> samples_;
};

} // namespace civic::world
