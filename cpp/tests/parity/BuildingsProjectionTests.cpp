#include <civic/buildings/BuildingsProjection.hpp>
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

TEST(BuildingsProjection, MatchesTypeScriptFixtureHashes) {
    const std::string directory{CIVIC_PRISM_BUILDINGS_FIXTURE_DIR};
    JsonPtr inputs{json_object_from_file((directory + "/inputs.json").c_str()), &json_object_put};
    JsonPtr hashes{json_object_from_file((directory + "/hashes.json").c_str()), &json_object_put};
    ASSERT_NE(inputs, nullptr);
    ASSERT_NE(hashes, nullptr);
    for (const char* name : {"aged", "initial"}) {
        SCOPED_TRACE(name);
        json_object* snapshot = nullptr;
        json_object* expected = nullptr;
        ASSERT_TRUE(json_object_object_get_ex(inputs.get(), name, &snapshot));
        ASSERT_TRUE(json_object_object_get_ex(hashes.get(), name, &expected));
        const auto projection = civic::projectBuildings(snapshot);
        ASSERT_TRUE(projection.has_value());
        const auto actual = civic::hashBuildings(*projection);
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

namespace {
JsonPtr initialBuildings() {
    const std::string path = std::string{CIVIC_PRISM_BUILDINGS_FIXTURE_DIR} + "/inputs.json";
    JsonPtr fixtures{json_object_from_file(path.c_str()), &json_object_put};
    if (!fixtures) return {nullptr, &json_object_put};
    json_object* initial = nullptr;
    if (!json_object_object_get_ex(fixtures.get(), "initial", &initial)) return {nullptr, &json_object_put};
    json_object* copy = nullptr;
    if (json_object_deep_copy(initial, &copy, nullptr) != 0) return {nullptr, &json_object_put};
    return {copy, &json_object_put};
}
json_object* getField(json_object* object, const char* key) {
    json_object* result = nullptr;
    return json_object_object_get_ex(object, key, &result) ? result : nullptr;
}
}

TEST(BuildingsProjection, RejectsFractionalAndUnsafeIntegerFields) {
    auto input = initialBuildings();
    ASSERT_NE(input, nullptr);
    auto* building = json_object_array_get_idx(input.get(), 0U);
    auto* entitlement = getField(building, "entitlement");
    ASSERT_NE(entitlement, nullptr);
    auto* lifecycle = getField(building, "lifecycle");
    ASSERT_NE(lifecycle, nullptr);
    for (const char* key : {"stories", "yearBuilt", "level", "lastMajorRenovationTick", "approvalTick",
                            "startedTick", "completionTick", "residentialUnits", "jobs", "hotelRooms"}) {
        for (double value : {1.5, 9007199254740992.0}) {
            SCOPED_TRACE(key);
            json_object_object_add(lifecycle, key, json_object_new_double(value));
            EXPECT_FALSE(civic::projectBuildings(input.get()).has_value());
        }
        json_object_object_del(lifecycle, key);
    }
}

TEST(BuildingsProjection, QuantizesSignedHalfBoundariesAndFractionalDurations) {
    auto input = initialBuildings();
    ASSERT_NE(input, nullptr);
    auto* lifecycle = getField(json_object_array_get_idx(input.get(), 0U), "lifecycle");
    ASSERT_NE(lifecycle, nullptr);
    json_object_object_add(lifecycle, "vacancyDurationTicks", json_object_new_double(0.0000005));
    json_object_object_add(lifecycle, "ageTicks", json_object_new_double(-0.0000005));
    json_object_object_add(lifecycle, "deferredMaintenanceTicks", json_object_new_double(0.0000004));
    const auto projection = civic::projectBuildings(input.get());
    ASSERT_TRUE(projection.has_value());
    JsonPtr output{json_tokener_parse(projection->c_str()), &json_object_put};
    ASSERT_NE(output, nullptr);
    auto* entries = getField(output.get(), "lifecycle");
    ASSERT_NE(entries, nullptr);
    auto* state = getField(json_object_array_get_idx(entries, 0U), "lifecycle");
    ASSERT_NE(state, nullptr);
    EXPECT_EQ(json_object_get_int64(getField(state, "vacancyDurationTicks")), 1);
    EXPECT_EQ(json_object_get_int64(getField(state, "ageTicks")), -1);
    EXPECT_EQ(json_object_get_int64(getField(state, "deferredMaintenanceTicks")), 0);
}

TEST(BuildingsProjection, IsolatesLifecycleAndIdentityChanges) {
    auto input = initialBuildings();
    ASSERT_NE(input, nullptr);
    const auto before_projection = civic::projectBuildings(input.get());
    ASSERT_TRUE(before_projection.has_value());
    const auto before = civic::hashBuildings(*before_projection);
    ASSERT_TRUE(before.has_value());
    auto* building = json_object_array_get_idx(input.get(), 0U);
    auto* lifecycle = getField(building, "lifecycle");
    ASSERT_NE(lifecycle, nullptr);
    json_object_object_add(lifecycle, "ageTicks", json_object_new_int(1));
    const auto aged_projection = civic::projectBuildings(input.get());
    ASSERT_TRUE(aged_projection.has_value());
    const auto aged = civic::hashBuildings(*aged_projection);
    ASSERT_TRUE(aged.has_value());
    EXPECT_EQ(before->sections.at("identity"), aged->sections.at("identity"));
    EXPECT_EQ(before->sections.at("massing"), aged->sections.at("massing"));
    EXPECT_NE(before->sections.at("lifecycle"), aged->sections.at("lifecycle"));
    auto* parcels = json_object_new_array();
    json_object_array_add(parcels, json_object_new_string("other"));
    json_object_object_add(building, "parcelIds", parcels);
    const auto moved_projection = civic::projectBuildings(input.get());
    ASSERT_TRUE(moved_projection.has_value());
    const auto moved = civic::hashBuildings(*moved_projection);
    ASSERT_TRUE(moved.has_value());
    EXPECT_NE(aged->sections.at("identity"), moved->sections.at("identity"));
    EXPECT_EQ(aged->sections.at("massing"), moved->sections.at("massing"));
    EXPECT_EQ(aged->sections.at("lifecycle"), moved->sections.at("lifecycle"));
}

TEST(BuildingsProjection, CanonicalizesFootprintWithoutMutatingInput) {
    auto input = initialBuildings();
    ASSERT_NE(input, nullptr);
    auto* building = json_object_array_get_idx(input.get(), 0U);
    auto* footprint = getField(building, "footprint");
    ASSERT_NE(footprint, nullptr);
    ASSERT_EQ(json_object_array_length(footprint), 4U);
    const std::string original{json_object_to_json_string_ext(input.get(), JSON_C_TO_STRING_PLAIN)};
    const auto first = civic::projectBuildings(input.get());
    ASSERT_TRUE(first.has_value());
    EXPECT_EQ(original, json_object_to_json_string_ext(input.get(), JSON_C_TO_STRING_PLAIN));
    auto* reversed = json_object_new_array();
    for (std::size_t index : {3U, 2U, 1U, 0U}) {
        json_object_array_add(reversed, json_object_get(json_object_array_get_idx(footprint, index)));
    }
    json_object_object_add(building, "footprint", reversed);
    const auto second = civic::projectBuildings(input.get());
    ASSERT_TRUE(second.has_value());
    EXPECT_EQ(*first, *second);
}
