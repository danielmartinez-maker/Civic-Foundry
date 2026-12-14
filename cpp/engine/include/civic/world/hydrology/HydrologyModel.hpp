#pragma once

#include <cstdint>
#include <span>
#include <vector>

#include <civic/core/Error.hpp>
#include <civic/world/hydrology/HydrologyTypes.hpp>
#include <civic/world/terrain/TerrainField.hpp>

namespace civic::world {

// Native counterpart of src/world/hydrology/HydrologyModel.ts (W003).
class HydrologyModel final {
public:
    [[nodiscard]] static Result<HydrologyModel> build(const TerrainField& terrain, std::span<const double> conditioned_elevation);
    [[nodiscard]] static Result<HydrologyModel> restore(HydrologySnapshot snapshot);

    [[nodiscard]] std::int64_t width() const noexcept { return snapshot_.width; }
    [[nodiscard]] std::int64_t height() const noexcept { return snapshot_.height; }
    [[nodiscard]] Result<HydrologySample> sampleAt(std::int64_t x, std::int64_t y) const;
    [[nodiscard]] const std::vector<ChannelSegment>& channels() const noexcept { return snapshot_.channels; }
    [[nodiscard]] const std::vector<WatershedRecord>& watersheds() const noexcept { return snapshot_.watersheds; }
    [[nodiscard]] const HydrologySnapshot& snapshotAuthoritative() const noexcept { return snapshot_; }

private:
    explicit HydrologyModel(HydrologySnapshot snapshot) noexcept : snapshot_(std::move(snapshot)) {}
    HydrologySnapshot snapshot_;
};

} // namespace civic::world
