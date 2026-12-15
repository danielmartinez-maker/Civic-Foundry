#include <civic/cadastre/CadastreProjection.hpp>
#include <civic/core/Utf16Ordinal.hpp>
#include <civic/world/WorldProjection.hpp>
#include "../projection/CanonicalJson.hpp"
#include "CadastreGeometry.hpp"
#include <json-c/json.h>

#include <algorithm>
#include <cstdint>
#include <initializer_list>
#include <memory>
#include <set>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

namespace {
using civic::Result;
using JsonPtr = std::unique_ptr<json_object, decltype(&json_object_put)>;

civic::Error invalid(const char* message) {
    return civic::make_error(civic::ErrorCode::serialization_failure, message);
}
json_object* field(json_object* object, const char* name) {
    json_object* value = nullptr;
    if (!object || json_object_get_type(object) != json_type_object ||
        !json_object_object_get_ex(object, name, &value)) return nullptr;
    return value;
}
std::string_view text(json_object* value) {
    return {json_object_get_string(value), static_cast<std::size_t>(json_object_get_string_len(value))};
}
Result<void> number(json_object* object, const char* name, double scale) {
    auto* value = field(object, name);
    if (!value || (json_object_get_type(value) != json_type_int && json_object_get_type(value) != json_type_double))
        return std::unexpected(invalid("cadastre number required"));
    auto normalized = civic::projection_detail::quantize(json_object_get_double(value), scale);
    if (!normalized) return std::unexpected(normalized.error());
    json_object_object_add(object, name, json_object_new_int64(*normalized));
    return {};
}
Result<void> point(json_object* value) {
    auto x = number(value, "x", 1000000.0);
    if (!x) return x;
    auto y = number(value, "y", 1000000.0);
    if (!y) return y;
    std::vector<std::string> extra;
    json_object_object_foreach(value, point_key, point_child) {
        (void)point_child;
        if (std::string_view{point_key} != "x" && std::string_view{point_key} != "y") extra.emplace_back(point_key);
    }
    for (const auto& key : extra) json_object_object_del(value, key.c_str());
    return {};
}
struct Point { std::int64_t x; std::int64_t y; json_object* value; };

// Sum signed products as base-2^16 unsigned limbs; this matches BigInt area
// without overflow or reliance on compiler-specific 128-bit integer types.
using Limbs = std::vector<std::uint32_t>;
void addProduct(Limbs& result, std::uint64_t a, std::uint64_t b) {
    for (std::size_t i = 0; i < 4U; ++i) {
        const auto left = static_cast<std::uint32_t>((a >> (i * 16U)) & 0xffffU);
        std::uint64_t carry = 0;
        for (std::size_t j = 0; j < 4U; ++j) {
            const auto right = static_cast<std::uint32_t>((b >> (j * 16U)) & 0xffffU);
            const auto index = i + j;
            if (result.size() <= index) result.resize(index + 1U);
            const std::uint64_t sum = static_cast<std::uint64_t>(left) * right + result[index] + carry;
            result[index] = static_cast<std::uint32_t>(sum & 0xffffU);
            carry = sum >> 16U;
        }
        std::size_t index = i + 4U;
        while (carry != 0U) {
            if (result.size() <= index) result.resize(index + 1U);
            const std::uint64_t sum = result[index] + carry;
            result[index] = static_cast<std::uint32_t>(sum & 0xffffU);
            carry = sum >> 16U;
            ++index;
        }
    }
}
void term(Limbs& positive, Limbs& negative, std::int64_t a, std::int64_t b, bool subtract) {
    const bool negative_term = ((a < 0) != (b < 0)) != subtract;
    const auto abs_a = static_cast<std::uint64_t>(a < 0 ? -a : a);
    const auto abs_b = static_cast<std::uint64_t>(b < 0 ? -b : b);
    addProduct(negative_term ? negative : positive, abs_a, abs_b);
}
int areaSign(const std::vector<Point>& points) {
    Limbs positive, negative;
    for (std::size_t i = 0; i < points.size(); ++i) {
        const auto& a = points[i];
        const auto& b = points[(i + 1U) % points.size()];
        term(positive, negative, a.x, b.y, false);
        term(positive, negative, b.x, a.y, true);
    }
    while (!positive.empty() && positive.back() == 0U) positive.pop_back();
    while (!negative.empty() && negative.back() == 0U) negative.pop_back();
    if (positive.size() != negative.size()) return positive.size() < negative.size() ? -1 : 1;
    for (std::size_t i = positive.size(); i > 0U; --i) {
        if (positive[i - 1U] != negative[i - 1U]) return positive[i - 1U] < negative[i - 1U] ? -1 : 1;
    }
    return 0;
}
Result<void> ring(json_object* object, const char* name) {
    auto* input = field(object, name);
    if (!input || json_object_get_type(input) != json_type_array) return std::unexpected(invalid("cadastre ring required"));
    std::vector<Point> points;
    std::set<std::pair<std::int64_t, std::int64_t>> distinct;
    const auto count = json_object_array_length(input);
    for (std::size_t i = 0; i < count; ++i) {
        auto* item = json_object_array_get_idx(input, i);
        auto normalized = point(item);
        if (!normalized) return normalized;
        const auto x = json_object_get_int64(field(item, "x"));
        const auto y = json_object_get_int64(field(item, "y"));
        points.push_back({x, y, item});
    }
    if (points.size() > 1U && points.front().x == points.back().x && points.front().y == points.back().y)
        points.pop_back();
    for (const auto& p : points) distinct.emplace(p.x, p.y);
    if (distinct.size() < 3U) return std::unexpected(invalid("cadastre ring has fewer than three distinct vertices"));
    const int sign = areaSign(points);
    if (sign == 0) return std::unexpected(invalid("cadastre ring has zero area"));
    if (sign < 0) std::reverse(points.begin(), points.end());
    const auto first = std::min_element(points.begin(), points.end(), [](const Point& a, const Point& b) {
        return a.x < b.x || (a.x == b.x && a.y < b.y);
    });
    std::rotate(points.begin(), first, points.end());
    auto* output = json_object_new_array();
    for (const auto& p : points) json_object_array_add(output, json_object_get(p.value));
    json_object_object_add(object, name, output);
    return {};
}
Result<void> sortStrings(json_object* object, const char* name) {
    auto* input = field(object, name);
    if (!input || json_object_get_type(input) != json_type_array) return std::unexpected(invalid("cadastre references required"));
    std::vector<json_object*> values;
    const auto count = json_object_array_length(input);
    for (std::size_t i = 0; i < count; ++i) {
        auto* item = json_object_array_get_idx(input, i);
        if (!item || json_object_get_type(item) != json_type_string) return std::unexpected(invalid("cadastre reference must be string"));
        values.push_back(item);
    }
    std::stable_sort(values.begin(), values.end(), [](json_object* a, json_object* b) { return civic::Utf16OrdinalLess{}(text(a), text(b)); });
    auto* output = json_object_new_array();
    for (auto* item : values) json_object_array_add(output, json_object_get(item));
    json_object_object_add(object, name, output);
    return {};
}
Result<void> transform(json_object* item, std::string_view section) {
    if (section == "nodes") return point(field(item, "point"));
    if (section == "blocks" || section == "parcels") {
        auto result = ring(item, "boundary");
        if (!result) return result;
    }
    if (section == "parcels") {
        auto result = number(item, "areaM2", 1000000.0);
        if (!result) return result;
        result = point(field(item, "centroid"));
        if (!result) return result;
    }
    if (section == "lineage") {
        auto result = number(item, "tick", 1.0);
        if (!result) return result;
    }
    if (section == "easements") {
        auto* geometry = field(item, "geometry");
        if (!geometry || json_object_get_type(geometry) != json_type_array) return std::unexpected(invalid("cadastre geometry required"));
        for (std::size_t i = 0; i < json_object_array_length(geometry); ++i) {
            auto result = point(json_object_array_get_idx(geometry, i));
            if (!result) return result;
        }
    }
    std::vector<const char*> names;
    if (section == "blocks") names = {"parcelIds", "roadEdgeIds"};
    if (section == "parcels") names = {"boundaryEdgeIds", "frontageEdgeIds", "accessEdgeIds", "historicalParentIds"};
    if (section == "easements") names = {"parcelIds"};
    if (section == "lineage") names = {"sourceParcelIds", "resultingParcelIds"};
    for (const char* name : names) {
        auto result = sortStrings(item, name);
        if (!result) return result;
    }
    return {};
}
} // namespace

