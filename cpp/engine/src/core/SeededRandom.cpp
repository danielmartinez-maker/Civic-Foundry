#include <civic/core/SeededRandom.hpp>

namespace civic {

SeededRandom::SeededRandom(std::uint32_t seed) noexcept : state_(seed == 0U ? fallback_seed : seed) {}

double SeededRandom::next() noexcept {
    auto x = state_;
    x ^= x << 13U;
    x ^= x >> 17U;
    x ^= x << 5U;
    state_ = x;
    return static_cast<double>(state_) / 4294967296.0;
}

Result<std::uint32_t> SeededRandom::nextInt(std::uint32_t max_exclusive) noexcept {
    if (max_exclusive == 0U) return std::unexpected(make_error(ErrorCode::invalid_argument, "maxExclusive must be a positive integer"));
    return static_cast<std::uint32_t>(next() * static_cast<double>(max_exclusive));
}

void SeededRandom::restore(std::uint32_t state) noexcept { state_ = state == 0U ? fallback_seed : state; }

} // namespace civic
