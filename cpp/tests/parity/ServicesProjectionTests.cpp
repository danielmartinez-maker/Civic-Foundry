#include <civic/services/ServicesProjection.hpp>
#include <gtest/gtest.h>
#include <json-c/json.h>

#include <initializer_list>
#include <limits>
#include <memory>
#include <string>

namespace {
using JsonPtr = std::unique_ptr<json_object, decltype(&json_object_put)>;
}

TEST(ServicesProjection, MatchesTypeScriptFixtureHashes) {
    const std::string directory{CIVIC_PRISM_SERVICES_FIXTURE_DIR};
    JsonPtr inputs{json_object_from_file((directory + "/inputs.json").c_str()), &json_object_put};
    JsonPtr hashes{json_object_from_file((directory + "/hashes.json").c_str()), &json_object_put};
    ASSERT_NE(inputs, nullptr);
    ASSERT_NE(hashes, nullptr);
    for (const char* name : {"initial", "after300"}) {
        SCOPED_TRACE(name);
        json_object* snapshot = nullptr;
        json_object* expected = nullptr;
        ASSERT_TRUE(json_object_object_get_ex(inputs.get(), name, &snapshot));
        ASSERT_TRUE(json_object_object_get_ex(hashes.get(), name, &expected));
        const auto projection = civic::projectServices(snapshot);
        ASSERT_TRUE(projection.has_value());
        const auto actual = civic::hashServices(*projection);
        ASSERT_TRUE(actual.has_value());
        EXPECT_EQ(actual->version, 1U);
        json_object* total = nullptr;
        ASSERT_TRUE(json_object_object_get_ex(expected, "value", &total));
        EXPECT_EQ(std::to_string(actual->value), json_object_get_string(total));
        ASSERT_EQ(actual->sections.size(), 4U);
        for (const char* section : {"dispatch", "facilities", "institutions", "vehicles"}) {
            json_object* expected_section = nullptr;
            ASSERT_TRUE(json_object_object_get_ex(expected, section, &expected_section));
            ASSERT_TRUE(actual->sections.contains(section));
            EXPECT_EQ(std::to_string(actual->sections.at(section)), json_object_get_string(expected_section));
        }
    }
}

TEST(ServicesProjection, RejectsUnsafeAndFractionalIntegersAtAnyDepth) {
    for (const double value : {-9007199254740992.0, -0.5, 0.5, 9007199254740992.0,
                               std::numeric_limits<double>::infinity()}) {
        SCOPED_TRACE(value);
        JsonPtr input{json_tokener_parse(R"({"facilities":{"facilities":[]},"institutions":{"facilities":[],"nested":{"staff":0}},"vehicles":{"vehicles":[]},"dispatch":{"jobs":[]}})"), &json_object_put};
        json_object* institutions = nullptr;
        json_object* nested = nullptr;
        ASSERT_TRUE(json_object_object_get_ex(input.get(), "institutions", &institutions));
        ASSERT_TRUE(json_object_object_get_ex(institutions, "nested", &nested));
        json_object_object_add(nested, "staff", json_object_new_double(value));
        EXPECT_FALSE(civic::projectServices(input.get()).has_value());
    }
}

TEST(ServicesProjection, QuantizesRealsAndPreservesInput) {
    JsonPtr input{json_tokener_parse(R"({"facilities":{"facilities":[],"ratio":1.2345675,"negative":-0.0000005,"x":9007199254740991},"institutions":{"facilities":[]},"vehicles":{"vehicles":[]},"dispatch":{"jobs":[]}})"), &json_object_put};
    const std::string before{json_object_to_json_string_ext(input.get(), JSON_C_TO_STRING_PLAIN)};
    const auto projection = civic::projectServices(input.get());
    ASSERT_TRUE(projection.has_value());
    EXPECT_EQ(before, json_object_to_json_string_ext(input.get(), JSON_C_TO_STRING_PLAIN));
    JsonPtr output{json_tokener_parse(projection->c_str()), &json_object_put};
    json_object* facilities = nullptr;
    json_object* value = nullptr;
    ASSERT_TRUE(json_object_object_get_ex(output.get(), "facilities", &facilities));
    ASSERT_TRUE(json_object_object_get_ex(facilities, "ratio", &value));
    EXPECT_EQ(json_object_get_int64(value), 1234568);
    ASSERT_TRUE(json_object_object_get_ex(facilities, "negative", &value));
    EXPECT_EQ(json_object_get_int64(value), -1);
    ASSERT_TRUE(json_object_object_get_ex(facilities, "x", &value));
    EXPECT_EQ(json_object_get_int64(value), 9007199254740991LL);
}

TEST(ServicesProjection, SortsRecordsPreservesWaitingAndIsolatesSections) {
    JsonPtr input{json_tokener_parse(R"({"facilities":{"facilities":[{"id":"z"},{"id":"a"}]},"institutions":{"facilities":[{"facilityId":"z"},{"facilityId":"a"}],"healthcare":{"stays":[{"facilityId":"b","releaseTick":2,"patients":1},{"facilityId":"a","releaseTick":3,"patients":2},{"facilityId":"a","releaseTick":3,"patients":1}],"waiting":[{"id":"z"},{"id":"a"}]},"waste":{"facilities":[{"facilityId":"z"},{"facilityId":"a"}]}},"vehicles":{"vehicles":[{"id":"z"},{"id":"a"}]},"dispatch":{"jobs":[{"id":"z"},{"id":"a"}]}})"), &json_object_put};
    const std::string before{json_object_to_json_string_ext(input.get(), JSON_C_TO_STRING_PLAIN)};
    const auto projection = civic::projectServices(input.get());
    ASSERT_TRUE(projection.has_value());
    EXPECT_EQ(before, json_object_to_json_string_ext(input.get(), JSON_C_TO_STRING_PLAIN));
    EXPECT_NE(projection->find(R"("facilities":[{"id":"a"},{"id":"z"}])"), std::string::npos);
    EXPECT_NE(projection->find(R"("waiting":[{"id":"z"},{"id":"a"}])"), std::string::npos);
    EXPECT_NE(projection->find(R"("stays":[{"facilityId":"a","patients":1,"releaseTick":3},{"facilityId":"a","patients":2,"releaseTick":3},{"facilityId":"b","patients":1,"releaseTick":2}])"), std::string::npos);
    const auto original = civic::hashServices(*projection);
    ASSERT_TRUE(original.has_value());
    json_object* dispatch = nullptr;
    ASSERT_TRUE(json_object_object_get_ex(input.get(), "dispatch", &dispatch));
    json_object_object_add(dispatch, "nextJobId", json_object_new_int(9));
    const auto changed_projection = civic::projectServices(input.get());
    ASSERT_TRUE(changed_projection.has_value());
    const auto changed = civic::hashServices(*changed_projection);
    ASSERT_TRUE(changed.has_value());
    EXPECT_NE(original->sections.at("dispatch"), changed->sections.at("dispatch"));
    for (const char* section : {"facilities", "institutions", "vehicles"})
        EXPECT_EQ(original->sections.at(section), changed->sections.at(section));
}
