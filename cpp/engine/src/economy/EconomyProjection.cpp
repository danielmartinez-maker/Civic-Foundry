#include <civic/economy/EconomyProjection.hpp>

namespace civic {
Result<std::string> projectEconomy(json_object* /* economy */) {
    return std::string{"{}"};
}
Result<EconomyHash> hashEconomy(std::string_view /* projection */) {
    EconomyHash result;
    result.sections.emplace("accounts", 0U);
    result.sections.emplace("ledger", 0U);
    return result;
}
}
