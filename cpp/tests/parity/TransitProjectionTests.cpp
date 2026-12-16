#include <civic/transit/TransitProjection.hpp>
#include <gtest/gtest.h>
#include <json-c/json.h>

#include <cstddef>
#include <initializer_list>
#include <memory>
#include <string>
#include <string_view>

namespace {
using JsonPtr = std::unique_ptr<json_object, decltype(&json_object_put)>;
}

TEST(TransitProjection, MatchesTypeScriptFixtureHashes) {
    const std::string directory{CIVIC_PRISM_TRANSIT_FIXTURE_DIR};
    JsonPtr inputs{json_object_from_file((directory + "/inputs.json").c_str()), &json_object_put};
    JsonPtr hashes{json_object_from_file((directory + "/hashes.json").c_str()), &json_object_put};
    ASSERT_NE(inputs, nullptr);
    ASSERT_NE(hashes, nullptr);
    for (const char* name : {"liveFleet", "disabledLine"}) {
        SCOPED_TRACE(name);
        json_object* snapshot = nullptr;
        json_object* expected = nullptr;
        ASSERT_TRUE(json_object_object_get_ex(inputs.get(), name, &snapshot));
        ASSERT_TRUE(json_object_object_get_ex(hashes.get(), name, &expected));
        const auto projection = civic::projectTransit(snapshot);
        ASSERT_TRUE(projection.has_value());
        const auto actual = civic::hashTransit(*projection);
        ASSERT_TRUE(actual.has_value());
        EXPECT_EQ(actual->version, 1U);
        json_object* total = nullptr;
        ASSERT_TRUE(json_object_object_get_ex(expected, "value", &total));
        EXPECT_EQ(std::to_string(actual->value), json_object_get_string(total));
        EXPECT_EQ(actual->sections.size() + 1U, static_cast<std::size_t>(json_object_object_length(expected)));
        for (const auto& [section, hash] : actual->sections) {
            json_object* expected_section = nullptr;
            ASSERT_TRUE(json_object_object_get_ex(expected, section.c_str(), &expected_section));
            EXPECT_EQ(std::to_string(hash), json_object_get_string(expected_section));
        }
    }
}

TEST(TransitProjection, NormalizesNumbersAndPreservesSequenceWithoutMutation) {
    JsonPtr input{json_tokener_parse(R"({"network":{"stops":["z","a"],"fare":-0.0000005},"fleet":{"condition":99.98},"operations":{"cost":0.06}})"), &json_object_put};
    ASSERT_NE(input, nullptr);
    const std::string before{json_object_to_json_string_ext(input.get(), JSON_C_TO_STRING_PLAIN)};
    const auto projected = civic::projectTransit(input.get());
    ASSERT_TRUE(projected.has_value());
    EXPECT_EQ(*projected, R"({"fleet":{"condition":99980000},"network":{"fare":-1,"stops":["z","a"]},"operations":{"cost":60000}})");
    EXPECT_EQ(before, json_object_to_json_string_ext(input.get(), JSON_C_TO_STRING_PLAIN));
}

TEST(TransitProjection, RejectsMissingSectionsAndUnsafeNumbers) {
    JsonPtr missing{json_tokener_parse(R"({"network":{},"fleet":{}})"), &json_object_put};
    ASSERT_NE(missing, nullptr);
    EXPECT_FALSE(civic::projectTransit(missing.get()).has_value());
    JsonPtr unsafe{json_tokener_parse(R"({"network":{"fare":9007199255},"fleet":{},"operations":{}})"), &json_object_put};
    ASSERT_NE(unsafe, nullptr);
    EXPECT_FALSE(civic::projectTransit(unsafe.get()).has_value());
}
