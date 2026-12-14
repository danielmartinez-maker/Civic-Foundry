// Minimal replacements for the V8 base helpers used by ieee754.cc.
// Semantics mirror v8/src/base/overflowing-math.h and v8/src/base/ieee754.h.
#pragma once

#include <bit>
#include <cmath>
#include <cstdint>
#include <limits>
#include <type_traits>

#include "v8_fdlibm.h"

namespace v8_fdlibm_shim {

template <typename T>
inline T NegateWithWraparound(T a) {
    static_assert(std::is_signed_v<T>);
    using Unsigned = std::make_unsigned_t<T>;
    return static_cast<T>(static_cast<Unsigned>(0) - static_cast<Unsigned>(a));
}

template <typename T>
inline T SubWithWraparound(T a, T b) {
    static_assert(std::is_signed_v<T>);
    using Unsigned = std::make_unsigned_t<T>;
    return static_cast<T>(static_cast<Unsigned>(a) - static_cast<Unsigned>(b));
}

// Division with IEEE-754 semantics for a zero divisor, as v8::base::Divide.
template <typename T>
inline T Divide(T x, T y) {
    if (y != 0) return x / y;
    if (x == 0 || x != x) return std::numeric_limits<T>::quiet_NaN();
    if ((x >= 0) == (std::signbit(y) == 0)) return std::numeric_limits<T>::infinity();
    return -std::numeric_limits<T>::infinity();
}

} // namespace v8_fdlibm_shim
