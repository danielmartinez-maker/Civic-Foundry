#include <civic/transit/TransitProjection.hpp>
#include <civic/world/WorldProjection.hpp>
#include "../persistence/detail/SaveV9Json.hpp"
#include "../projection/CanonicalJson.hpp"
#include <json-c/json.h>

#include <cstddef>
#include <initializer_list>
#include <string>
#include <string_view>
#include <utility>

namespace {
using civic::Result;
using JsonPtr = civic::save_v9_detail::JsonPtr;

Result<json_object*> normalize(json_object* value) {
    switch (json_object_get_type(value)) {
    case json_type_null: return static_cast<json_object*>(nullptr);
    case json_type_boolean: return json_object_new_boolean(json_object_get_boolean(value));
    case json_type_string:
        return json_object_new_string_len(json_object_get_string(value), json_object_get_string_len(value));
    case json_type_int:
    case json_type_double: {
        const auto number = civic::projection_detail::quantize(json_object_get_double(value), 1000000.0);
        if (!number) return std::unexpected(number.error());
        return json_object_new_int64(*number);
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
        json_object_object_foreach(value, transit_key, transit_child) {
            auto child = normalize(transit_child);
            if (!child) return std::unexpected(child.error());
            json_object_object_add(output.get(), transit_key, *child);
        }
        return output.release();
    }
    }
    return std::unexpected(civic::make_error(civic::ErrorCode::serialization_failure, "invalid transit value"));
}
}

namespace civic {
Result<std::string> projectTransit(json_object* snapshot) {
    if (!save_v9_detail::isObject(snapshot)) {
        return std::unexpected(make_error(ErrorCode::serialization_failure, "transit snapshot must be an object"));
    }
    JsonPtr root{json_object_new_object(), &json_object_put};
    for (const char* name : {"fleet", "network", "operations"}) {
        auto source = save_v9_detail::requireField(snapshot, name, json_type_object);
        if (!source) return std::unexpected(source.error());
        auto normalized = normalize(*source);
        if (!normalized) return std::unexpected(normalized.error());
        json_object_object_add(root.get(), name, *normalized);
    }
    return projection_detail::canonicalJson(root.get());
}
Result<TransitHash> hashTransit(std::string_view projection) {
    auto hash = hashWorld(projection);
    if (!hash) return std::unexpected(hash.error());
    TransitHash result;
    result.value = hash->value;
    result.sections = std::move(hash->sections);
    return result;
}
}
