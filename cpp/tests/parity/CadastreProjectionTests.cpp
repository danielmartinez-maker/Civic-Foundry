#include <civic/cadastre/CadastreProjection.hpp>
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

TEST(CadastreProjection, MatchesTypeScriptFixtureHashes) {
    const std::string directory{CIVIC_PRISM_CADASTRE_FIXTURE_DIR};
    JsonPtr inputs{json_object_from_file((directory + "/inputs.json").c_str()), &json_object_put};
    JsonPtr hashes{json_object_from_file((directory + "/hashes.json").c_str()), &json_object_put};
    ASSERT_NE(inputs, nullptr);
    ASSERT_NE(hashes, nullptr);
    for (const char* name : {"mutated", "baseline"}) {
        SCOPED_TRACE(name);
        json_object* snapshot = nullptr;
        json_object* expected = nullptr;
        ASSERT_TRUE(json_object_object_get_ex(inputs.get(), name, &snapshot));
        ASSERT_TRUE(json_object_object_get_ex(hashes.get(), name, &expected));
        const auto projection = civic::projectCadastre(snapshot);
        ASSERT_TRUE(projection.has_value());
        const auto actual = civic::hashCadastre(*projection);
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

TEST(CadastreProjection, CanonicalizesRingOrientationRotationAndCollinearPoints) {
    JsonPtr a{json_tokener_parse(R"({"nodes":[],"edges":[],"blocks":[{"id":"b","boundary":[{"x":0,"y":0},{"x":1,"y":0},{"x":2,"y":0},{"x":2,"y":1},{"x":0,"y":1}],"parcelIds":[],"roadEdgeIds":[]}],"parcels":[],"easements":[],"lineage":[]})"), &json_object_put};
    JsonPtr b{json_tokener_parse(R"({"nodes":[],"edges":[],"blocks":[{"id":"b","boundary":[{"x":2,"y":1},{"x":2,"y":0},{"x":1,"y":0},{"x":0,"y":0},{"x":0,"y":1},{"x":2,"y":1}],"parcelIds":[],"roadEdgeIds":[]}],"parcels":[],"easements":[],"lineage":[]})"), &json_object_put};
    ASSERT_NE(a, nullptr);
    ASSERT_NE(b, nullptr);
    const auto first = civic::projectCadastre(a.get());
    const auto second = civic::projectCadastre(b.get());
    ASSERT_TRUE(first.has_value());
    ASSERT_TRUE(second.has_value());
    EXPECT_EQ(*first, *second);
    EXPECT_NE(first->find(R"({"x":1000000,"y":0})"), std::string::npos);
}

TEST(CadastreProjection, RejectsDegenerateAndUnsafeRings) {
    for (const char* boundary : {
        R"([{"x":0,"y":0},{"x":0,"y":0},{"x":1,"y":1}])",
        R"([{"x":0,"y":0},{"x":1,"y":1},{"x":2,"y":2}])",
        R"([{"x":0,"y":0},{"x":1,"y":0},{"x":9007199255,"y":1}])"}) {
        const std::string snapshot = std::string{R"({"nodes":[],"edges":[],"blocks":[{"id":"b","boundary":)"} + boundary +
            R"(,"parcelIds":[],"roadEdgeIds":[]}],"parcels":[],"easements":[],"lineage":[]})";
        JsonPtr input{json_tokener_parse(snapshot.c_str()), &json_object_put};
        ASSERT_NE(input, nullptr);
        EXPECT_FALSE(civic::projectCadastre(input.get()).has_value());
    }
}

TEST(CadastreProjection, RejectsNonfiniteTicksAndCoordinates) {
    JsonPtr input{json_tokener_parse(R"({"nodes":[{"id":"n","point":{"x":0,"y":0}}],"edges":[],"blocks":[],"parcels":[],"easements":[],"lineage":[{"id":"e","tick":0,"sourceParcelIds":[],"resultingParcelIds":[]}]})"), &json_object_put};
    ASSERT_NE(input, nullptr);
    json_object* lineage = nullptr;
    ASSERT_TRUE(json_object_object_get_ex(input.get(), "lineage", &lineage));
    json_object_object_add(json_object_array_get_idx(lineage, 0), "tick", json_object_new_double(std::numeric_limits<double>::infinity()));
    EXPECT_FALSE(civic::projectCadastre(input.get()).has_value());
    json_object_object_add(json_object_array_get_idx(lineage, 0), "tick", json_object_new_int(0));
    json_object* nodes = nullptr;
    ASSERT_TRUE(json_object_object_get_ex(input.get(), "nodes", &nodes));
    json_object* coordinates = nullptr;
    ASSERT_TRUE(json_object_object_get_ex(json_object_array_get_idx(nodes, 0), "point", &coordinates));
    json_object_object_add(coordinates, "x", json_object_new_double(std::numeric_limits<double>::quiet_NaN()));
    EXPECT_FALSE(civic::projectCadastre(input.get()).has_value());
}

TEST(CadastreProjection, UsesFirstMinimumAndExactLargeArea) {
    JsonPtr repeated{json_tokener_parse(R"({"nodes":[],"edges":[],"blocks":[{"id":"b","boundary":[{"x":0,"y":0},{"x":1,"y":0},{"x":0,"y":0},{"x":1,"y":0},{"x":0,"y":1}],"parcelIds":[],"roadEdgeIds":[]}],"parcels":[],"easements":[],"lineage":[]})"), &json_object_put};
    ASSERT_NE(repeated, nullptr);
    const auto repeated_projection = civic::projectCadastre(repeated.get());
    ASSERT_TRUE(repeated_projection.has_value());
    EXPECT_NE(repeated_projection->find(R"("boundary":[{"x":0,"y":0},{"x":1000000,"y":0},{"x":0,"y":0},{"x":1000000,"y":0},{"x":0,"y":1000000}])"), std::string::npos);
    JsonPtr large{json_tokener_parse(R"({"nodes":[],"edges":[],"blocks":[{"id":"b","boundary":[{"x":0,"y":0},{"x":0,"y":8000000000},{"x":8000000000,"y":8000000000},{"x":8000000000,"y":0}],"parcelIds":[],"roadEdgeIds":[]}],"parcels":[],"easements":[],"lineage":[]})"), &json_object_put};
    ASSERT_NE(large, nullptr);
    const auto large_projection = civic::projectCadastre(large.get());
    ASSERT_TRUE(large_projection.has_value());
    EXPECT_NE(large_projection->find(R"("boundary":[{"x":0,"y":0},{"x":8000000000000000,"y":0})"), std::string::npos);
}
