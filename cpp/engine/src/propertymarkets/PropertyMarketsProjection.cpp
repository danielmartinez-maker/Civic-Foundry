#include <civic/propertymarkets/PropertyMarketsProjection.hpp>
#include <civic/core/Utf16Ordinal.hpp>
#include <civic/world/WorldProjection.hpp>
#include "../persistence/detail/SaveV9Json.hpp"
#include "../projection/CanonicalJson.hpp"
#include <json-c/json.h>

#include <algorithm>
#include <cmath>
#include <cstddef>
#include <initializer_list>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

namespace {
using civic::Result;
using JsonPtr = civic::save_v9_detail::JsonPtr;
civic::Error invalid(const char* message) {
    return civic::make_error(civic::ErrorCode::serialization_failure, message);
}
bool dollarKey(std::string_view key) {
    for (const auto name : {"reservationValue", "price", "landValue", "improvementValue"}) {
        if (key == name) return true;
    }
    return false;
}
Result<json_object*> normalize(json_object* value, std::string_view key) {
    switch (json_object_get_type(value)) {
    case json_type_null: return static_cast<json_object*>(nullptr);
    case json_type_boolean: return json_object_new_boolean(json_object_get_boolean(value));
    case json_type_string:
        return json_object_new_string_len(json_object_get_string(value), json_object_get_string_len(value));
    case json_type_int:
    case json_type_double: {
        const double number = json_object_get_double(value);
        const bool dollars = dollarKey(key);
        if (!dollars && (!std::isfinite(number) || std::trunc(number) != number ||
                         std::abs(number) > 9007199254740991.0))
            return std::unexpected(invalid("property markets number must be a safe integer"));
        const auto result = civic::projection_detail::quantize(number, dollars ? 100.0 : 1.0);
        if (!result) return std::unexpected(result.error());
        if (*result < -9007199254740991LL || *result > 9007199254740991LL)
            return std::unexpected(invalid("property markets number must be a safe integer"));
        return json_object_new_int64(*result);
    }
    case json_type_array: {
        JsonPtr output{json_object_new_array(), &json_object_put};
        for (std::size_t index = 0; index < json_object_array_length(value); ++index) {
            auto child = normalize(json_object_array_get_idx(value, index), key);
            if (!child) return std::unexpected(child.error());
            json_object_array_add(output.get(), *child);
        }
        return output.release();
    }
    case json_type_object: {
        JsonPtr output{json_object_new_object(), &json_object_put};
        json_object_object_foreach(value, propertymarkets_key, propertymarkets_child) {
            auto child = normalize(propertymarkets_child, propertymarkets_key);
            if (!child) return std::unexpected(child.error());
            json_object_object_add(output.get(), propertymarkets_key, *child);
        }
        return output.release();
    }
    }
    return std::unexpected(invalid("invalid property markets value"));
}
std::string_view stringValue(json_object* value) {
    return {json_object_get_string(value), static_cast<std::size_t>(json_object_get_string_len(value))};
}
Result<void> sortArray(json_object* parent, const char* name, const char* id_key) {
    auto source = civic::save_v9_detail::requireField(parent, name, json_type_array);
    if (!source) return std::unexpected(source.error());
    std::vector<json_object*> entries;
    for (std::size_t index = 0; index < json_object_array_length(*source); ++index) {
        auto* entry = json_object_array_get_idx(*source, index);
        if (id_key) {
            if (!civic::save_v9_detail::isObject(entry)) return std::unexpected(invalid("property markets entry must be an object"));
            auto id = civic::save_v9_detail::requireField(entry, id_key, json_type_string);
            if (!id) return std::unexpected(id.error());
        } else if (!entry || json_object_get_type(entry) != json_type_string) {
            return std::unexpected(invalid("property markets id must be a string"));
        }
        entries.push_back(entry);
    }
    std::stable_sort(entries.begin(), entries.end(), [id_key](json_object* left, json_object* right) {
        if (id_key) {
            json_object* left_id = nullptr;
            json_object* right_id = nullptr;
            json_object_object_get_ex(left, id_key, &left_id);
            json_object_object_get_ex(right, id_key, &right_id);
            return civic::Utf16OrdinalLess{}(stringValue(left_id), stringValue(right_id));
        }
        return civic::Utf16OrdinalLess{}(stringValue(left), stringValue(right));
    });
    JsonPtr sorted{json_object_new_array(), &json_object_put};
    for (auto* entry : entries) json_object_array_add(sorted.get(), json_object_get(entry));
    json_object_object_add(parent, name, sorted.release());
    return {};
}
}

namespace civic {
Result<std::string> projectPropertyMarkets(json_object* snapshot) {
    if (!save_v9_detail::isObject(snapshot)) return std::unexpected(invalid("property markets snapshot must be an object"));
    JsonPtr root{json_object_new_object(), &json_object_put};
    for (const char* name : {"property", "markets"}) {
        auto source = save_v9_detail::requireField(snapshot, name, json_type_object);
        if (!source) return std::unexpected(source.error());
        auto normalized = normalize(*source, name);
        if (!normalized) return std::unexpected(normalized.error());
        json_object_object_add(root.get(), name, *normalized);
    }
    json_object* property = nullptr;
    json_object* markets = nullptr;
    json_object_object_get_ex(root.get(), "property", &property);
    json_object_object_get_ex(root.get(), "markets", &markets);
    auto sorted_holdings = sortArray(property, "holdings", "parcelId");
    if (!sorted_holdings) return std::unexpected(sorted_holdings.error());
    auto sorted_listings = sortArray(markets, "listings", "buildingId");
    if (!sorted_listings) return std::unexpected(sorted_listings.error());
    auto transactions = save_v9_detail::requireField(property, "transactions", json_type_array);
    if (!transactions) return std::unexpected(transactions.error());
    for (std::size_t index = 0; index < json_object_array_length(*transactions); ++index) {
        auto* transaction = json_object_array_get_idx(*transactions, index);
        if (!save_v9_detail::isObject(transaction)) return std::unexpected(invalid("property transaction must be an object"));
        auto sorted_ids = sortArray(transaction, "parcelIds", nullptr);
        if (!sorted_ids) return std::unexpected(sorted_ids.error());
    }
    return projection_detail::canonicalJson(root.get());
}
Result<PropertyMarketsHash> hashPropertyMarkets(std::string_view projection) {
    auto hash = hashWorld(projection);
    if (!hash) return std::unexpected(hash.error());
    PropertyMarketsHash result;
    result.value = hash->value;
    result.sections = std::move(hash->sections);
    return result;
}
}
