#pragma once

#include <civic/core/Error.hpp>

#include <cstdint>
#include <map>
#include <string>
#include <string_view>

struct json_object;

namespace civic {

struct WorldHash final {
    std::uint32_t version{2};
    std::uint64_t value{};
    std::map<std::string, std::uint64_t> sections;
};

// The input remains owned by the caller. The projection is canonical JSON.
[[nodiscard]] Result<std::string> projectWorld(json_object* snapshot);
[[nodiscard]] Result<WorldHash> hashWorld(std::string_view projection);

} // namespace civic
