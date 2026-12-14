#include <gtest/gtest.h>

#include <cmath>
#include <optional>
#include <string>
#include <vector>

#include <civic/world/hydrology/DepressionResolver.hpp>
#include <civic/world/hydrology/DrainageGraph.hpp>
#include <civic/world/hydrology/FloodModel.hpp>
#include <civic/world/hydrology/HydrologyModel.hpp>
#include <civic/world/terrain/LegacyTerrainAdapter.hpp>
#include <civic/world/terrain/TerrainGenerator.hpp>
#include <civic/world/terrain/TerrainGrid.hpp>

#include "WorldFixtureReaders.hpp"

// W003: parity with src/world/hydrology/*.ts and
// src/world/terrain/LegacyTerrainAdapter.ts, replayed from
// cpp/tests/fixtures/parity/world-hydrology.json. Terrain inputs are
// regenerated natively, so these suites also exercise the W002 port.

using namespace civic::test;
namespace world = civic::world;

namespace {

const Fixture& fixture() {
    static const Fixture loaded("world-hydrology.json");
    return loaded;
}

struct HydrologyInputs {
    std::vector<double> elevation;
    std::vector<std::uint8_t> water;
};

HydrologyInputs hydrologyInputs(const world::TerrainField& terrain) {
    HydrologyInputs inputs;
    for (std::int64_t y = 0; y < terrain.height(); ++y) {
        for (std::int64_t x = 0; x < terrain.width(); ++x) {
            inputs.elevation.push_back(terrain.at(x, y).elevation_meters);
            inputs.water.push_back(terrain.at(x, y).surface_water != world::SurfaceWaterClass::none ? 1 : 0);
        }
    }
    return inputs;
}

// Mirrors IMPERVIOUS_SURFACES in scripts/cpp/native-parity-fixtures/world.mjs.
struct StripedSurface final : world::FloodExternalSurface {
    double imperviousFractionAt(std::int64_t x, std::int64_t y) const override { return static_cast<double>((x * 7 + y * 3) % 10) / 10; }
};
struct OverRangeSurface final : world::FloodExternalSurface {
    double imperviousFractionAt(std::int64_t x, std::int64_t y) const override { return static_cast<double>(x - 3) / 5 + static_cast<double>(y) * 0; }
};
struct NanSurface final : world::FloodExternalSurface {
    double imperviousFractionAt(std::int64_t, std::int64_t) const override { return NAN; }
};

std::vector<std::optional<std::int64_t>> receivers(json_object* array) {
    std::vector<std::optional<std::int64_t>> output;
    for (std::size_t index = 0; index < length(array); ++index) {
        auto* item = at(array, index);
        output.push_back(isNull(item) ? std::nullopt : std::optional<std::int64_t>(integer(item)));
    }
    return output;
}

std::vector<std::int64_t> integers(json_object* array) {
    std::vector<std::int64_t> output;
    for (std::size_t index = 0; index < length(array); ++index) output.push_back(integer(at(array, index)));
    return output;
}

void expectNumbers(const std::vector<double>& expected, const std::vector<double>& actual, const std::string& context) {
    ASSERT_EQ(actual.size(), expected.size()) << context;
    std::size_t mismatches = 0;
    for (std::size_t index = 0; index < expected.size(); ++index) {
        if (!sameNumber(expected[index], actual[index]) && ++mismatches <= 3) {
            ADD_FAILURE() << context << "[" << index << "] expected " << expected[index] << " got " << actual[index];
        }
    }
    EXPECT_EQ(mismatches, 0U) << context;
}

void expectHydrology(json_object* expected, const world::HydrologySnapshot& actual, const std::string& context) {
    expectNumbers(numbers(member(expected, "conditioned")), actual.conditioned_elevation_meters, context + " conditioned");
    EXPECT_EQ(actual.receiver, receivers(member(expected, "receiver"))) << context;
    expectNumbers(numbers(member(expected, "accumulation")), actual.flow_accumulation, context + " accumulation");
    EXPECT_EQ(actual.watershed_ids, strings(member(expected, "watershedIds"))) << context;
    expectNumbers(numbers(member(expected, "susceptibility")), actual.flood_susceptibility, context + " susceptibility");
    auto* watersheds = member(expected, "watersheds");
    ASSERT_EQ(actual.watersheds.size(), length(watersheds)) << context;
    for (std::size_t index = 0; index < length(watersheds); ++index) {
        auto* item = at(watersheds, index);
        const world::WatershedRecord record{string(member(item, "id")), integer(member(item, "outletIndex")), integer(member(item, "memberCount")),
                                            number(member(item, "upstreamAreaCells")), optionalString(item, "primaryChannelId")};
        EXPECT_EQ(actual.watersheds[index], record) << context << " watershed " << index;
    }
    auto* channels = member(expected, "channels");
    ASSERT_EQ(actual.channels.size(), length(channels)) << context;
    for (std::size_t index = 0; index < length(channels); ++index) EXPECT_EQ(actual.channels[index], channel(at(channels, index))) << context << " channel " << index;
}

void expectFloods(json_object* floods, const world::TerrainField& terrain, const world::HydrologyModel& hydrology, const std::string& context) {
    const StripedSurface striped;
    const OverRangeSurface over_range;
    for (std::size_t index = 0; index < length(floods); ++index) {
        auto* run = at(floods, index);
        auto* event_json = member(run, "event");
        world::DesignStormEvent event{string(member(event_json, "id")), number(member(event_json, "rainfallMm")), number(member(event_json, "durationHours")), std::nullopt};
        if (hasMember(event_json, "saturationFactor")) event.saturation_factor = number(member(event_json, "saturationFactor"));
        const world::FloodExternalSurface* surface = nullptr;
        if (const auto name = optionalString(run, "surface")) surface = *name == "striped" ? static_cast<const world::FloodExternalSurface*>(&striped) : &over_range;
        const auto result = world::FloodModel{}.run(event, terrain, hydrology, surface);
        const auto label = context + " flood " + event.id;
        ASSERT_TRUE(result.has_value()) << label << ": " << result.error().message;
        auto* expected = member(run, "result");
        EXPECT_EQ(result->event_id, string(member(expected, "eventId"))) << label;
        expectNumbers(numbers(member(expected, "depthMeters")), result->depth_meters, label + " depth");
        EXPECT_EQ(result->rainfall_volume, number(member(expected, "rainfallVolume"))) << label;
        EXPECT_EQ(result->infiltration_volume, number(member(expected, "infiltrationVolume"))) << label;
        EXPECT_EQ(result->retained_channel_surface_volume, number(member(expected, "retainedChannelSurfaceVolume"))) << label;
        EXPECT_EQ(result->overbank_flood_volume, number(member(expected, "overbankFloodVolume"))) << label;
        EXPECT_EQ(result->exported_volume, number(member(expected, "exportedVolume"))) << label;
        EXPECT_EQ(result->balance_error, number(member(expected, "balanceError"))) << label;
    }
}

world::TerrainCell legacyCell(json_object* row) {
    return {number(at(row, 0)), boolean(at(row, 1)), boolean(at(row, 2)), world::parseTerrainBiome(string(at(row, 3))).value()};
}

} // namespace

