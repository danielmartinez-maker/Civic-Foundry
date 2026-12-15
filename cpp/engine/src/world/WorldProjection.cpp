#include <civic/world/WorldProjection.hpp>

#include <civic/core/NativeEngine.hpp>
#include <civic/core/Utf16Ordinal.hpp>
#include "../persistence/detail/SaveV9Json.hpp"

#include <json-c/json.h>

#include <algorithm>
#include <charconv>
#include <cmath>
#include <cstdint>
#include <initializer_list>
#include <limits>
#include <memory>
#include <string>
#include <string_view>
#include <system_error>
#include <utility>
#include <vector>

namespace {
using civic::ErrorCode;
using civic::Result;

Result<void> invalid(std::string message) {
    return std::unexpected(civic::make_error(ErrorCode::serialization_failure, std::move(message)));
}

bool integerKey(std::string_view key) {
    for (const auto candidate : {"width", "height", "seed", "outletIndex", "memberCount",
                                 "upstreamAreaCells", "fromIndex", "toIndex", "receiver",
                                 "flowAccumulation", "accumulation"}) {
        if (key == candidate) return true;
    }
    return false;
}

double scaleFor(std::string_view key) {
    if (key == "slope" || key == "aspectRadians" || key == "x" || key == "y") return 100000000.0;
    if (key == "soilDepthMeters" || key == "bearingCapacityKpa" || key == "bedrockDepthMeters" ||
        key == "groundwaterDepthMeters" || key == "elevation") return 100000.0;
    return 1000000.0;
}

Result<void> appendNumber(json_object* value, std::string_view key, bool normalize, std::string& out) {
    const double number = json_object_get_double(value);
    if (!std::isfinite(number)) return invalid("world number must be finite");
    if (normalize && integerKey(key) && std::trunc(number) != number) {
        return invalid("world integer field must be an integer");
    }
    const double scaled = number * (normalize && !integerKey(key) ? scaleFor(key) : 1.0);
    constexpr double limit = 9007199254740992.0;
    if (!std::isfinite(scaled) || std::abs(scaled) > limit) {
        return invalid("world number exceeds the safe magnitude range");
    }
    const double magnitude = std::abs(scaled);
    const double whole = std::floor(magnitude);
    const double rounded = whole + (magnitude - whole >= 0.5 ? 1.0 : 0.0);
    const auto integer = static_cast<std::int64_t>(scaled < 0.0 ? -rounded : rounded);
    char buffer[32]{};
    const auto [end, error] = std::to_chars(buffer, buffer + sizeof(buffer), integer);
    if (error != std::errc{}) return invalid("world integer formatting failed");
    out.append(buffer, end);
    return {};
}

// ECMAScript JSON.stringify enumerates array-index keys numerically first.
bool arrayIndex(std::string_view key, std::uint32_t& result) {
    if (key.empty() || (key.size() > 1 && key.front() == '0')) return false;
    std::uint64_t value = 0;
    for (const char ch : key) {
        if (ch < '0' || ch > '9') return false;
        value = value * 10U + static_cast<unsigned>(ch - '0');
        if (value >= 4294967295ULL) return false;
    }
    result = static_cast<std::uint32_t>(value);
    return true;
}

bool keyLess(const std::string& left, const std::string& right) {
    std::uint32_t left_index = 0;
    std::uint32_t right_index = 0;
    const bool left_is_index = arrayIndex(left, left_index);
    const bool right_is_index = arrayIndex(right, right_index);
    if (left_is_index != right_is_index) return left_is_index;
    if (left_is_index) return left_index < right_index;
    return civic::Utf16OrdinalLess{}(left, right);
}

Result<void> appendValue(json_object* value, std::string_view key, std::string_view path,
                         bool normalize, std::string& out) {
    const auto type = json_object_get_type(value);
    switch (type) {
        case json_type_null: out += "null"; return {};
        case json_type_boolean: out += json_object_get_boolean(value) ? "true" : "false"; return {};
        case json_type_int:
        case json_type_double: return appendNumber(value, key, normalize, out);
        case json_type_string: {
            const auto length = static_cast<std::size_t>(json_object_get_string_len(value));
            civic::save_v9_detail::appendEscaped(std::string_view{json_object_get_string(value), length}, out);
            return {};
        }
        case json_type_array: {
            std::vector<json_object*> items;
            const auto count = json_object_array_length(value);
            items.reserve(count);
            for (std::size_t index = 0; index < count; ++index) {
                items.push_back(json_object_array_get_idx(value, index));
            }
            if (normalize && (path == "geography.entities" || path == "hydrology.watersheds" ||
                              path == "hydrology.channels")) {
                for (auto* item : items) {
                    json_object* id = nullptr;
                    if (!item || json_object_get_type(item) != json_type_object ||
                        !json_object_object_get_ex(item, "id", &id) || !id ||
                        json_object_get_type(id) != json_type_string) {
                        return invalid("world sorted entity requires a string id");
                    }
                }
                std::stable_sort(items.begin(), items.end(), [](json_object* left, json_object* right) {
                    json_object* left_id = nullptr;
                    json_object* right_id = nullptr;
                    json_object_object_get_ex(left, "id", &left_id);
                    json_object_object_get_ex(right, "id", &right_id);
                    const std::string_view left_text{json_object_get_string(left_id),
                        static_cast<std::size_t>(json_object_get_string_len(left_id))};
                    const std::string_view right_text{json_object_get_string(right_id),
                        static_cast<std::size_t>(json_object_get_string_len(right_id))};
                    return civic::Utf16OrdinalLess{}(left_text, right_text);
                });
            }
            out.push_back('[');
            bool first = true;
            for (auto* item : items) {
                if (!first) out.push_back(',');
                first = false;
                auto result = appendValue(item, key, path, normalize, out);
                if (!result) return result;
            }
            out.push_back(']');
            return {};
        }
        case json_type_object: {
            std::vector<std::string> keys;
            json_object_object_foreach(value, raw_key, raw_child) { (void)raw_child; keys.emplace_back(raw_key); }
            std::sort(keys.begin(), keys.end(), keyLess);
            out.push_back('{');
            bool first = true;
            for (const auto& name : keys) {
                json_object* child = nullptr;
                json_object_object_get_ex(value, name.c_str(), &child);
                if (!first) out.push_back(',');
                first = false;
                civic::save_v9_detail::appendEscaped(name, out);
                out.push_back(':');
                const std::string child_path = path.empty() ? name : std::string{path} + "." + name;
                auto result = appendValue(child, name, child_path, normalize, out);
                if (!result) return result;
            }
            out.push_back('}');
            return {};
        }
    }
    return invalid("unknown world JSON type");
}
} // namespace

