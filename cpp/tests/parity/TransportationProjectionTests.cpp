#include <civic/transportation/TransportationProjection.hpp>
#include <gtest/gtest.h>
#include <json-c/json.h>

#include <cstddef>
#include <initializer_list>
#include <memory>
#include <limits>
#include <string>

namespace {
using JsonPtr = std::unique_ptr<json_object, decltype(&json_object_put)>;
}

TEST(TransportationProjection, MatchesTypeScriptFixtureHashes) {
    const std::string directory{CIVIC_PRISM_TRANSPORTATION_FIXTURE_DIR};
    JsonPtr inputs{json_object_from_file((directory + "/inputs.json").c_str()), &json_object_put};
    JsonPtr hashes{json_object_from_file((directory + "/hashes.json").c_str()), &json_object_put};
    ASSERT_NE(inputs, nullptr);
    ASSERT_NE(hashes, nullptr);
    for (const char* name : {"initial", "afterTraffic"}) {
        SCOPED_TRACE(name);
        json_object* snapshot = nullptr;
        json_object* expected = nullptr;
        ASSERT_TRUE(json_object_object_get_ex(inputs.get(), name, &snapshot));
        ASSERT_TRUE(json_object_object_get_ex(hashes.get(), name, &expected));
        const auto projection = civic::projectTransportation(snapshot);
        ASSERT_TRUE(projection.has_value());
        const auto actual = civic::hashTransportation(*projection);
        ASSERT_TRUE(actual.has_value());
        EXPECT_EQ(actual->version, 1U);
        json_object* total = nullptr;
        ASSERT_TRUE(json_object_object_get_ex(expected, "value", &total));
        EXPECT_EQ(std::to_string(actual->value), json_object_get_string(total));
        EXPECT_EQ(actual->sections.size() + 1U,
                  static_cast<std::size_t>(json_object_object_length(expected)));
        for (const auto& [section, hash] : actual->sections) {
            json_object* expected_section = nullptr;
            ASSERT_TRUE(json_object_object_get_ex(expected, section.c_str(), &expected_section));
            EXPECT_EQ(std::to_string(hash), json_object_get_string(expected_section));
        }
    }
}

TEST(TransportationProjection, RejectsFractionalAndUnsafeIntegerFields) {
    JsonPtr input{json_tokener_parse(R"({"network":{},"control":{},"routing":{},"parking":{},"incidents":{}})"), &json_object_put};
    ASSERT_NE(input, nullptr);
    json_object* network = nullptr;
    ASSERT_TRUE(json_object_object_get_ex(input.get(), "network", &network));
    for (const char* key : {"tick", "queuedTick", "lastSteppedTick", "startTick", "endTick", "currentTick",
                            "releaseTick", "costEpoch", "ordinal", "permissions", "capacity", "occupied"}) {
        for (const double value : {1.5, 9007199254740992.0}) {
            SCOPED_TRACE(key);
            json_object_object_add(network, key, json_object_new_double(value));
            EXPECT_FALSE(civic::projectTransportation(input.get()).has_value());
        }
        json_object_object_del(network, key);
    }
}

TEST(TransportationProjection, QuantizesWithoutMutatingInput) {
    JsonPtr input{json_tokener_parse(R"({"network":{"positive":0.0000005,"negative":-0.0000005,"tick":4},"control":{},"routing":{},"parking":{},"incidents":{}})"), &json_object_put};
    ASSERT_NE(input, nullptr);
    const std::string before{json_object_to_json_string_ext(input.get(), JSON_C_TO_STRING_PLAIN)};
    const auto projection = civic::projectTransportation(input.get());
    ASSERT_TRUE(projection.has_value());
    EXPECT_EQ(before, json_object_to_json_string_ext(input.get(), JSON_C_TO_STRING_PLAIN));
    JsonPtr result{json_tokener_parse(projection->c_str()), &json_object_put};
    ASSERT_NE(result, nullptr);
    json_object* network = nullptr;
    ASSERT_TRUE(json_object_object_get_ex(result.get(), "network", &network));
    json_object* value = nullptr;
    ASSERT_TRUE(json_object_object_get_ex(network, "positive", &value));
    EXPECT_EQ(json_object_get_int64(value), 1);
    ASSERT_TRUE(json_object_object_get_ex(network, "negative", &value));
    EXPECT_EQ(json_object_get_int64(value), -1);
    ASSERT_TRUE(json_object_object_get_ex(network, "tick", &value));
    EXPECT_EQ(json_object_get_int64(value), 4);
}
