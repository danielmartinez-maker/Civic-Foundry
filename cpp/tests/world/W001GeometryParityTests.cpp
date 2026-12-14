#include <gtest/gtest.h>

#include <cmath>
#include <optional>
#include <string>
#include <vector>

#include <civic/world/geometry/GeometryIndex.hpp>
#include <civic/world/geometry/PolygonMath.hpp>
#include <civic/world/geometry/SegmentMath.hpp>

#include "WorldFixtureReaders.hpp"

// W001: parity with src/world/geometry/{SegmentMath,PolygonMath,GeometryIndex}.ts
// replayed from cpp/tests/fixtures/parity/world-geometry.json.

using namespace civic::test;
namespace world = civic::world;

namespace {

const Fixture& fixture() {
    static const Fixture loaded("world-geometry.json");
    return loaded;
}

void expectPoint(const world::Point2& expected, const world::Point2& actual, const std::string& context) {
    EXPECT_TRUE(sameNumber(expected.x, actual.x)) << context << " x " << expected.x << " vs " << actual.x;
    EXPECT_TRUE(sameNumber(expected.y, actual.y)) << context << " y " << expected.y << " vs " << actual.y;
}

} // namespace

TEST(W001SegmentMathParity, MatchesTypeScriptOracle) {
    auto* cases = member(fixture().root(), "segments");
    ASSERT_GE(length(cases), 400U);
    for (std::size_t index = 0; index < length(cases); ++index) {
        auto* item = at(cases, index);
        const auto a = point(member(item, "a"));
        const auto b = point(member(item, "b"));
        const auto c = point(member(item, "c"));
        const auto d = point(member(item, "d"));
        const auto p = point(member(item, "point"));
        const auto context = "case " + std::to_string(index);
        EXPECT_EQ(world::pointOnSegment(p, {a, b}), boolean(member(item, "pointOnSegment"))) << context;
        EXPECT_EQ(world::segmentsIntersect({a, b}, {c, d}), boolean(member(item, "segmentsIntersect"))) << context;
        expectPoint(point(member(item, "nearest")), world::nearestPointOnSegment(p, {a, b}), context);
        EXPECT_TRUE(sameNumber(number(member(item, "polylineLength")), world::polylineLength({{a, b, c, d}}))) << context;
    }
}

TEST(W001PolygonMathParity, MatchesTypeScriptOracle) {
    auto* cases = member(fixture().root(), "polygons");
    std::size_t valid = 0;
    for (std::size_t index = 0; index < length(cases); ++index) {
        auto* item = at(cases, index);
        const auto context = "polygon " + std::to_string(index);
        const auto input = points(member(item, "input"));
        const auto normalized = world::normalizePolygon(input);
        if (hasMember(item, "error")) {
            ASSERT_FALSE(normalized.has_value()) << context;
            EXPECT_EQ(normalized.error().message, string(member(item, "error"))) << context;
            continue;
        }
        ASSERT_TRUE(normalized.has_value()) << context << ": " << normalized.error().message;
        ++valid;
        const auto& polygon = *normalized;
        const auto expected_points = points(member(item, "points"));
        ASSERT_EQ(polygon.points.size(), expected_points.size()) << context;
        for (std::size_t p = 0; p < expected_points.size(); ++p) expectPoint(expected_points[p], polygon.points[p], context);
        EXPECT_TRUE(sameNumber(number(member(item, "signedArea")), world::polygonSignedArea(polygon))) << context;
        EXPECT_TRUE(sameNumber(number(member(item, "area")), world::polygonArea(polygon))) << context;
        EXPECT_TRUE(sameNumber(number(member(item, "perimeter")), world::polygonPerimeter(polygon))) << context;
        const auto centroid = world::polygonCentroid(polygon);
        ASSERT_TRUE(centroid.has_value()) << context;
        expectPoint(point(member(item, "centroid")), *centroid, context);
        EXPECT_EQ(world::polygonBounds(polygon), bounds(member(item, "bounds"))) << context;
        auto* probes = member(item, "probes");
        for (std::size_t p = 0; p < length(probes); ++p) {
            auto* probe = at(probes, p);
            const auto at_point = point(member(probe, "point"));
            EXPECT_EQ(world::pointInPolygon(at_point, polygon), boolean(member(probe, "inside"))) << context << " probe " << p;
            EXPECT_EQ(world::pointInPolygon(at_point, polygon, false), boolean(member(probe, "insideExcludingBoundary"))) << context << " probe " << p;
        }
        auto* boxes = member(item, "boxes");
        for (std::size_t b = 0; b < length(boxes); ++b) {
            auto* box = at(boxes, b);
            EXPECT_EQ(world::polygonIntersectsBounds(polygon, bounds(member(box, "box"))), boolean(member(box, "intersects"))) << context << " box " << b;
        }
        auto* frontages = member(item, "frontages");
        for (std::size_t f = 0; f < length(frontages); ++f) {
            auto* frontage = at(frontages, f);
            const world::Polyline2 line{points(member(member(frontage, "frontage"), "points"))};
            EXPECT_TRUE(sameNumber(number(member(frontage, "overlap")), world::frontageOverlapLength(polygon, line))) << context << " frontage " << f;
        }
    }
    EXPECT_GE(valid, 50U);
}

TEST(W001PolygonMathParity, RejectsNonFiniteCoordinates) {
    const std::vector<world::Point2> input{{0, 0}, {NAN, 1}, {1, 1}};
    const auto result = world::normalizePolygon(input);
    ASSERT_FALSE(result.has_value());
    EXPECT_EQ(result.error().message, "polygon coordinates must be finite");
}

