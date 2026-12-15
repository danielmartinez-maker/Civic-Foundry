#include <civic/buildings/BuildingsProjection.hpp>

namespace civic {
Result<std::string> projectBuildings(json_object* buildings) {
    (void)buildings;
    return std::string{"{}"};
}
Result<BuildingsHash> hashBuildings(std::string_view projection) {
    (void)projection;
    BuildingsHash result;
    result.sections = {{"identity", 0U}, {"lifecycle", 0U}, {"massing", 0U}};
    return result;
}
}
