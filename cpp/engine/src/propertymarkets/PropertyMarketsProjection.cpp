#include <civic/propertymarkets/PropertyMarketsProjection.hpp>

namespace civic {
Result<std::string> projectPropertyMarkets(json_object*) {
    return std::string{"{}"};
}
Result<PropertyMarketsHash> hashPropertyMarkets(std::string_view) {
    return PropertyMarketsHash{};
}
}
