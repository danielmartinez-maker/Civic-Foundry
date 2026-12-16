#pragma once

#include <civic/core/Error.hpp>
#include <cstdint>
#include <map>
#include <string>
#include <string_view>

struct json_object;

namespace civic {
struct ServicesHash final {
    std::uint32_t version{1};
    std::uint64_t value{};
    std::map<std::string, std::uint64_t> sections;
};
[[nodiscard]] Result<std::string> projectServices(json_object* services);
[[nodiscard]] Result<ServicesHash> hashServices(std::string_view projection);
}
