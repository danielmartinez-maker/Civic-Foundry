#include <civic/transportation/TransportationProjection.hpp>

namespace civic {
Result<std::string> projectTransportation(json_object* snapshot) {
    (void)snapshot;
    return std::string{"{}"};
}
Result<TransportationHash> hashTransportation(std::string_view projection) {
    (void)projection;
    TransportationHash result;
    for (const char* name : {"network", "control", "routing", "parking", "incidents"}) result.sections.emplace(name, 0U);
    return result;
}
}
