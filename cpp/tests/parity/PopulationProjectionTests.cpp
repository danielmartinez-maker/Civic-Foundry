#include <civic/population/PopulationProjection.hpp>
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

TEST(PopulationProjection, MatchesTypeScriptFixtureHashes) {
    const std::string directory{CIVIC_PRISM_POPULATION_FIXTURE_DIR};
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
        const auto projection = civic::projectPopulation(snapshot);
        ASSERT_TRUE(projection.has_value());
        const auto actual = civic::hashPopulation(*projection);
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


TEST(PopulationProjection, RejectsFractionalAndUnsafeIntegerFields) {
    for (const char* key : {"population", "lastSettledTick", "lastMonthTick", "savings", "debt"}) {
        for (const double number : {1.5, 9007199254740992.0}) {
            SCOPED_TRACE(key);
            JsonPtr input{json_tokener_parse(R"({"aggregate":{},"households":{"cohorts":[]},"lifeCycle":{}})"), &json_object_put};
            json_object* aggregate = nullptr;
            ASSERT_TRUE(json_object_object_get_ex(input.get(), "aggregate", &aggregate));
            json_object_object_add(aggregate, key, json_object_new_double(number));
            EXPECT_FALSE(civic::projectPopulation(input.get()).has_value());
        }
    }
}

TEST(PopulationProjection, SortsCohortsAndQuantizesWithoutMutatingInput) {
    JsonPtr input{json_tokener_parse(R"({"aggregate":{"population":2},"households":{"cohorts":[{"buildingId":"b","band":"z","tenure":"renter","type":"single","households":-0.0000005},{"buildingId":"a","band":"z","tenure":"renter","type":"single","households":0.0000005}]},"lifeCycle":{"totals":{"births":0.0000005}}})"), &json_object_put};
    ASSERT_NE(input, nullptr);
    const std::string before{json_object_to_json_string_ext(input.get(), JSON_C_TO_STRING_PLAIN)};
    const auto projection = civic::projectPopulation(input.get());
    ASSERT_TRUE(projection.has_value());
    EXPECT_EQ(before, json_object_to_json_string_ext(input.get(), JSON_C_TO_STRING_PLAIN));
    JsonPtr output{json_tokener_parse(projection->c_str()), &json_object_put};
    ASSERT_NE(output, nullptr);
    json_object* households = nullptr;
    json_object* cohorts = nullptr;
    ASSERT_TRUE(json_object_object_get_ex(output.get(), "households", &households));
    ASSERT_TRUE(json_object_object_get_ex(households, "cohorts", &cohorts));
    json_object* value = nullptr;
    auto* first = json_object_array_get_idx(cohorts, 0U);
    ASSERT_TRUE(json_object_object_get_ex(first, "buildingId", &value));
    EXPECT_STREQ(json_object_get_string(value), "a");
    ASSERT_TRUE(json_object_object_get_ex(first, "households", &value));
    EXPECT_EQ(json_object_get_int64(value), 1);
    auto* second = json_object_array_get_idx(cohorts, 1U);
    ASSERT_TRUE(json_object_object_get_ex(second, "households", &value));
    EXPECT_EQ(json_object_get_int64(value), -1);
    json_object* life = nullptr;
    json_object* totals = nullptr;
    ASSERT_TRUE(json_object_object_get_ex(output.get(), "lifeCycle", &life));
    ASSERT_TRUE(json_object_object_get_ex(life, "totals", &totals));
    ASSERT_TRUE(json_object_object_get_ex(totals, "births", &value));
    EXPECT_EQ(json_object_get_int64(value), 1);
}
