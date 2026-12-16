#include <civic/utilities/UtilitiesProjection.hpp>
#include <gtest/gtest.h>
#include <json-c/json.h>

#include <cstddef>
#include <initializer_list>
#include <memory>
#include <string>

TEST(UtilitiesProjection, MatchesTypeScriptFixtureHashes) {
    using JsonPtr = std::unique_ptr<json_object, decltype(&json_object_put)>;
    const std::string directory{CIVIC_PRISM_UTILITIES_FIXTURE_DIR};
    JsonPtr inputs{json_object_from_file((directory + "/inputs.json").c_str()), &json_object_put};
    JsonPtr hashes{json_object_from_file((directory + "/hashes.json").c_str()), &json_object_put};
    ASSERT_NE(inputs, nullptr);
    ASSERT_NE(hashes, nullptr);
    for (const char* name : {"deficit", "surplus", "orphanFrozen", "neverRun"}) {
        SCOPED_TRACE(name);
        json_object* input = nullptr;
        json_object* expected = nullptr;
        ASSERT_TRUE(json_object_object_get_ex(inputs.get(), name, &input));
        ASSERT_TRUE(json_object_object_get_ex(hashes.get(), name, &expected));
        const auto projection = civic::projectUtilities(input);
        ASSERT_TRUE(projection.has_value());
        const auto actual = civic::hashUtilities(*projection);
        ASSERT_TRUE(actual.has_value());
        EXPECT_EQ(actual->version, 1U);
        json_object* value = nullptr;
        ASSERT_TRUE(json_object_object_get_ex(expected, "value", &value));
        EXPECT_EQ(std::to_string(actual->value), json_object_get_string(value));
        EXPECT_EQ(actual->sections.size() + 1U, static_cast<std::size_t>(json_object_object_length(expected)));
        for (const auto& [section, hash] : actual->sections) {
            json_object* expected_section = nullptr;
            ASSERT_TRUE(json_object_object_get_ex(expected, section.c_str(), &expected_section));
            EXPECT_EQ(std::to_string(hash), json_object_get_string(expected_section));
        }
    }
}

TEST(UtilitiesProjection, SortsFacilityIdsAndRejectsInvalidCounts) {
    using JsonPtr = std::unique_ptr<json_object, decltype(&json_object_put)>;
    JsonPtr input{json_tokener_parse(R"({"waterSupply":{"facilities":[{"facilityId":"z","storageUnits":5},{"facilityId":"a","storageUnits":10}]},"wastewater":{"facilities":[{"facilityId":"z","pendingUnits":2},{"facilityId":"a","pendingUnits":0}]}})"), &json_object_put};
    ASSERT_NE(input, nullptr);
    const std::string before{json_object_to_json_string_ext(input.get(), JSON_C_TO_STRING_PLAIN)};
    const auto projection = civic::projectUtilities(input.get());
    ASSERT_TRUE(projection.has_value());
    EXPECT_EQ(before, json_object_to_json_string_ext(input.get(), JSON_C_TO_STRING_PLAIN));
    JsonPtr output{json_tokener_parse(projection->c_str()), &json_object_put};
    ASSERT_NE(output, nullptr);
    json_object* water = nullptr;
    json_object* facilities = nullptr;
    json_object* id = nullptr;
    ASSERT_TRUE(json_object_object_get_ex(output.get(), "waterSupply", &water));
    ASSERT_TRUE(json_object_object_get_ex(water, "facilities", &facilities));
    ASSERT_TRUE(json_object_object_get_ex(json_object_array_get_idx(facilities, 0), "facilityId", &id));
    EXPECT_STREQ(json_object_get_string(id), "a");
    json_object_object_add(json_object_array_get_idx(facilities, 0), "storageUnits", json_object_new_double(1.5));
    EXPECT_FALSE(civic::projectUtilities(output.get()).has_value());
}