TEST(W003HydrologyParity, GeneratedWorldsMatchForEveryPreset) {
    auto* worlds = member(fixture().root(), "worlds");
    ASSERT_EQ(length(worlds), 6U);
    for (std::size_t index = 0; index < length(worlds); ++index) {
        auto* item = at(worlds, index);
        const auto config = worldConfig(member(item, "config"));
        const std::string context(world::toString(config.preset));
        TerrainStreams streams(static_cast<std::uint32_t>(integer(member(item, "seed"))));
        const auto terrain = world::generatePhysicalTerrain(config, streams.streams);
        ASSERT_TRUE(terrain.has_value()) << context;
        const auto inputs = hydrologyInputs(*terrain);
        const auto conditioned = world::resolveDepressions(terrain->width(), terrain->height(), inputs.elevation, inputs.water);
        ASSERT_TRUE(conditioned.has_value()) << context;
        const auto hydrology = world::HydrologyModel::build(*terrain, *conditioned);
        ASSERT_TRUE(hydrology.has_value()) << context << ": " << hydrology.error().message;
        expectHydrology(member(item, "hydrology"), hydrology->snapshotAuthoritative(), context);

        const auto graph = world::DrainageGraph::build(terrain->width(), terrain->height(), *conditioned, inputs.water);
        ASSERT_TRUE(graph.has_value()) << context;
        EXPECT_EQ(graph->listOutlets(), integers(member(item, "outlets"))) << context;
        EXPECT_EQ(graph->topologicalOrder(), integers(member(item, "order"))) << context;

        expectFloods(member(item, "floods"), *terrain, *hydrology, context);

        const auto legacy = world::generatedLegacyTerrain(*terrain, *hydrology);
        ASSERT_TRUE(legacy.has_value()) << context;
        auto* expected_legacy = member(item, "legacy");
        ASSERT_EQ(legacy->snapshot().size(), length(expected_legacy)) << context;
        for (std::size_t cell = 0; cell < length(expected_legacy); ++cell) {
            EXPECT_EQ(legacy->snapshot()[cell], legacyCell(at(expected_legacy, cell))) << context << " legacy cell " << cell;
        }
    }
}

