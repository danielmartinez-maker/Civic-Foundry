#include <civic/utilities/UtilitiesProjection.hpp>

namespace civic {
Result<std::string> projectUtilities(json_object* /*snapshot*/) {
    return std::string{"{}"};
}
Result<UtilitiesHash> hashUtilities(std::string_view /*projection*/) {
    return UtilitiesHash{1, 0, {{"waterSupply", 0}, {"wastewater", 0}}};
}
}
