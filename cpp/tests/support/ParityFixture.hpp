#pragma once

// Loads TypeScript-oracle fixtures produced by
// scripts/cpp/native-parity-fixtures.mjs (cpp/tests/fixtures/parity).

#include <bit>
#include <cmath>
#include <cstdint>
#include <memory>
#include <stdexcept>
#include <string>
#include <string_view>

#include <json-c/json.h>

namespace civic::test {

struct JsonDeleter {
    void operator()(json_object* object) const noexcept { json_object_put(object); }
};

class Fixture final {
public:
    explicit Fixture(std::string_view name) {
        const std::string path = std::string(CIVIC_PARITY_FIXTURE_DIR) + "/" + std::string(name);
        root_.reset(json_object_from_file(path.c_str()));
        if (!root_) throw std::runtime_error("cannot load parity fixture " + path);
    }
    [[nodiscard]] json_object* root() const noexcept { return root_.get(); }
private:
    std::unique_ptr<json_object, JsonDeleter> root_;
};

[[nodiscard]] inline json_object* member(json_object* object, const char* key) {
    json_object* value = nullptr;
    if (!json_object_object_get_ex(object, key, &value)) throw std::runtime_error(std::string("fixture member missing: ") + key);
    return value;
}

[[nodiscard]] inline bool hasMember(json_object* object, const char* key) {
    return json_object_object_get_ex(object, key, nullptr) != 0;
}

[[nodiscard]] inline std::size_t length(json_object* array) { return json_object_array_length(array); }
[[nodiscard]] inline json_object* at(json_object* array, std::size_t index) { return json_object_array_get_idx(array, index); }

[[nodiscard]] inline double number(json_object* value) { return json_object_get_double(value); }
[[nodiscard]] inline std::int64_t integer(json_object* value) { return json_object_get_int64(value); }
[[nodiscard]] inline bool boolean(json_object* value) { return json_object_get_boolean(value) != 0; }
[[nodiscard]] inline std::string string(json_object* value) {
    return {json_object_get_string(value), static_cast<std::size_t>(json_object_get_string_len(value))};
}
[[nodiscard]] inline bool isNull(json_object* value) { return value == nullptr || json_object_get_type(value) == json_type_null; }

// Doubles serialized as IEEE-754 bit patterns (16 hex digits).
[[nodiscard]] inline double bitsToDouble(json_object* value) {
    return std::bit_cast<double>(static_cast<std::uint64_t>(std::stoull(json_object_get_string(value), nullptr, 16)));
}
[[nodiscard]] inline std::uint64_t doubleBits(double value) { return std::bit_cast<std::uint64_t>(value); }

// JSON cannot carry -0 or NaN, so world fixtures compare finite values with ==.
[[nodiscard]] inline bool sameNumber(double expected, double actual) {
    return expected == actual || (std::isnan(expected) && std::isnan(actual));
}

} // namespace civic::test