TEST(W003HydrologyParity, LegacyWorldMatchesThroughAdapter) {
    auto* item = member(fixture().root(), "legacyWorld");
    const auto grid = world::TerrainGrid::generate(integer(member(item, "width")), integer(member(item, "height")), number(member(item, "seed")));
    ASSERT_TRUE(grid.has_value());
    const auto snapshot = world::snapshotLegacyTerrain(*grid);
    const auto materialized = world::materializeLegacyTerrain(snapshot);
    ASSERT_TRUE(materialized.has_value());
    EXPECT_EQ(materialized->snapshot(), grid->snapshot());
    const auto terrain = world::physicalTerrainFromLegacy(snapshot);
    ASSERT_TRUE(terrain.has_value());
    EXPECT_EQ(terrain->snapshotAuthoritative().samples, sampleRows(member(item, "physical")));
    const auto inputs = hydrologyInputs(*terrain);
    const auto conditioned = world::resolveDepressions(terrain->width(), terrain->height(), inputs.elevation, inputs.water);
    ASSERT_TRUE(conditioned.has_value());
    const auto hydrology = world::HydrologyModel::build(*terrain, *conditioned);
    ASSERT_TRUE(hydrology.has_value());
    expectHydrology(member(item, "hydrology"), hydrology->snapshotAuthoritative(), "legacy");
    expectFloods(member(item, "floods"), *terrain, *hydrology, "legacy");

    const auto restored = world::HydrologyModel::restore(hydrology->snapshotAuthoritative());
    ASSERT_TRUE(restored.has_value());
    const auto sample = restored->sampleAt(4, 3);
    ASSERT_TRUE(sample.has_value());
    const auto index = static_cast<std::size_t>(3 * 30 + 4);
    EXPECT_EQ(sample->watershed_id, hydrology->snapshotAuthoritative().watershed_ids[index]);
    EXPECT_EQ(sample->flood_susceptibility, hydrology->snapshotAuthoritative().flood_susceptibility[index]);
}

