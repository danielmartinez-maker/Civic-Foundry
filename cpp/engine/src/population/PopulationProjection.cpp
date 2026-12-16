#include <civic/population/PopulationProjection.hpp>
#include "../projection/CanonicalJson.hpp"
#include <json-c/json.h>

namespace civic {
Result<std::string> projectPopulation(json_object* snapshot) {
    return projection_detail::canonicalJson(snapshot);
}
Result<PopulationHash> hashPopulation(std::string_view) {
    PopulationHash result;
    result.sections = {{"aggregate", 0}, {"households", 0}, {"lifeCycle", 0}};
    return result;
}
}