namespace civic::projection_detail {
Result<void> canonicalCadastreRing(json_object* object, const char* name) {
    return ring(object, name);
}
}

namespace civic {
Result<std::string> projectCadastre(json_object* snapshot) {
    if (!snapshot || json_object_get_type(snapshot) != json_type_object) return std::unexpected(invalid("cadastre snapshot must be an object"));
    JsonPtr root{json_object_new_object(), &json_object_put};
    for (const char* section : {"nodes", "edges", "blocks", "parcels", "easements", "lineage"}) {
        auto* input = field(snapshot, section);
        if (!input || json_object_get_type(input) != json_type_array) return std::unexpected(invalid("cadastre section required"));
        JsonPtr copy{nullptr, &json_object_put};
        json_object* cloned = nullptr;
        if (json_object_deep_copy(input, &cloned, nullptr) != 0 || !cloned) return std::unexpected(invalid("cadastre copy failed"));
        copy.reset(cloned);
        std::vector<json_object*> items;
        for (std::size_t i = 0; i < json_object_array_length(copy.get()); ++i) {
            auto* item = json_object_array_get_idx(copy.get(), i);
            auto* id = field(item, "id");
            if (!id || json_object_get_type(id) != json_type_string) return std::unexpected(invalid("cadastre id required"));
            auto result = transform(item, section);
            if (!result) return std::unexpected(result.error());
            items.push_back(item);
        }
        std::stable_sort(items.begin(), items.end(), [](json_object* a, json_object* b) {
            return Utf16OrdinalLess{}(text(field(a, "id")), text(field(b, "id")));
        });
        auto* output = json_object_new_array();
        for (auto* item : items) json_object_array_add(output, json_object_get(item));
        json_object_object_add(root.get(), section, output);
    }
    return projection_detail::canonicalJson(root.get());
}
Result<CadastreHash> hashCadastre(std::string_view projection) {
    auto hash = hashWorld(projection);
    if (!hash) return std::unexpected(hash.error());
    CadastreHash result;
    result.value = hash->value;
    result.sections = std::move(hash->sections);
    return result;
}
} // namespace civic
