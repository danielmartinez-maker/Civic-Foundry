#pragma once

#include <civic/core/Error.hpp>

struct json_object;

namespace civic::projection_detail {
Result<void> canonicalCadastreRing(json_object* object, const char* name);
}
