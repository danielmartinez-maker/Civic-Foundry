#include <gtest/gtest.h>

#include <cstdint>
#include <optional>
#include <string>
#include <vector>

#include <civic/core/SeededRandom.hpp>
#include <civic/world/geography/AdministrativeBoundaryGenerator.hpp>
#include <civic/world/geography/GeographyHierarchy.hpp>

#include "WorldFixtureReaders.hpp"

// W004: parity with src/world/geography/{AdministrativeBoundaryGenerator,GeographyHierarchy}.ts
// replayed from cpp/tests/fixtures/parity/world-geography.json.

using namespace civic::test;
namespace world = civic::world;

namespace {

const Fixture& fixture() {
    static const Fixture loaded("world-geography.json");
    return loaded;
}

std::vector<world::GeographyEntity> entities(json_object* array) {
    std::vector<world::GeographyEntity> output;
    for (std::size_t index = 0; index < length(array); ++index) output.push_back(entity(at(array, index)));
    return output;
}

void expectSameEntity(const world::GeographyEntity& expected, const world::GeographyEntity& actual, const std::string& context) {
    EXPECT_EQ(expected.id, actual.id) << context;
    EXPECT_EQ(expected.kind, actual.kind) << context;
    EXPECT_EQ(expected.parent_id, actual.parent_id) << context;
    EXPECT_EQ(expected.sort_key, actual.sort_key) << context;
    ASSERT_EQ(expected.boundary.points.size(), actual.boundary.points.size()) << context << " " << expected.id;
    for (std::size_t index = 0; index < expected.boundary.points.size(); ++index) {
        // Bit-exact: the boundaries are produced by the generator under test.
        EXPECT_EQ(doubleBits(expected.boundary.points[index].x), doubleBits(actual.boundary.points[index].x)) << context << " " << expected.id;
        EXPECT_EQ(doubleBits(expected.boundary.points[index].y), doubleBits(actual.boundary.points[index].y)) << context << " " << expected.id;
    }
}

std::optional<world::GeographyKind> optionalKind(json_object* value) {
    if (isNull(value)) return std::nullopt;
    return world::parseGeographyKind(string(value)).value();
}

std::vector<std::string> entityIds(const std::vector<world::GeographyEntity>& items) { return ids(items); }

} // namespace

TEST(W004AdministrativeBoundaryParity, GeneratesIdenticalHierarchies) {
    auto* generated = member(fixture().root(), "generated");
    ASSERT_GE(length(generated), 30U);
    std::size_t hierarchies = 0;
    for (std::size_t index = 0; index < length(generated); ++index) {
        auto* item = at(generated, index);
        const auto context = string(member(item, "root")) + " seed " + std::to_string(integer(member(item, "seed")));
        world::Polygon2 root{points(member(member(item, "polygon"), "points"))};
        civic::SeededRandom rng(static_cast<std::uint32_t>(integer(member(item, "seed"))));
        const auto result = world::generateAdministrativeHierarchy(root, rng);
        if (hasMember(item, "error")) {
            ASSERT_FALSE(result.has_value()) << context;
            EXPECT_EQ(result.error().message, string(member(item, "error"))) << context;
            continue;
        }
        ASSERT_TRUE(result.has_value()) << context << ": " << result.error().message;
        EXPECT_EQ(rng.state(), static_cast<std::uint32_t>(integer(member(item, "rngState")))) << context;
        const auto expected = entities(member(item, "entities"));
        ASSERT_EQ(expected.size(), result->size()) << context;
        for (std::size_t e = 0; e < expected.size(); ++e) expectSameEntity(expected[e], (*result)[e], context);
        ++hierarchies;
    }
    EXPECT_GE(hierarchies, 30U);
}

TEST(W004GeographyHierarchyParity, ValidatesAndQueriesLikeTypeScript) {
    auto* generated = member(fixture().root(), "generated");
    std::size_t queried = 0;
    std::size_t rejected = 0;
    for (std::size_t index = 0; index < length(generated); ++index) {
        auto* item = at(generated, index);
        if (!hasMember(item, "entities")) continue;
        const auto context = string(member(item, "root")) + " seed " + std::to_string(integer(member(item, "seed")));
        auto input = entities(member(item, "entities"));
        std::reverse(input.begin(), input.end());
        const auto hierarchy = world::GeographyHierarchy::create(input);
        if (hasMember(item, "hierarchyError")) {
            ASSERT_FALSE(hierarchy.has_value()) << context;
            EXPECT_EQ(hierarchy.error().message, string(member(item, "hierarchyError"))) << context;
            ++rejected;
            continue;
        }
        ASSERT_TRUE(hierarchy.has_value()) << context << ": " << hierarchy.error().message;
        auto* queries = member(item, "queries");
        EXPECT_EQ(strings(member(queries, "list")), entityIds(hierarchy->list())) << context;
        auto* by_kind = member(queries, "listByKind");
        for (const auto name : world::geography_kind_names) {
            const std::string key(name);
            EXPECT_EQ(strings(member(by_kind, key.c_str())), entityIds(hierarchy->list(world::parseGeographyKind(name))))
                << context << " " << key;
        }
        auto* children = member(queries, "children");
        for (std::size_t c = 0; c < length(children); ++c) {
            auto* probe = at(children, c);
            const auto id = string(member(probe, "id"));
            EXPECT_EQ(strings(member(probe, "children")), entityIds(hierarchy->childrenOf(id))) << context << " " << id;
            const auto* parent = hierarchy->parentOf(id);
            EXPECT_EQ(optionalString(probe, "parent"), parent ? std::optional<std::string>(parent->id) : std::nullopt) << context << " " << id;
            EXPECT_EQ(boolean(member(probe, "exists")), hierarchy->get(id) != nullptr) << context << " " << id;
        }
        auto* at_queries = member(queries, "at");
        for (std::size_t q = 0; q < length(at_queries); ++q) {
            auto* query = at(at_queries, q);
            const auto* found = hierarchy->entityAt(point(member(query, "point")), optionalKind(member(query, "kind")));
            EXPECT_EQ(optionalString(query, "id"), found ? std::optional<std::string>(found->id) : std::nullopt) << context << " query " << q;
        }
        // Snapshot round trip preserves the canonical order and content.
        const auto restored = world::GeographyHierarchy::restore(hierarchy->snapshot());
        ASSERT_TRUE(restored.has_value()) << context;
        EXPECT_EQ(entityIds(restored->list()), entityIds(hierarchy->list())) << context;
        ++queried;
    }
    EXPECT_GE(queried, 25U);
    EXPECT_GE(rejected, 1U);
}

TEST(W004GeographyHierarchyParity, ReportsTheSameFirstError) {
    auto* errors = member(fixture().root(), "errors");
    std::size_t checked = 0;
    json_object_object_foreach(errors, key, value) {
        const auto result = world::GeographyHierarchy::create(entities(member(value, "entities")));
        ASSERT_FALSE(result.has_value()) << key;
        EXPECT_EQ(result.error().message, string(member(value, "error"))) << key;
        ++checked;
    }
    EXPECT_EQ(checked, 11U);

    auto* degenerate = member(fixture().root(), "degenerateRoot");
    civic::SeededRandom rng(3);
    const auto result = world::generateAdministrativeHierarchy({points(member(member(degenerate, "polygon"), "points"))}, rng);
    ASSERT_FALSE(result.has_value());
    EXPECT_EQ(result.error().message, string(member(degenerate, "error")));
}
