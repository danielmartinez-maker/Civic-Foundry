#pragma once
#include <civic/core/Error.hpp>
#include <cstdint>
#include <map>
#include <string>
#include <string_view>
struct json_object;
namespace civic {
struct TransitHash final {
    std::uint32_t version{1};
    std::uint64_t value{};
    std::map<std::string, std::uint64_t> sections;
};
[[nodiscard]] Result<std::string> projectTransit(json_object* snapshot);
[[nodiscard]] Result<TransitHash> hashTransit(std::string_view projection);
}