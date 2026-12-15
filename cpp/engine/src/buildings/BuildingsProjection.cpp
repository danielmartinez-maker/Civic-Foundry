#include <civic/buildings/BuildingsProjection.hpp>
#include <civic/core/Utf16Ordinal.hpp>
#include <civic/world/WorldProjection.hpp>
#include "../projection/CanonicalJson.hpp"
#include "../cadastre/CadastreGeometry.hpp"
#include <json-c/json.h>

#include <algorithm>
#include <cmath>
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
bool integerKey(std::string_view key) {
    for (const auto name : {"stories", "yearBuilt", "level", "lastMajorRenovationTick", "approvalTick",
                            "startedTick", "completionTick", "residentialUnits", "jobs", "hotelRooms"}) {
        if (key == name) return true;
    }
    return false;
}
// Build a detached value so no input state is ever modified.
Result<json_object*> normalize(json_object* value, std::string_view key) {
    switch (json_object_get_type(value)) {
    case json_type_null: return static_cast<json_object*>(nullptr);
    case json_type_boolean: return json_object_new_boolean(json_object_get_boolean(value));
    case json_type_string:
        return json_object_new_string_len(json_object_get_string(value), json_object_get_string_len(value));
    case json_type_int:
    case json_type_double: {
        const double number = json_object_get_double(value);
        const bool integer = integerKey(key);
        if (integer && (!std::isfinite(number) || std::trunc(number) != number ||
                        std::abs(number) > 9007199254740991.0)) {
            return std::unexpected(invalid("building integer must be a safe integer"));
        }
        const auto result = civic::projection_detail::quantize(number, integer ? 1.0 : 1000000.0);
        if (!result) return std::unexpected(result.error());
        return json_object_new_int64(*result);
    }
    case json_type_array: {
        JsonPtr output{json_object_new_array(), &json_object_put};
        for (std::size_t i = 0; i < json_object_array_length(value); ++i) {
            auto child = normalize(json_object_array_get_idx(value, i), key);
            if (!child) return std::unexpected(child.error());
            json_object_array_add(output.get(), *child);
        }
        return output.release();
    }
    case json_type_object: {
        JsonPtr output{json_object_new_object(), &json_object_put};
        json_object_object_foreach(value, normalize_key, normalize_child) {
            auto child = normalize(normalize_child, normalize_key);
            if (!child) return std::unexpected(child.error());
            json_object_object_add(output.get(), normalize_key, *child);
        }
        return output.release();
    }
    }
    return std::unexpected(invalid("invalid building value"));
}
Result<void> copyFields(json_object* target, json_object* building,
                        std::initializer_list<const char*> names) {
    for (const char* name : names) {
        json_object* source = nullptr;
        if (!json_object_object_get_ex(building, name, &source)) continue;
        auto normalized = normalize(source, name);
        if (!normalized) return std::unexpected(normalized.error());
        json_object_object_add(target, name, *normalized);
    }
    return {};
}
Result<void> sortStrings(json_object* object, const char* name, bool validate) {
    auto* array = field(object, name);
    if (!array || json_object_get_type(array) != json_type_array ||
        (validate && json_object_array_length(array) == 0U)) {
        return std::unexpected(invalid("building references required"));
    }
    std::vector<json_object*> values;
    std::set<std::string> seen;
    for (std::size_t i = 0; i < json_object_array_length(array); ++i) {
        auto* item = json_object_array_get_idx(array, i);
        if (!item || json_object_get_type(item) != json_type_string) return std::unexpected(invalid("building reference must be string"));
        const auto value = text(item);
        if (validate && (!civic::utf16_detail::validUtf8AndHasNonEcmaTrimCodePoint(value) ||
                         !seen.emplace(value).second)) return std::unexpected(invalid("invalid building parcel ids"));
        values.push_back(item);
    }
    std::stable_sort(values.begin(), values.end(), [](json_object* left, json_object* right) {
        return civic::Utf16OrdinalLess{}(text(left), text(right));
    });
    auto* sorted = json_object_new_array();
    for (auto* item : values) json_object_array_add(sorted, json_object_get(item));
    json_object_object_add(object, name, sorted);
    return {};
}
}

namespace civic {
Result<std::string> projectBuildings(json_object* buildings) {
    if (!buildings || json_object_get_type(buildings) != json_type_array)
        return std::unexpected(invalid("buildings snapshot must be an array"));
    std::vector<json_object*> items;
    std::set<std::string> ids;
    for (std::size_t i = 0; i < json_object_array_length(buildings); ++i) {
        auto* item = json_object_array_get_idx(buildings, i);
        auto* id = field(item, "id");
        if (!id || json_object_get_type(id) != json_type_string ||
            !utf16_detail::validUtf8AndHasNonEcmaTrimCodePoint(text(id)) || !ids.emplace(text(id)).second)
            return std::unexpected(invalid("invalid or duplicate building id"));
        items.push_back(item);
    }
    std::stable_sort(items.begin(), items.end(), [](json_object* left, json_object* right) {
        return Utf16OrdinalLess{}(text(field(left, "id")), text(field(right, "id")));
    });
    JsonPtr root{json_object_new_object(), &json_object_put};
    auto* identities = json_object_new_array();
    auto* massings = json_object_new_array();
    auto* lifecycles = json_object_new_array();
    json_object_object_add(root.get(), "identity", identities);
    json_object_object_add(root.get(), "massing", massings);
    json_object_object_add(root.get(), "lifecycle", lifecycles);
    for (auto* item : items) {
        JsonPtr identity{json_object_new_object(), &json_object_put};
        JsonPtr massing{json_object_new_object(), &json_object_put};
        JsonPtr lifecycle{json_object_new_object(), &json_object_put};
        auto result = copyFields(identity.get(), item, {"id", "parcelIds", "typologyId", "developerId", "ownerId", "yearBuilt"});
        if (!result) return std::unexpected(result.error());
        result = sortStrings(identity.get(), "parcelIds", true);
        if (!result) return std::unexpected(result.error());
        result = copyFields(massing.get(), item, {"id", "grossFloorAreaM2", "usableFloorAreaM2", "heightMeters", "stories", "realizedFAR", "coverageRatio", "floors", "entitlement", "projectCost"});
        if (!result) return std::unexpected(result.error());
        auto* entitlement = field(massing.get(), "entitlement");
        result = sortStrings(entitlement, "approvedUses", false);
        if (!result) return std::unexpected(result.error());
        auto* footprint = field(item, "footprint");
        if (!footprint) return std::unexpected(invalid("building footprint required"));
        json_object* footprint_copy = nullptr;
        if (json_object_deep_copy(footprint, &footprint_copy, nullptr) != 0 || !footprint_copy)
            return std::unexpected(invalid("building footprint copy failed"));
        json_object_object_add(massing.get(), "footprint", footprint_copy);
        result = projection_detail::canonicalCadastreRing(massing.get(), "footprint");
        if (!result) return std::unexpected(result.error());
        result = copyFields(lifecycle.get(), item, {"id", "status", "lifecycle", "project"});
        if (!result) return std::unexpected(result.error());
        json_object_array_add(identities, identity.release());
        json_object_array_add(massings, massing.release());
        json_object_array_add(lifecycles, lifecycle.release());
    }
    return projection_detail::canonicalJson(root.get());
}
Result<BuildingsHash> hashBuildings(std::string_view projection) {
    auto hash = hashWorld(projection);
    if (!hash) return std::unexpected(hash.error());
    BuildingsHash result;
    result.value = hash->value;
    result.sections = std::move(hash->sections);
    return result;
}
}