namespace civic {
Result<std::string> projectWorld(json_object* snapshot) {
    if (!snapshot || json_object_get_type(snapshot) != json_type_object) {
        return std::unexpected(make_error(ErrorCode::serialization_failure, "world snapshot must be an object"));
    }
    std::string projection;
    auto result = appendValue(snapshot, "", "", true, projection);
    if (!result) return std::unexpected(result.error());
    return projection;
}

Result<WorldHash> hashWorld(std::string_view projection) {
    if (projection.size() > static_cast<std::size_t>(std::numeric_limits<int>::max())) {
        return std::unexpected(make_error(ErrorCode::serialization_failure, "world projection is too large"));
    }
    using TokenerPtr = std::unique_ptr<json_tokener, decltype(&json_tokener_free)>;
    using JsonPtr = std::unique_ptr<json_object, decltype(&json_object_put)>;
    TokenerPtr tokener{json_tokener_new(), &json_tokener_free};
    if (!tokener) return std::unexpected(make_error(ErrorCode::internal_error, "failed to allocate JSON parser"));
    JsonPtr root{json_tokener_parse_ex(tokener.get(), projection.data(), static_cast<int>(projection.size())),
                 &json_object_put};
    if (json_tokener_get_error(tokener.get()) != json_tokener_success || !root ||
        json_object_get_type(root.get()) != json_type_object ||
        json_tokener_get_parse_end(tokener.get()) != projection.size()) {
        return std::unexpected(make_error(ErrorCode::serialization_failure, "invalid world projection JSON"));
    }
    WorldHash result;
    result.value = NativeEngine::fnv1a64(projection);
    json_object_object_foreach(root.get(), name, child) {
        std::string section;
        auto serialized = appendValue(child, name, name, false, section);
        if (!serialized) return std::unexpected(serialized.error());
        result.sections.emplace(name, NativeEngine::fnv1a64(section));
    }
    return result;
}
} // namespace civic
