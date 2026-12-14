#include <civic/world/hydrology/DrainageGraph.hpp>

#include <algorithm>
#include <cmath>
#include <functional>
#include <limits>
#include <queue>
#include <string>
#include <utility>

#include <civic/jsmath/JsMath.hpp>
#include <civic/world/hydrology/HydrologyTypes.hpp>

namespace civic::world {
namespace {

using Neighbor = std::pair<std::int64_t, std::size_t>;  // index, D8 order

void neighbors(std::int64_t index, std::int64_t width, std::int64_t height, std::vector<Neighbor>& output) {
    output.clear();
    const std::int64_t x = index % width;
    const std::int64_t y = index / width;
    for (std::size_t order = 0; order < d8_clockwise.size(); ++order) {
        const std::int64_t nx = x + d8_clockwise[order][0];
        const std::int64_t ny = y + d8_clockwise[order][1];
        if (nx < 0 || ny < 0 || nx >= width || ny >= height) continue;
        output.emplace_back(ny * width + nx, order);
    }
}

bool isBoundary(std::int64_t index, std::int64_t width, std::int64_t height) noexcept {
    const std::int64_t x = index % width;
    const std::int64_t y = index / width;
    return x == 0 || y == 0 || x == width - 1 || y == height - 1;
}

} // namespace

std::vector<std::int64_t> receiverTopologicalOrder(const std::vector<DrainageGraph::Receiver>& receiver) {
    const auto count = receiver.size();
    std::vector<std::int64_t> indegree(count, 0);
    for (const auto& target : receiver) if (target) ++indegree[static_cast<std::size_t>(*target)];
    std::priority_queue<std::int64_t, std::vector<std::int64_t>, std::greater<>> ready;
    for (std::size_t index = 0; index < count; ++index) if (indegree[index] == 0) ready.push(static_cast<std::int64_t>(index));
    std::vector<std::int64_t> order;
    order.reserve(count);
    while (!ready.empty()) {
        const auto current = ready.top();
        ready.pop();
        order.push_back(current);
        if (const auto& target = receiver[static_cast<std::size_t>(current)]) {
            if (--indegree[static_cast<std::size_t>(*target)] == 0) ready.push(*target);
        }
    }
    return order;
}

Result<DrainageGraph> DrainageGraph::build(std::int64_t width, std::int64_t height, std::span<const double> conditioned_elevation,
                                           std::span<const std::uint8_t> permanent_water) {
    if (width <= 0 || height <= 0) return std::unexpected(make_error(ErrorCode::invalid_argument, "invalid drainage dimensions"));
    const auto count = static_cast<std::size_t>(width * height);
    if (conditioned_elevation.size() != count || permanent_water.size() != count) {
        return std::unexpected(make_error(ErrorCode::invalid_argument, "drainage field length mismatch"));
    }
    for (const double value : conditioned_elevation) {
        if (!std::isfinite(value)) return std::unexpected(make_error(ErrorCode::invalid_argument, "conditioned elevation must be finite"));
    }
    std::vector<Receiver> receiver(count);
    std::vector<std::uint8_t> explicit_outlet(count, 0);
    std::vector<std::int64_t> lower_receiver(count, -1);
    std::vector<std::int64_t> rank(count, -1);
    std::vector<std::int64_t> queue;
    std::vector<Neighbor> around;
    const auto elevation = [&](std::int64_t index) { return conditioned_elevation[static_cast<std::size_t>(index)]; };

    for (std::size_t i = 0; i < count; ++i) {
        const auto index = static_cast<std::int64_t>(i);
        if (isBoundary(index, width, height) || permanent_water[i] != 0) {
            explicit_outlet[i] = 1;
            rank[i] = 0;
            queue.push_back(index);
            continue;
        }
        std::int64_t best = -1;
        double best_gradient = -std::numeric_limits<double>::infinity();
        neighbors(index, width, height, around);
        for (const auto& [neighbor, d8_order] : around) {
            const double drop = elevation(index) - elevation(neighbor);
            if (drop <= hydrology_epsilon) continue;
            const bool diagonal = d8_order % 2 == 1;
            const double gradient = drop / (diagonal ? js::sqrt2 : 1.0);
            if (gradient > best_gradient + hydrology_epsilon) {
                best_gradient = gradient;
                best = neighbor;
            }
        }
        if (best >= 0) {
            lower_receiver[i] = best;
            receiver[i] = best;
            rank[i] = 0;
            queue.push_back(index);
        }
    }

    std::sort(queue.begin(), queue.end());
    for (std::size_t head = 0; head < queue.size(); ++head) {
        const auto current = queue[head];
        const double current_elevation = elevation(current);
        neighbors(current, width, height, around);
        for (const auto& [neighbor, unused] : around) {
            (void)unused;
            if (rank[static_cast<std::size_t>(neighbor)] != -1) continue;
            if (std::fabs(elevation(neighbor) - current_elevation) > hydrology_epsilon) continue;
            rank[static_cast<std::size_t>(neighbor)] = rank[static_cast<std::size_t>(current)] + 1;
            queue.push_back(neighbor);
        }
    }

    for (std::size_t i = 0; i < count; ++i) {
        if (explicit_outlet[i] != 0 || lower_receiver[i] >= 0) continue;
        const auto index = static_cast<std::int64_t>(i);
        const auto current_rank = rank[i];
        std::int64_t chosen = -1;
        if (current_rank > 0) {
            neighbors(index, width, height, around);
            for (const auto& [neighbor, unused] : around) {
                (void)unused;
                if (std::fabs(elevation(neighbor) - elevation(index)) > hydrology_epsilon) continue;
                if (rank[static_cast<std::size_t>(neighbor)] == current_rank - 1) {
                    chosen = neighbor;
                    break;
                }
            }
        }
        if (chosen < 0) {
            return std::unexpected(make_error(ErrorCode::invariant_failure, "conditioned terrain contains undrained flat at " + std::to_string(index)));
        }
        receiver[i] = chosen;
    }

    auto order = receiverTopologicalOrder(receiver);
    if (order.size() != count) return std::unexpected(make_error(ErrorCode::invariant_failure, "drainage receiver cycle"));
    std::vector<std::int64_t> outlets;
    for (std::size_t i = 0; i < count; ++i) if (!receiver[i]) outlets.push_back(static_cast<std::int64_t>(i));
    return DrainageGraph(width, height, std::move(receiver), std::move(outlets), std::move(order));
}

Result<DrainageGraph::Receiver> DrainageGraph::receiverIndex(std::int64_t index) const {
    if (index < 0 || index >= static_cast<std::int64_t>(receiver_.size())) {
        return std::unexpected(make_error(ErrorCode::invalid_argument, "drainage index out of bounds"));
    }
    return receiver_[static_cast<std::size_t>(index)];
}

} // namespace civic::world
