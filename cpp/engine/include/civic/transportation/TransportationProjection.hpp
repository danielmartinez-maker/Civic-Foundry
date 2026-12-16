#pragma once

#include <civic/core/Error.hpp>
#include <cstdint>
#include <map>
#include <string>
#include <string_view>

struct json_object;

namespace civic {
struct TransportationHash final {
    std::uint32_t version{1};
    std::uint64_t value{};
    std::map<std::string, std::uint64_t> sections;
};
[[nodiscard]] Result<std::string> projectTransportation(json_object* transportation);
[[nodiscard]] Result<TransportationHash> hashTransportation(std::string_view projection);
}
