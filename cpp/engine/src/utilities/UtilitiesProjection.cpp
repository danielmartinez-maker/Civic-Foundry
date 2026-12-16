#include <civic/utilities/UtilitiesProjection.hpp>
#include <civic/core/Utf16Ordinal.hpp>
#include <civic/world/WorldProjection.hpp>
#include "../persistence/detail/SaveV9Json.hpp"
#include "../projection/CanonicalJson.hpp"
#include <json-c/json.h>

#include <algorithm>
#include <cmath>
#include <initializer_list>
#include <set>
#include <string>
#include <utility>
#include <vector>

namespace {
using civic::Result;
using civic::save_v9_detail::JsonPtr;

Result<json_object*> projectSection(json_object* source, const char* count_key) {
    auto facilities = civic::save_v9_detail::requireField(source, "facilities", json_type_array);
    if (!facilities) return std::unexpected(facilities.error());
    struct Facility { std::string id; std::int64_t count; };
    std::vector<Facility> rows;
    std::set<std::string, civic::Utf16OrdinalLess> seen;
    for (std::size_t i = 0; i < json_object_array_length(*facilities); ++i) {
        auto* row = json_object_array_get_idx(*facilities, i);
        if (!civic::save_v9_detail::isObject(row))
            return std::unexpected(civic::make_error(civic::ErrorCode::serialization_failure, "utilities facility must be an object"));
        auto id = civic::save_v9_detail::requireField(row, "facilityId", json_type_string);
        if (!id) return std::unexpected(id.error());
        const std::string identifier{json_object_get_string(*id), static_cast<std::size_t>(json_object_get_string_len(*id))};
        if (identifier.empty() || !seen.insert(identifier).second)
            return std::unexpected(civic::make_error(civic::ErrorCode::serialization_failure, "invalid or duplicate utilities facility id"));
        json_object* value = nullptr;
        if (!json_object_object_get_ex(row, count_key, &value) || !value ||
            (json_object_get_type(value) != json_type_int && json_object_get_type(value) != json_type_double))
            return std::unexpected(civic::make_error(civic::ErrorCode::serialization_failure, "utilities count has invalid type"));
        const double count = json_object_get_double(value);
        if (!std::isfinite(count) || count < 0 || count > 9007199254740991.0 || std::trunc(count) != count)
            return std::unexpected(civic::make_error(civic::ErrorCode::serialization_failure, "utilities count must be a non-negative safe integer"));
        rows.push_back({identifier, static_cast<std::int64_t>(count)});
    }
    std::ranges::sort(rows, [](const Facility& a, const Facility& b) { return civic::Utf16OrdinalLess{}(a.id, b.id); });
    JsonPtr array{json_object_new_array(), &json_object_put};
    for (const auto& row : rows) {
        auto* object = json_object_new_object();
        json_object_object_add(object, "facilityId", json_object_new_string_len(row.id.data(), static_cast<int>(row.id.size())));
        json_object_object_add(object, count_key, json_object_new_int64(row.count));
        json_object_array_add(array.get(), object);
    }
    auto* section = json_object_new_object();
    json_object_object_add(section, "facilities", array.release());
    return section;
}
}

namespace civic {
Result<std::string> projectUtilities(json_object* snapshot) {
    if (!save_v9_detail::isObject(snapshot))
        return std::unexpected(make_error(ErrorCode::serialization_failure, "utilities snapshot must be an object"));
    JsonPtr root{json_object_new_object(), &json_object_put};
    for (const auto& [name, key] : {std::pair{"waterSupply", "storageUnits"}, std::pair{"wastewater", "pendingUnits"}}) {
        auto source = save_v9_detail::requireField(snapshot, name, json_type_object);
        if (!source) return std::unexpected(source.error());
        auto section = projectSection(*source, key);
        if (!section) return std::unexpected(section.error());
        json_object_object_add(root.get(), name, *section);
    }
    return projection_detail::canonicalJson(root.get());
}
Result<UtilitiesHash> hashUtilities(std::string_view projection) {
    auto hash = hashWorld(projection);
    if (!hash) return std::unexpected(hash.error());
    UtilitiesHash result;
    result.value = hash->value;
    result.sections = std::move(hash->sections);
    return result;
}
}