namespace {

struct IndexScenario {
    world::GeometryIndex index;
    json_object* json;
};

IndexScenario buildIndex() {
    auto* scenario = member(fixture().root(), "index");
    auto created = world::GeometryIndex::create(bounds(member(scenario, "worldBounds")));
    if (!created) throw std::runtime_error(created.error().message);
    std::vector<world::GeographyEntity> entities;
    auto* entity_array = member(scenario, "entities");
    for (std::size_t i = 0; i < length(entity_array); ++i) entities.push_back(entity(at(entity_array, i)));
    std::vector<world::ChannelSegment> channels;
    auto* channel_array = member(scenario, "channels");
    for (std::size_t i = 0; i < length(channel_array); ++i) channels.push_back(channel(at(channel_array, i)));
    std::vector<world::IndexedPoint> indexed;
    auto* point_array = member(scenario, "points");
    for (std::size_t i = 0; i < length(point_array); ++i) {
        auto* item = at(point_array, i);
        indexed.push_back({string(member(item, "id")), point(member(item, "point")), string(member(item, "category"))});
    }
    auto rebuilt = created->rebuild(entities, channels, indexed);
    if (!rebuilt) throw std::runtime_error(rebuilt.error().message);
    return {std::move(*created), scenario};
}

} // namespace

TEST(W001GeometryIndexParity, EntitiesAtMatchesTypeScriptOrdering) {
    const auto scenario = buildIndex();
    EXPECT_EQ(scenario.index.bucketSize(), number(member(scenario.json, "bucketSize")));
    auto* probes = member(scenario.json, "probes");
    ASSERT_GE(length(probes), 40U);
    for (std::size_t i = 0; i < length(probes); ++i) {
        auto* probe = at(probes, i);
        const auto p = point(member(probe, "point"));
        EXPECT_EQ(ids(scenario.index.entitiesAt(p)), strings(member(probe, "all"))) << "probe " << i;
        EXPECT_EQ(ids(scenario.index.entitiesAt(p, world::GeographyKind::block)), strings(member(probe, "blocks"))) << "probe " << i;
    }
}

TEST(W001GeometryIndexParity, QueryBoundsMatchesTypeScriptOrdering) {
    const auto scenario = buildIndex();
    auto* queries = member(scenario.json, "queries");
    for (std::size_t i = 0; i < length(queries); ++i) {
        auto* query = at(queries, i);
        const auto box = bounds(member(query, "bounds"));
        const auto all = scenario.index.queryBounds(box);
        ASSERT_TRUE(all.has_value());
        EXPECT_EQ(ids(*all), strings(member(query, "all"))) << "query " << i;
        const auto neighborhoods = scenario.index.queryBounds(box, world::GeographyKind::neighborhood);
        ASSERT_TRUE(neighborhoods.has_value());
        EXPECT_EQ(ids(*neighborhoods), strings(member(query, "neighborhoods"))) << "query " << i;
    }
}

TEST(W001GeometryIndexParity, NearbyPointsAndChannelsMatchTypeScriptOrdering) {
    const auto scenario = buildIndex();
    auto* nearby = member(scenario.json, "nearby");
    for (std::size_t i = 0; i < length(nearby); ++i) {
        auto* item = at(nearby, i);
        const auto p = point(member(item, "point"));
        const double radius = number(member(item, "radius"));
        const auto all = scenario.index.nearbyPoints(p, radius);
        ASSERT_TRUE(all.has_value());
        EXPECT_EQ(ids(*all), strings(member(item, "all"))) << "nearby " << i;
        const auto bus = scenario.index.nearbyPoints(p, radius, std::string("bus"));
        ASSERT_TRUE(bus.has_value());
        EXPECT_EQ(ids(*bus), strings(member(item, "bus"))) << "nearby " << i;
        const auto channels = scenario.index.channelIdsNear(p, radius);
        ASSERT_TRUE(channels.has_value());
        EXPECT_EQ(*channels, strings(member(item, "channels"))) << "nearby " << i;
    }
}

TEST(W001GeometryIndexParity, ErrorsMatchTypeScriptMessages) {
    auto* scenario = member(fixture().root(), "index");
    auto* errors = member(scenario, "errors");
    const auto invalid = world::GeometryIndex::create({0, 0, 0, 1});
    ASSERT_FALSE(invalid.has_value());
    EXPECT_EQ(invalid.error().message, string(member(errors, "invalidBounds")));

    const auto built = buildIndex();
    const auto query = built.index.queryBounds({1, 1, 1, 2});
    ASSERT_FALSE(query.has_value());
    EXPECT_EQ(query.error().message, string(member(errors, "invalidQuery")));
    const auto radius = built.index.nearbyPoints({0, 0}, -1);
    ASSERT_FALSE(radius.has_value());
    EXPECT_EQ(radius.error().message, string(member(errors, "negativeRadius")));

    auto duplicate = world::GeometryIndex::create(bounds(member(scenario, "worldBounds")));
    ASSERT_TRUE(duplicate.has_value());
    const auto municipality = entity(at(member(scenario, "entities"), 1));
    const std::vector<world::GeographyEntity> twice{municipality, municipality};
    const auto rebuilt = duplicate->rebuild(twice, {});
    ASSERT_FALSE(rebuilt.has_value());
    EXPECT_EQ(rebuilt.error().message, string(member(errors, "duplicate")));

    auto bad_channel = world::GeometryIndex::create(bounds(member(scenario, "worldBounds")));
    ASSERT_TRUE(bad_channel.has_value());
    const std::vector<world::ChannelSegment> channels{{"channel:bad", 0, 24 * 16, 1, 1}};
    ASSERT_TRUE(bad_channel->rebuild({}, channels));
    const auto near = bad_channel->channelIdsNear({0, 0}, 1);
    ASSERT_FALSE(near.has_value());
    EXPECT_EQ(near.error().message, string(member(errors, "channelIndex")));
}
