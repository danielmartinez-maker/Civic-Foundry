#include <civic/world/WorldProjection.hpp>
#include <gtest/gtest.h>
#include <json-c/json.h>

#include <cstddef>
#include <initializer_list>
#include <memory>
#include <string>

namespace {
using JsonPtr = std::unique_ptr<json_object, decltype(&json_object_put)>;
}

TEST(WorldProjection, MatchesTypeScriptFixtureHashes) {
    const std::string directory{CIVIC_PRISM_FIXTURE_DIR};
    JsonPtr inputs{json_object_from_file((directory + "/inputs.json").c_str()), &json_object_put};
    JsonPtr hashes{json_object_from_file((directory + "/hashes.json").c_str()), &json_object_put};
    ASSERT_NE(inputs, nullptr);
    ASSERT_NE(hashes, nullptr);
    for (const char* name : {"minimal", "generated", "flood", "saved"}) {
        SCOPED_TRACE(name);
        json_object* snapshot = nullptr;
        json_object* expected = nullptr;
        ASSERT_TRUE(json_object_object_get_ex(inputs.get(), name, &snapshot));
        ASSERT_TRUE(json_object_object_get_ex(hashes.get(), name, &expected));
        ASSERT_NE(snapshot, nullptr);
        ASSERT_NE(expected, nullptr);
        const auto projection = civic::projectWorld(snapshot);
        ASSERT_TRUE(projection.has_value());
        const auto actual = civic::hashWorld(*projection);
        ASSERT_TRUE(actual.has_value());
        EXPECT_EQ(actual->version, 2U);
        json_object* expected_total = nullptr;
        ASSERT_TRUE(json_object_object_get_ex(expected, "value", &expected_total));
        ASSERT_NE(expected_total, nullptr);
        EXPECT_EQ(std::to_string(actual->value), json_object_get_string(expected_total));
        EXPECT_EQ(actual->sections.size() + 1U,
                  static_cast<std::size_t>(json_object_object_length(expected)));
        for (const auto& [section, hash] : actual->sections) {
            SCOPED_TRACE(section);
            json_object* expected_section = nullptr;
            ASSERT_TRUE(json_object_object_get_ex(expected, section.c_str(), &expected_section));
            ASSERT_NE(expected_section, nullptr);
            EXPECT_EQ(std::to_string(hash), json_object_get_string(expected_section));
        }
    }
}

TEST(WorldProjection, QuantizesAndCanonicalizesValues) {
    JsonPtr snapshot{json_tokener_parse(R"({"z":-0.0000001,"height":2,"a":-1.2345675,"slope":0.123456789,"text":"a\\nb"})"), &json_object_put};
    ASSERT_NE(snapshot, nullptr);
    const auto projection = civic::projectWorld(snapshot.get());
    ASSERT_TRUE(projection.has_value());
    EXPECT_EQ(*projection, R"({"a":-1234568,"height":2,"slope":12345679,"text":"a\\nb","z":0})");
}

TEST(WorldProjection, ProjectedNumbersMustNotBeProjectedAgain) {
    JsonPtr raw{json_tokener_parse(R"({"elevation":0.5})"), &json_object_put};
    ASSERT_NE(raw, nullptr);
    const auto first = civic::projectWorld(raw.get());
    ASSERT_TRUE(first.has_value());
    JsonPtr normalized{json_tokener_parse(first->c_str()), &json_object_put};
    ASSERT_NE(normalized, nullptr);
    const auto second = civic::projectWorld(normalized.get());
    ASSERT_TRUE(second.has_value());
    EXPECT_NE(*first, *second);
}

TEST(WorldProjection, RejectsFractionalIntegersAndUnsafeMagnitudes) {
    JsonPtr fractional{json_tokener_parse(R"({"width":1.5})"), &json_object_put};
    JsonPtr unsafe{json_tokener_parse(R"({"value":9007199255})"), &json_object_put};
    ASSERT_NE(fractional, nullptr);
    ASSERT_NE(unsafe, nullptr);
    EXPECT_FALSE(civic::projectWorld(fractional.get()).has_value());
    EXPECT_FALSE(civic::projectWorld(unsafe.get()).has_value());
}
