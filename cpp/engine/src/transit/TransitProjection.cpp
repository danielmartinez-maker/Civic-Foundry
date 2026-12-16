#include <civic/transit/TransitProjection.hpp>
namespace civic {
Result<std::string> projectTransit(json_object*) { return std::string{"{}"}; }
Result<TransitHash> hashTransit(std::string_view) { return TransitHash{}; }
}