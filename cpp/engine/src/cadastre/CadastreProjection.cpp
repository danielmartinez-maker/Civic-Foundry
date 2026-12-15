#include <civic/cadastre/CadastreProjection.hpp>

namespace civic {
Result<std::string> projectCadastre(json_object*) { return std::string{"{}"}; }
Result<CadastreHash> hashCadastre(std::string_view) { return CadastreHash{}; }
}
