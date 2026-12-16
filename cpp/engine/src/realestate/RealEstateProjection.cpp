#include <civic/realestate/RealEstateProjection.hpp>

namespace civic {
Result<std::string> projectRealEstate(json_object*) {
    return std::string{"{}"};
}
Result<RealEstateHash> hashRealEstate(std::string_view) {
    return RealEstateHash{};
}
}
