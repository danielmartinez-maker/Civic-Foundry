#pragma once

#include <civic/core/Error.hpp>
#include <cstdint>
#include <map>
#include <string>
#include <string_view>

struct json_object;

namespace civic {
struct HouseholdsHash final {
    std::uint32_t version{1};
    std::uint64_t value{};
    std::map<std::string, std::uint64_t> sections;
};
[[nodiscard]] Result<std::string> projectHouseholds(json_object* households);
[[nodiscard]] Result<HouseholdsHash> hashHouseholds(std::string_view projection);
}
