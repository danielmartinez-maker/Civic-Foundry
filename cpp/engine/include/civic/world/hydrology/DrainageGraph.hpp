#pragma once

#include <cstdint>
#include <optional>
#include <span>
#include <vector>

#include <civic/core/Error.hpp>

namespace civic::world {

// Native counterpart of src/world/hydrology/DrainageGraph.ts (W003):
// steepest-descent D8 receivers with flat resolution toward lower outlets.
class DrainageGraph final {
public:
    using Receiver = std::optional<std::int64_t>;

    [[nodiscard]] static Result<DrainageGraph> build(std::int64_t width, std::int64_t height, std::span<const double> conditioned_elevation,
                                                     std::span<const std::uint8_t> permanent_water);

    [[nodiscard]] std::int64_t width() const noexcept { return width_; }
    [[nodiscard]] std::int64_t height() const noexcept { return height_; }
    [[nodiscard]] Result<Receiver> receiverIndex(std::int64_t index) const;
    [[nodiscard]] const std::vector<std::int64_t>& listOutlets() const noexcept { return outlets_; }
    [[nodiscard]] const std::vector<std::int64_t>& topologicalOrder() const noexcept { return order_; }
    [[nodiscard]] const std::vector<Receiver>& snapshotReceivers() const noexcept { return receiver_; }

private:
    DrainageGraph(std::int64_t width, std::int64_t height, std::vector<Receiver> receiver, std::vector<std::int64_t> outlets, std::vector<std::int64_t> order) noexcept
        : width_(width), height_(height), receiver_(std::move(receiver)), outlets_(std::move(outlets)), order_(std::move(order)) {}

    std::int64_t width_{};
    std::int64_t height_{};
    std::vector<Receiver> receiver_;
    std::vector<std::int64_t> outlets_;
    std::vector<std::int64_t> order_;
};

// Kahn ordering over a receiver forest, always releasing the smallest ready
// index first (the TypeScript sorted "zero" list). Shared with FloodModel.
[[nodiscard]] std::vector<std::int64_t> receiverTopologicalOrder(const std::vector<DrainageGraph::Receiver>& receiver);

} // namespace civic::world
