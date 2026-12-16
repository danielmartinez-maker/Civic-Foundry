#include <civic/households/HouseholdsProjection.hpp>
#include <gtest/gtest.h>
#include <json-c/json.h>

#include <cstddef>
#include <initializer_list>
#include <memory>
#include <string>

namespace {
using JsonPtr = std::unique_ptr<json_object, decltype(&json_object_put)>;
}

TEST(HouseholdsProjection, MatchesTypeScriptFixtureHashes) {
    const std::string directory{CIVIC_PRISM_HOUSEHOLDS_FIXTURE_DIR};
    JsonPtr inputs{json_object_from_file((directory + "/inputs.json").c_str()), &json_object_put};
    JsonPtr hashes{json_object_from_file((directory + "/hashes.json").c_str()), &json_object_put};
    ASSERT_NE(inputs, nullptr);
    ASSERT_NE(hashes, nullptr);
    for (const char* name : {"initial", "afterLifeCycle"}) {
        SCOPED_TRACE(name);
        json_object* snapshot = nullptr;
        json_object* expected = nullptr;
        ASSERT_TRUE(json_object_object_get_ex(inputs.get(), name, &snapshot));
        ASSERT_TRUE(json_object_object_get_ex(hashes.get(), name, &expected));
        const auto projection = civic::projectHouseholds(snapshot);
        ASSERT_TRUE(projection.has_value());
        const auto actual = civic::hashHouseholds(*projection);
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

TEST(HouseholdsProjection, RejectsFractionalAndUnsafeIntegerFields) {
    for (const char* key : {"lastSettledTick", "lastMonthTick", "savings", "debt"}) {
        for (const double number : {1.5, 9007199254740992.0}) {
            SCOPED_TRACE(key);
            JsonPtr input{json_tokener_parse(R"({"people":1,"households":{"cohorts":[]},"lifeCycle":{}})"), &json_object_put};
            json_object* life_cycle = nullptr;
            ASSERT_TRUE(json_object_object_get_ex(input.get(), "lifeCycle", &life_cycle));
            json_object_object_add(life_cycle, key, json_object_new_double(number));
            EXPECT_FALSE(civic::projectHouseholds(input.get()).has_value());
        }
    }
}

TEST(HouseholdsProjection, QuantizesPeopleAndRejectsInvalidPeople) {
    JsonPtr input{json_tokener_parse(R"({"people":1.2345675,"households":{"cohorts":[]},"lifeCycle":{}})"), &json_object_put};
    const auto projection = civic::projectHouseholds(input.get());
    ASSERT_TRUE(projection.has_value());
    JsonPtr output{json_tokener_parse(projection->c_str()), &json_object_put};
    ASSERT_NE(output, nullptr);
    json_object* people = nullptr;
    ASSERT_TRUE(json_object_object_get_ex(output.get(), "people", &people));
    EXPECT_EQ(json_object_get_int64(people), 1234568);
    json_object_object_add(input.get(), "people", json_object_new_string("1"));
    EXPECT_FALSE(civic::projectHouseholds(input.get()).has_value());
}
