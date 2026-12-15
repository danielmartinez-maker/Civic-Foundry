#pragma once
#include <civic/core/Error.hpp>
#include <cstdint>
#include <string>
struct json_object;
namespace civic::projection_detail {
Result<std::int64_t> quantize(double value, double scale);
Result<std::string> canonicalJson(json_object* value);
Result<std::string> canonicalWorldJson(json_object* value);
}