TEST(W003HydrologyParity, BasinDepressionFillingAndFlatRoutingMatch) {
    auto* basin = member(fixture().root(), "basin");
    const auto width = integer(member(basin, "width"));
    const auto height = integer(member(basin, "height"));
    const auto raw = numbers(member(basin, "raw"));
    std::vector<std::uint8_t> lake;
    for (const auto value : integers(member(basin, "lake"))) lake.push_back(static_cast<std::uint8_t>(value));
    const auto conditioned = world::resolveDepressions(width, height, raw, lake);
    ASSERT_TRUE(conditioned.has_value());
    EXPECT_EQ(*conditioned, numbers(member(basin, "conditioned")));
    const auto graph = world::DrainageGraph::build(width, height, *conditioned, lake);
    ASSERT_TRUE(graph.has_value());
    EXPECT_EQ(graph->snapshotReceivers(), receivers(member(basin, "receiver")));
    EXPECT_EQ(graph->listOutlets(), integers(member(basin, "outlets")));
    EXPECT_EQ(graph->topologicalOrder(), integers(member(basin, "order")));
}

TEST(W003HydrologyParity, ErrorsMatchTypeScriptMessages) {
    auto* errors = member(fixture().root(), "errors");
    const auto expect = [&](const char* key, const auto& result) {
        ASSERT_FALSE(result.has_value()) << key;
        EXPECT_EQ(result.error().message, string(member(errors, key))) << key;
    };
    expect("resolverDimensions", world::resolveDepressions(0, 1, {}, {}));
    expect("resolverLength", world::resolveDepressions(2, 2, std::vector<double>(3), std::vector<std::uint8_t>(4)));
    expect("resolverFinite", world::resolveDepressions(1, 1, std::vector<double>{NAN}, std::vector<std::uint8_t>(1)));

    auto* basin = member(fixture().root(), "basin");
    const auto width = integer(member(basin, "width"));
    const auto height = integer(member(basin, "height"));
    std::vector<std::uint8_t> lake;
    for (const auto value : integers(member(basin, "lake"))) lake.push_back(static_cast<std::uint8_t>(value));
    expect("undrainedFlat", world::DrainageGraph::build(width, height, numbers(member(basin, "raw")), lake));
    const auto conditioned = world::resolveDepressions(width, height, numbers(member(basin, "raw")), lake);
    expect("drainageIndex", world::DrainageGraph::build(width, height, *conditioned, lake)->receiverIndex(width * height));

    const auto grid = world::TerrainGrid::generate(30, 20, 77);
    const auto terrain = world::physicalTerrainFromLegacy(world::snapshotLegacyTerrain(*grid));
    const auto inputs = hydrologyInputs(*terrain);
    const auto hydrology = world::HydrologyModel::build(*terrain, *world::resolveDepressions(30, 20, inputs.elevation, inputs.water));
    const world::FloodModel flood;
    expect("floodId", flood.run({" \t", 1, 1, std::nullopt}, *terrain, *hydrology));
    expect("floodRain", flood.run({"x", -1, 1, std::nullopt}, *terrain, *hydrology));
    expect("floodDuration", flood.run({"x", 1, INFINITY, std::nullopt}, *terrain, *hydrology));
    expect("floodSaturation", flood.run({"x", 1, 1, 1.5}, *terrain, *hydrology));
    TerrainStreams streams(1);
    const auto small = world::generatePhysicalTerrain({3, 3, 30, world::WorldFormPreset::rolling_uplands}, streams.streams);
    expect("floodDimensions", flood.run({"x", 1, 1, std::nullopt}, *small, *hydrology));
    const NanSurface nan_surface;
    expect("floodImpervious", flood.run({"x", 1, 1, std::nullopt}, *terrain, *hydrology, &nan_surface));
    expect("sampleBounds", hydrology->sampleAt(30, 0));
    expect("buildDimensions", world::HydrologyModel::build(*terrain, std::vector<double>(5)));
    auto bad_receiver = hydrology->snapshotAuthoritative();
    bad_receiver.receiver[0] = 600;
    expect("restoreReceiver", world::HydrologyModel::restore(bad_receiver));
    auto bad_susceptibility = hydrology->snapshotAuthoritative();
    bad_susceptibility.flood_susceptibility[0] = 1.5;
    expect("restoreSusceptibility", world::HydrologyModel::restore(bad_susceptibility));
    expect("legacyDimensions", world::generatedLegacyTerrain(*small, *hydrology));
}
