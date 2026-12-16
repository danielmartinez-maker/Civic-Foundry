#include <civic/households/HouseholdsProjection.hpp>
#include <civic/population/PopulationProjection.hpp>
#include <civic/world/WorldProjection.hpp>
#include "../persistence/detail/SaveV9Json.hpp"
#include "../projection/CanonicalJson.hpp"
#include <json-c/json.h>

#include <utility>

namespace civic {
Result<std::string> projectHouseholds(json_object* snapshot) {
    using save_v9_detail::JsonPtr;
    if (!save_v9_detail::isObject(snapshot))
        return std::unexpected(make_error(ErrorCode::serialization_failure, "households snapshot must be an object"));
    auto households = save_v9_detail::requireField(snapshot, "households", json_type_object);
    if (!households) return std::unexpected(households.error());
    auto life_cycle = save_v9_detail::requireField(snapshot, "lifeCycle", json_type_object);
    if (!life_cycle) return std::unexpected(life_cycle.error());
    json_object* people = nullptr;
    if (!json_object_object_get_ex(snapshot, "people", &people) || !people ||
        (json_object_get_type(people) != json_type_int && json_object_get_type(people) != json_type_double))
        return std::unexpected(make_error(ErrorCode::serialization_failure, "people has invalid type"));
    auto normalized_people = projection_detail::quantize(json_object_get_double(people), 1000000.0);
    if (!normalized_people) return std::unexpected(normalized_people.error());

    JsonPtr population{json_object_new_object(), &json_object_put};
    json_object_object_add(population.get(), "aggregate", json_object_new_object());
    json_object_object_add(population.get(), "households", json_object_get(*households));
    json_object_object_add(population.get(), "lifeCycle", json_object_get(*life_cycle));
    auto projected = projectPopulation(population.get());
    if (!projected) return std::unexpected(projected.error());
    JsonPtr root{json_tokener_parse(projected->c_str()), &json_object_put};
    if (!root) return std::unexpected(make_error(ErrorCode::serialization_failure, "invalid population projection"));
    json_object_object_del(root.get(), "aggregate");
    json_object_object_add(root.get(), "people", json_object_new_int64(*normalized_people));
    return projection_detail::canonicalJson(root.get());
}

Result<HouseholdsHash> hashHouseholds(std::string_view projection) {
    auto hash = hashWorld(projection);
    if (!hash) return std::unexpected(hash.error());
    HouseholdsHash result;
    result.value = hash->value;
    result.sections = std::move(hash->sections);
    return result;
}
}
