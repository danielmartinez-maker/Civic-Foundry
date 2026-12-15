#include <civic/world/WorldProjection.hpp>

#include <initializer_list>

namespace civic {

Result<std::string> projectWorld(json_object* snapshot) {
    (void)snapshot;
    return std::string{"{}"};
}

Result<WorldHash> hashWorld(std::string_view projection) {
    (void)projection;
    WorldHash result;
    for (const char* section : {"config", "geography", "hydrology", "lastFloodResult",
                                "legacyCompatibility", "mode", "scenarioId", "seed", "terrain"}) {
        result.sections.emplace(section, 0);
    }
    return result;
}

} // namespace civic
