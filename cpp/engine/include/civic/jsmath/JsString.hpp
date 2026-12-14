#pragma once

#include <string_view>

namespace civic::js {

// String.prototype.localeCompare(other) as evaluated by the TypeScript
// reference runtime (Node.js 22, ICU root/"en" collation, default options).
//
// Exact for ASCII input: control characters are ignorable, whitespace <
// punctuation < symbols < digits < letters, letter case is a tertiary
// difference with lowercase first. Strings containing non-ASCII code points
// fall back to UTF-16 code-unit order; those inputs are a documented
// DEFERRED divergence (see docs/cpp/WORLD_FOUNDATION_NATIVE.md).
[[nodiscard]] int localeCompare(std::string_view a, std::string_view b) noexcept;
[[nodiscard]] bool isLocaleCompareExact(std::string_view text) noexcept;

} // namespace civic::js
