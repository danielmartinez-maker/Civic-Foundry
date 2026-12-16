#pragma once

#include <civic/core/Error.hpp>
#include <cstdint>
#include <map>
#include <string>
#include <string_view>

struct json_object;

namespace civic {
struct UtilitiesHash final {
    std::uint32_t version{1};
    std::uint64_t value{};
    std::map<std::string, std::uint64_t> sections;
};
[[nodiscard]] Result<std::string> projectUtilities(json_object* snapshot);
[[nodiscard]] Result<UtilitiesHash> hashUtilities(std::string_view projection);
}
