#include <civic/realestate/RealEstateProjection.hpp>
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

Result<json_object*> normalize(json_object* value) {
    switch (json_object_get_type(value)) {
    case json_type_null: return static_cast<json_object*>(nullptr);
    case json_type_boolean: return json_object_new_boolean(json_object_get_boolean(value));
    case json_type_string:
        return json_object_new_string_len(json_object_get_string(value), json_object_get_string_len(value));
    case json_type_int:
    case json_type_double: {
        const double number = json_object_get_double(value);
        if (!std::isfinite(number) || std::trunc(number) != number ||
            std::abs(number) > 9007199254740991.0) {
            return std::unexpected(invalid("real estate number must be a safe integer"));
        }
        const auto result = civic::projection_detail::quantize(number, 1.0);
        if (!result) return std::unexpected(result.error());
        return json_object_new_int64(*result);
    }
    case json_type_array: {
        JsonPtr output{json_object_new_array(), &json_object_put};
        for (std::size_t index = 0; index < json_object_array_length(value); ++index) {
            auto child = normalize(json_object_array_get_idx(value, index));
            if (!child) return std::unexpected(child.error());
            json_object_array_add(output.get(), *child);
        }
        return output.release();
    }
    case json_type_object: {
        JsonPtr output{json_object_new_object(), &json_object_put};
        json_object_object_foreach(value, realestate_key, realestate_child) {
            auto child = normalize(realestate_child);
            if (!child) return std::unexpected(child.error());
            json_object_object_add(output.get(), realestate_key, *child);
        }
        return output.release();
    }
    }
    return std::unexpected(invalid("invalid real estate value"));
}

std::string_view ownerId(json_object* owner) {
    json_object* id = nullptr;
    json_object_object_get_ex(owner, "ownerId", &id);
    return {json_object_get_string(id), static_cast<std::size_t>(json_object_get_string_len(id))};
}
Result<json_object*> sortedOwners(json_object* source) {
    std::vector<json_object*> owners;
    for (std::size_t index = 0; index < json_object_array_length(source); ++index) {
        auto* owner = json_object_array_get_idx(source, index);
        if (!civic::save_v9_detail::isObject(owner)) return std::unexpected(invalid("real estate owner must be an object"));
        auto id = civic::save_v9_detail::requireField(owner, "ownerId", json_type_string);
        if (!id) return std::unexpected(id.error());
        owners.push_back(owner);
    }
    std::stable_sort(owners.begin(), owners.end(), [](json_object* left, json_object* right) {
        return civic::Utf16OrdinalLess{}(ownerId(left), ownerId(right));
    });
    JsonPtr sorted{json_object_new_array(), &json_object_put};
    for (auto* owner : owners) {
        auto normalized = normalize(owner);
        if (!normalized) return std::unexpected(normalized.error());
        json_object_array_add(sorted.get(), *normalized);
    }
    return sorted.release();
}
}

namespace civic {
Result<std::string> projectRealEstate(json_object* snapshot) {
    if (!save_v9_detail::isObject(snapshot)) return std::unexpected(invalid("real estate snapshot must be an object"));
    auto source_owners = save_v9_detail::requireField(snapshot, "owners", json_type_array);
    if (!source_owners) return std::unexpected(source_owners.error());
    auto owners = sortedOwners(*source_owners);
    if (!owners) return std::unexpected(owners.error());
    JsonPtr root{json_object_new_object(), &json_object_put};
    json_object_object_add(root.get(), "owners", *owners);
    JsonPtr ledger{json_object_new_object(), &json_object_put};
    for (const char* name : {"balances", "lastPostedTransaction", "transfers", "transferVolume", "transferTaxes"}) {
        json_object* value = nullptr;
        if (!json_object_object_get_ex(snapshot, name, &value)) return std::unexpected(invalid("missing real estate ledger field"));
        auto normalized = normalize(value);
        if (!normalized) return std::unexpected(normalized.error());
        json_object_object_add(ledger.get(), name, *normalized);
    }
    json_object_object_add(root.get(), "ledger", ledger.release());
    return projection_detail::canonicalJson(root.get());
}
Result<RealEstateHash> hashRealEstate(std::string_view projection) {
    auto hash = hashWorld(projection);
    if (!hash) return std::unexpected(hash.error());
    RealEstateHash result;
    result.value = hash->value;
    result.sections = std::move(hash->sections);
    return result;
}
}
