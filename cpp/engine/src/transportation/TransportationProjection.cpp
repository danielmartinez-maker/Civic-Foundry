#include <civic/transportation/TransportationProjection.hpp>
#include <civic/world/WorldProjection.hpp>
#include "../projection/CanonicalJson.hpp"
#include <json-c/json.h>

#include <cmath>
#include <initializer_list>
#include <memory>
#include <string_view>
#include <utility>

namespace {
using civic::Result;
using JsonPtr = std::unique_ptr<json_object, decltype(&json_object_put)>;

bool integerKey(std::string_view key) {
    for (const auto name : {"tick", "queuedTick", "lastSteppedTick", "startTick", "endTick",
                            "currentTick", "releaseTick", "costEpoch", "ordinal", "permissions",
                            "capacity", "occupied"}) {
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
            return std::unexpected(civic::make_error(civic::ErrorCode::serialization_failure,
                                                     "transportation integer must be a safe integer"));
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
        json_object_object_foreach(value, transport_key, transport_child) {
            auto child = normalize(transport_child, transport_key);
            if (!child) return std::unexpected(child.error());
            json_object_object_add(output.get(), transport_key, *child);
        }
        return output.release();
    }
    }
    return std::unexpected(civic::make_error(civic::ErrorCode::serialization_failure, "invalid transportation value"));
}
}

namespace civic {
Result<std::string> projectTransportation(json_object* snapshot) {
    if (!snapshot || json_object_get_type(snapshot) != json_type_object)
        return std::unexpected(make_error(ErrorCode::serialization_failure, "transportation snapshot must be an object"));
    JsonPtr root{json_object_new_object(), &json_object_put};
    for (const char* name : {"network", "control", "routing", "parking", "incidents"}) {
        json_object* source = nullptr;
        if (!json_object_object_get_ex(snapshot, name, &source))
            return std::unexpected(make_error(ErrorCode::serialization_failure, "transportation section required"));
        auto normalized = normalize(source, name);
        if (!normalized) return std::unexpected(normalized.error());
        json_object_object_add(root.get(), name, *normalized);
    }
    return projection_detail::canonicalJson(root.get());
}
Result<TransportationHash> hashTransportation(std::string_view projection) {
    auto hash = hashWorld(projection);
    if (!hash) return std::unexpected(hash.error());
    TransportationHash result;
    result.value = hash->value;
    result.sections = std::move(hash->sections);
    return result;
}
}
