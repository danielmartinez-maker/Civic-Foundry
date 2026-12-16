#include <civic/services/ServicesProjection.hpp>

namespace civic {
Result<std::string> projectServices(json_object* /*services*/) {
    return std::string{"{}"};
}
Result<ServicesHash> hashServices(std::string_view /*projection*/) {
    ServicesHash result;
    result.sections = {{"dispatch", 0}, {"facilities", 0}, {"institutions", 0}, {"vehicles", 0}};
    return result;
}
}
