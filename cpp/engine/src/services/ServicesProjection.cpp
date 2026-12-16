#include <civic/services/ServicesProjection.hpp>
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

bool integerKey(std::string_view key) {
    for (const auto name : {"x", "y", "nextFacilityId", "nextJobId", "lastShiftTick", "staff",
                            "patients", "releaseTick", "arrivedTick", "stayTicks", "admitted",
                            "turnedAway", "createdTick", "responseStartTick", "arrivalTick",
                            "completionTick", "currentEdgeIndex", "accumulatedDelayTicks"}) {
        if (key == name) return true;
    }
    return false;
}

bool sortedById(std::string_view path) {
    return path == "facilities.facilities" || path == "vehicles.vehicles" || path == "dispatch.jobs";
}
bool sortedByFacility(std::string_view path) {
    return path == "institutions.facilities" || path == "institutions.waste.facilities" ||
           path == "institutions.healthcare.stays";
}

std::string_view textField(json_object* object, const char* key) {
    json_object* value = nullptr;
    json_object_object_get_ex(object, key, &value);
    return {json_object_get_string(value), static_cast<std::size_t>(json_object_get_string_len(value))};
}
double numberField(json_object* object, const char* key) {
    json_object* value = nullptr;
    json_object_object_get_ex(object, key, &value);
    return json_object_get_double(value);
}

Result<json_object*> normalize(json_object* value, std::string_view key, std::string_view path) {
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
            return std::unexpected(invalid("services integer must be a safe integer"));
        }
        const auto result = civic::projection_detail::quantize(number, integer ? 1.0 : 1000000.0);
        if (!result) return std::unexpected(result.error());
        return json_object_new_int64(*result);
    }
    case json_type_array: {
        std::vector<json_object*> items;
        const auto count = json_object_array_length(value);
        items.reserve(count);
        for (std::size_t index = 0; index < count; ++index) {
            auto* item = json_object_array_get_idx(value, index);
            if (sortedById(path) || sortedByFacility(path)) {
                if (!civic::save_v9_detail::isObject(item)) return std::unexpected(invalid("services sorted record must be an object"));
                const char* id_key = sortedById(path) ? "id" : "facilityId";
                auto id = civic::save_v9_detail::requireField(item, id_key, json_type_string);
                if (!id) return std::unexpected(id.error());
                if (path == "institutions.healthcare.stays") {
                    for (const char* field : {"releaseTick", "patients"}) {
                        json_object* number = nullptr;
                        if (!json_object_object_get_ex(item, field, &number) || !number ||
                            (json_object_get_type(number) != json_type_int && json_object_get_type(number) != json_type_double) ||
                            !std::isfinite(json_object_get_double(number))) {
                            return std::unexpected(invalid("services stay sort field must be a finite number"));
                        }
                    }
                }
            }
            items.push_back(item);
        }
        if (sortedById(path) || sortedByFacility(path)) {
            const char* id_key = sortedById(path) ? "id" : "facilityId";
            const bool stays = path == "institutions.healthcare.stays";
            std::stable_sort(items.begin(), items.end(), [id_key, stays](json_object* left, json_object* right) {
                const auto left_id = textField(left, id_key);
                const auto right_id = textField(right, id_key);
                const civic::Utf16OrdinalLess less;
                if (less(left_id, right_id)) return true;
                if (less(right_id, left_id)) return false;
                if (!stays) return false;
                const double left_release = numberField(left, "releaseTick");
                const double right_release = numberField(right, "releaseTick");
                if (left_release != right_release) return left_release < right_release;
                return numberField(left, "patients") < numberField(right, "patients");
            });
        }
        JsonPtr output{json_object_new_array(), &json_object_put};
        for (auto* item : items) {
            auto child = normalize(item, key, path);
            if (!child) return std::unexpected(child.error());
            json_object_array_add(output.get(), *child);
        }
        return output.release();
    }
    case json_type_object: {
        JsonPtr output{json_object_new_object(), &json_object_put};
        json_object_object_foreach(value, services_key, services_child) {
            const std::string child_path = path.empty() ? services_key : std::string{path} + "." + services_key;
            auto child = normalize(services_child, services_key, child_path);
            if (!child) return std::unexpected(child.error());
            json_object_object_add(output.get(), services_key, *child);
        }
        return output.release();
    }
    }
    return std::unexpected(invalid("invalid services value"));
}
}

namespace civic {
Result<std::string> projectServices(json_object* services) {
    if (!save_v9_detail::isObject(services)) return std::unexpected(invalid("services snapshot must be an object"));
    JsonPtr root{json_object_new_object(), &json_object_put};
    for (const char* name : {"dispatch", "facilities", "institutions", "vehicles"}) {
        auto source = save_v9_detail::requireField(services, name, json_type_object);
        if (!source) return std::unexpected(source.error());
        auto normalized = normalize(*source, name, name);
        if (!normalized) return std::unexpected(normalized.error());
        json_object_object_add(root.get(), name, *normalized);
    }
    return projection_detail::canonicalJson(root.get());
}
Result<ServicesHash> hashServices(std::string_view projection) {
    auto hash = hashWorld(projection);
    if (!hash) return std::unexpected(hash.error());
    ServicesHash result;
    result.value = hash->value;
    result.sections = std::move(hash->sections);
    return result;
}
}
