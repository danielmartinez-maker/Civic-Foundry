#include <civic/world/WorldProjection.hpp>
#include <civic/core/NativeEngine.hpp>
#include "../projection/CanonicalJson.hpp"
#include <json-c/json.h>
#include <limits>
#include <memory>
#include <string>
#include <string_view>

namespace civic {
Result<std::string> projectWorld(json_object* snapshot) {
    if (!snapshot || json_object_get_type(snapshot) != json_type_object) {
        return std::unexpected(make_error(ErrorCode::serialization_failure, "world snapshot must be an object"));
    }
    return projection_detail::canonicalWorldJson(snapshot);
}

Result<WorldHash> hashWorld(std::string_view projection) {
    if (projection.size() > static_cast<std::size_t>(std::numeric_limits<int>::max())) {
        return std::unexpected(make_error(ErrorCode::serialization_failure, "world projection is too large"));
    }
    using TokenerPtr = std::unique_ptr<json_tokener, decltype(&json_tokener_free)>;
    using JsonPtr = std::unique_ptr<json_object, decltype(&json_object_put)>;
    TokenerPtr tokener{json_tokener_new(), &json_tokener_free};
    if (!tokener) return std::unexpected(make_error(ErrorCode::internal_error, "failed to allocate JSON parser"));
    JsonPtr root{json_tokener_parse_ex(tokener.get(), projection.data(), static_cast<int>(projection.size())),
                 &json_object_put};
    if (json_tokener_get_error(tokener.get()) != json_tokener_success || !root ||
        json_object_get_type(root.get()) != json_type_object ||
        json_tokener_get_parse_end(tokener.get()) != projection.size()) {
        return std::unexpected(make_error(ErrorCode::serialization_failure, "invalid world projection JSON"));
    }
    WorldHash result;
    result.value = NativeEngine::fnv1a64(projection);
    json_object_object_foreach(root.get(), name, child) {
        auto section = projection_detail::canonicalJson(child);
        if (!section) return std::unexpected(section.error());
        result.sections.emplace(name, NativeEngine::fnv1a64(*section));
    }
    return result;
}
} // namespace civic
