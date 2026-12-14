#pragma once

#include <cstdint>

#include <civic/core/Error.hpp>

namespace civic {

// Native counterpart of src/simulation/core/SeededRandom.ts (K011).
//
// xorshift32 generator. A zero seed or zero restored state falls back to
// 0x6d2b79f5, matching the TypeScript `(value >>> 0) || 0x6d2b79f5` rule.
// Callers are responsible for the TypeScript `>>> 0` narrowing of seeds that
// are negative or wider than 32 bits before constructing a native generator.
class SeededRandom final {
public:
    static constexpr std::uint32_t fallback_seed = 0x6d2b79f5U;

    explicit SeededRandom(std::uint32_t seed) noexcept;
    [[nodiscard]] double next() noexcept;
    [[nodiscard]] Result<std::uint32_t> nextInt(std::uint32_t max_exclusive) noexcept;
    [[nodiscard]] std::uint32_t state() const noexcept { return state_; }
    void restore(std::uint32_t state) noexcept;
private:
    std::uint32_t state_{};
};

} // namespace civic
