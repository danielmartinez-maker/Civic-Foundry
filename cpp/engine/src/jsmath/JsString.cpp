#include <civic/jsmath/JsString.hpp>

#include <array>
#include <civic/core/Utf16Ordinal.hpp>

namespace civic::js {
namespace {

// ICU root collation order of the ASCII characters that carry a primary
// weight, lowest first. Letters are listed lowercase-first; a letter and its
// uppercase form share one primary weight.
constexpr std::string_view primary_order =
    "\t\n\v\f\r _-,;:!?.'\"()[]{}@*/\\&#%`^+<=>|~$0123456789"
    "aAbBcCdDeEfFgGhHiIjJkKlLmMnNoOpPqQrRsStTuUvVwWxXyYzZ";

struct Weights {
    std::array<unsigned char, 128> primary{};   // 0 = completely ignorable
    std::array<unsigned char, 128> tertiary{};  // 1 = uppercase letter
};

constexpr Weights makeWeights() {
    Weights weights{};
    unsigned char next = 1;
    for (std::size_t index = 0; index < primary_order.size(); ++index) {
        const auto c = static_cast<unsigned char>(primary_order[index]);
        const bool upper = c >= 'A' && c <= 'Z';
        if (upper) {
            weights.primary[c] = weights.primary[c + ('a' - 'A')];
            weights.tertiary[c] = 1;
        } else {
            weights.primary[c] = next++;
        }
    }
    return weights;
}

constexpr Weights weights = makeWeights();

int compareLevel(std::string_view a, std::string_view b, const std::array<unsigned char, 128>& level) noexcept {
    std::size_t i = 0;
    std::size_t j = 0;
    for (;;) {
        while (i < a.size() && weights.primary[static_cast<unsigned char>(a[i])] == 0) ++i;
        while (j < b.size() && weights.primary[static_cast<unsigned char>(b[j])] == 0) ++j;
        if (i == a.size() || j == b.size()) return (i == a.size() ? 0 : 1) - (j == b.size() ? 0 : 1);
        const int wa = level[static_cast<unsigned char>(a[i])];
        const int wb = level[static_cast<unsigned char>(b[j])];
        if (wa != wb) return wa < wb ? -1 : 1;
        ++i;
        ++j;
    }
}

} // namespace

bool isLocaleCompareExact(std::string_view text) noexcept {
    for (const char c : text) if (static_cast<unsigned char>(c) >= 0x80U) return false;
    return true;
}

int localeCompare(std::string_view a, std::string_view b) noexcept {
    if (!isLocaleCompareExact(a) || !isLocaleCompareExact(b)) {
        const Utf16OrdinalLess less;
        if (less(a, b)) return -1;
        if (less(b, a)) return 1;
        return 0;
    }
    if (const int primary = compareLevel(a, b, weights.primary); primary != 0) return primary;
    return compareLevel(a, b, weights.tertiary);
}

} // namespace civic::js
