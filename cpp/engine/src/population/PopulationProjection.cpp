#include <civic/population/PopulationProjection.hpp>
#include <civic/core/Utf16Ordinal.hpp>
#include <civic/world/WorldProjection.hpp>
#include "../persistence/detail/SaveV9Json.hpp"
#include "../projection/CanonicalJson.hpp"
#include <json-c/json.h>

#include <algorithm>
#include <cmath>
#include <initializer_list>
#include <memory>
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
    for (const auto name : {"population", "lastSettledTick", "lastMonthTick", "savings", "debt"}) {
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
        const bool integer = integerKey(key);
        if (integer && (!std::isfinite(number) || std::trunc(number) != number ||
                        std::abs(number) > 9007199254740991.0)) {
            return std::unexpected(invalid("population integer must be a safe integer"));
        }
        const auto result = civic::projection_detail::quantize(number, integer ? 1.0 : 1000000.0);
        if (!result) return std::unexpected(result.error());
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
        json_object_object_foreach(value, population_key, population_child) {
            auto child = normalize(population_child, population_key);
            if (!child) return std::unexpected(child.error());
            json_object_object_add(output.get(), population_key, *child);
        }
        return output.release();
    }
    }
    return std::unexpected(invalid("invalid population value"));
}
std::string_view stringValue(json_object* object) {
    return {json_object_get_string(object), static_cast<std::size_t>(json_object_get_string_len(object))};
}
Result<void> sortCohorts(json_object* households) {
    auto cohorts = civic::save_v9_detail::requireField(households, "cohorts", json_type_array);
    if (!cohorts) return std::unexpected(cohorts.error());
    std::vector<json_object*> entries;
    for (std::size_t index = 0; index < json_object_array_length(*cohorts); ++index) {
        auto* entry = json_object_array_get_idx(*cohorts, index);
        if (!civic::save_v9_detail::isObject(entry)) return std::unexpected(invalid("population cohort must be an object"));
        for (const char* key : {"buildingId", "band", "tenure", "type"}) {
            auto field = civic::save_v9_detail::requireField(entry, key, json_type_string);
            if (!field) return std::unexpected(field.error());
        }
        entries.push_back(entry);
    }
    std::stable_sort(entries.begin(), entries.end(), [](json_object* left, json_object* right) {
        for (const char* key : {"buildingId", "band", "tenure", "type"}) {
            json_object* left_value = nullptr;
            json_object* right_value = nullptr;
            json_object_object_get_ex(left, key, &left_value);
            json_object_object_get_ex(right, key, &right_value);
            const auto left_text = stringValue(left_value);
            const auto right_text = stringValue(right_value);
            if (civic::Utf16OrdinalLess{}(left_text, right_text)) return true;
            if (civic::Utf16OrdinalLess{}(right_text, left_text)) return false;
        }
        return false;
    });
    auto* sorted = json_object_new_array();
    for (auto* entry : entries) json_object_array_add(sorted, json_object_get(entry));
    json_object_object_add(households, "cohorts", sorted);
    return {};
}
}

namespace civic {
Result<std::string> projectPopulation(json_object* snapshot) {
    if (!save_v9_detail::isObject(snapshot)) return std::unexpected(invalid("population snapshot must be an object"));
    JsonPtr root{json_object_new_object(), &json_object_put};
    for (const char* name : {"aggregate", "households", "lifeCycle"}) {
        auto source = save_v9_detail::requireField(snapshot, name, json_type_object);
        if (!source) return std::unexpected(source.error());
        auto normalized = normalize(*source, name);
        if (!normalized) return std::unexpected(normalized.error());
        json_object_object_add(root.get(), name, *normalized);
    }
    json_object* households = nullptr;
    json_object_object_get_ex(root.get(), "households", &households);
    auto result = sortCohorts(households);
    if (!result) return std::unexpected(result.error());
    return projection_detail::canonicalJson(root.get());
}
Result<PopulationHash> hashPopulation(std::string_view projection) {
    auto hash = hashWorld(projection);
    if (!hash) return std::unexpected(hash.error());
    PopulationHash result;
    result.value = hash->value;
    result.sections = std::move(hash->sections);
    return result;
}
}
