#include <civic/services/ServicesProjection.hpp>
#include <gtest/gtest.h>
#include <json-c/json.h>

#include <initializer_list>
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
