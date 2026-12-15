#include "CanonicalJson.hpp"
#include <civic/core/Utf16Ordinal.hpp>
#include "../persistence/detail/SaveV9Json.hpp"
#include <json-c/json.h>
#include <algorithm>
#include <charconv>
#include <cmath>
#include <cstdint>
#include <initializer_list>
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
    auto quantized = civic::projection_detail::quantize(number, normalize && !integerKey(key) ? scaleFor(key) : 1.0);
    if (!quantized) return std::unexpected(quantized.error());
    const auto integer = *quantized;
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

namespace civic::projection_detail {
Result<std::int64_t> quantize(double number, double scale) {
    const double scaled = number * scale;
    constexpr double limit = 9007199254740992.0;
    if (!std::isfinite(scaled) || std::abs(scaled) > limit) {
        return std::unexpected(make_error(ErrorCode::serialization_failure, "number exceeds safe magnitude range"));
    }
    const double magnitude = std::abs(scaled);
    const double whole = std::floor(magnitude);
    const double rounded = whole + (magnitude - whole >= 0.5 ? 1.0 : 0.0);
    return static_cast<std::int64_t>(scaled < 0.0 ? -rounded : rounded);
}
Result<std::string> canonicalJson(json_object* value) {
    std::string out;
    auto result = appendValue(value, "", "", false, out);
    if (!result) return std::unexpected(result.error());
    return out;
}
Result<std::string> canonicalWorldJson(json_object* value) {
    std::string out;
    auto result = appendValue(value, "", "", true, out);
    if (!result) return std::unexpected(result.error());
    return out;
}
} // namespace civic::projection_detail

