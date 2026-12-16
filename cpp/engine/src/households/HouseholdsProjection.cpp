#include <civic/households/HouseholdsProjection.hpp>

namespace civic {
Result<std::string> projectHouseholds(json_object*) {
    return std::string{"{}"};
}
Result<HouseholdsHash> hashHouseholds(std::string_view) {
    return HouseholdsHash{};
}
}
