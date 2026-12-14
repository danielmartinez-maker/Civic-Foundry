#include <gtest/gtest.h>

#include <cmath>
#include <map>
#include <string>
#include <vector>

#include <civic/world/generation/WorldGenerationConfig.hpp>
#include <civic/world/terrain/SoilModel.hpp>
#include <civic/world/terrain/TerrainField.hpp>
#include <civic/world/terrain/TerrainGenerator.hpp>
#include <civic/world/terrain/TerrainGrid.hpp>

#include "WorldFixtureReaders.hpp"

// W002: parity with src/world/terrain/{SoilModel,TerrainField,TerrainGrid,
// TerrainGenerator}.ts and src/world/generation/WorldGenerationConfig.ts,
// replayed from cpp/tests/fixtures/parity/world-terrain.json.

using namespace civic::test;
namespace world = civic::world;

namespace {

const Fixture& fixture() {
    static const Fixture loaded("world-terrain.json");
    return loaded;
}

world::LandPreparationInputs preparationInput(json_object* input) {
    return {number(member(input, "slope")), world::parseSoilClass(string(member(input, "soilClass"))).value(), number(member(input, "bedrockDepthMeters")),
            number(member(input, "groundwaterDepthMeters")), number(member(input, "contaminationIndex")), number(member(input, "floodSusceptibility"))};
}

} // namespace

TEST(W002SoilModelParity, PropertiesTableMatchesTypeScript) {
    auto* rows = member(fixture().root(), "soilProperties");
    ASSERT_EQ(length(rows), world::soil_properties.size());
    for (std::size_t index = 0; index < length(rows); ++index) {
        auto* row = at(rows, index);
        const auto soil = world::parseSoilClass(string(member(row, "soil"))).value();
        const auto& properties = world::soilProperties(soil);
        EXPECT_EQ(properties.infiltration_mm_per_hour, number(member(row, "infiltrationMmPerHour")));
        EXPECT_EQ(properties.bearing_capacity_kpa, number(member(row, "bearingCapacityKpa")));
        EXPECT_EQ(properties.erodibility, number(member(row, "erodibility")));
        EXPECT_EQ(properties.preparation_base, number(member(row, "preparationBase")));
    }
}

TEST(W002SoilModelParity, LandPreparationMultiplierMatchesBitForBit) {
    auto* cases = member(fixture().root(), "preparation");
    ASSERT_GE(length(cases), 300U);
    for (std::size_t index = 0; index < length(cases); ++index) {
        auto* item = at(cases, index);
        const auto result = world::calculateLandPreparationMultiplier(preparationInput(member(item, "input")));
        ASSERT_TRUE(result.has_value()) << index;
        EXPECT_EQ(*result, number(member(item, "multiplier"))) << index;
    }
    auto* errors = member(fixture().root(), "preparationErrors");
    for (std::size_t index = 0; index < length(errors); ++index) {
        auto* item = at(errors, index);
        const auto result = world::calculateLandPreparationMultiplier(preparationInput(member(item, "input")));
        ASSERT_FALSE(result.has_value());
        EXPECT_EQ(result.error().message, string(member(item, "error")));
    }
    world::LandPreparationInputs non_finite{};
    non_finite.groundwater_depth_meters = INFINITY;
    EXPECT_EQ(world::calculateLandPreparationMultiplier(non_finite).error().message, "groundwaterDepthMeters must be finite");
}

TEST(W002WorldGenerationConfigParity, ResolvesDefaultsAndRejectsInvalidInput) {
    auto* cases = member(fixture().root(), "configs");
    for (std::size_t index = 0; index < length(cases); ++index) {
        auto* item = at(cases, index);
        auto* input = member(item, "input");
        world::WorldGenerationConfigInput parsed;
        if (hasMember(input, "width")) parsed.width = number(member(input, "width"));
        if (hasMember(input, "height")) parsed.height = number(member(input, "height"));
        if (hasMember(input, "metersPerCell")) parsed.meters_per_cell = number(member(input, "metersPerCell"));
        if (hasMember(input, "preset")) parsed.preset = string(member(input, "preset"));
        const auto resolved = world::resolveWorldGenerationConfig(parsed);
        if (hasMember(item, "error")) {
            ASSERT_FALSE(resolved.has_value()) << index;
            EXPECT_EQ(resolved.error().message, string(member(item, "error"))) << index;
        } else {
            ASSERT_TRUE(resolved.has_value()) << index;
            EXPECT_EQ(*resolved, worldConfig(member(item, "config"))) << index;
        }
    }
}

TEST(W002TerrainGeneratorParity, EveryPresetAndShapeMatchesBitForBit) {
    auto* cases = member(fixture().root(), "generated");
    ASSERT_EQ(length(cases), 25U);
    for (std::size_t index = 0; index < length(cases); ++index) {
        auto* item = at(cases, index);
        const auto config = worldConfig(member(item, "config"));
        TerrainStreams streams(static_cast<std::uint32_t>(integer(member(item, "seed"))));
        const auto field = world::generatePhysicalTerrain(config, streams.streams);
        ASSERT_TRUE(field.has_value()) << index << ": " << field.error().message;
        const auto expected = sampleRows(member(item, "samples"));
        const auto actual = field->snapshotAuthoritative().samples;
        ASSERT_EQ(actual.size(), expected.size()) << index;
        std::size_t mismatches = 0;
        for (std::size_t cell = 0; cell < expected.size(); ++cell) {
            if (!(actual[cell] == expected[cell])) {
                if (++mismatches <= 3) ADD_FAILURE() << "case " << index << " (" << world::toString(config.preset) << ") cell " << cell << ": expected " << describe(expected[cell]) << " got " << describe(actual[cell]);
            }
        }
        EXPECT_EQ(mismatches, 0U) << "case " << index;
    }
}

TEST(W002TerrainGridParity, LegacyGenerationMatchesForJavaScriptSeeds) {
    auto* cases = member(fixture().root(), "legacy");
    for (std::size_t index = 0; index < length(cases); ++index) {
        auto* item = at(cases, index);
        const auto grid = world::TerrainGrid::generate(integer(member(item, "width")), integer(member(item, "height")), number(member(item, "seed")));
        ASSERT_TRUE(grid.has_value());
        auto* cells = member(item, "cells");
        ASSERT_EQ(grid->snapshot().size(), length(cells));
        for (std::size_t cell = 0; cell < length(cells); ++cell) {
            auto* row = at(cells, cell);
            const world::TerrainCell expected{number(at(row, 0)), boolean(at(row, 1)), boolean(at(row, 2)), world::parseTerrainBiome(string(at(row, 3))).value()};
            EXPECT_EQ(grid->snapshot()[cell], expected) << "case " << index << " cell " << cell;
        }
    }
}

TEST(W002TerrainFieldParity, ValidationErrorsMatchTypeScriptMessages) {
    std::map<std::string, std::string> expected;
    auto* errors = member(fixture().root(), "fieldErrors");
    for (std::size_t index = 0; index < length(errors); ++index) expected[string(member(at(errors, index), "name"))] = string(member(at(errors, index), "error"));
    const auto base = sampleRows(member(member(fixture().root(), "derivedBuildable"), "input"));
    const auto mutate = [&](auto patch) {
        auto samples = base;
        patch(samples[0]);
        return world::TerrainField::fromSamples(2, 1, 30, samples);
    };
    EXPECT_EQ(world::TerrainField::fromSamples(0, 1, 30, {}).error().message, expected["dimensions"]);
    EXPECT_EQ(world::TerrainField::fromSamples(2, 1, INFINITY, base).error().message, expected["metersPerCell"]);
    EXPECT_EQ(world::TerrainField::fromSamples(3, 1, 30, base).error().message, expected["count"]);
    EXPECT_EQ(mutate([](auto& s) { s.aspect_radians = NAN; }).error().message, expected["nonFinite"]);
    EXPECT_EQ(mutate([](auto& s) { s.slope = -0.1; }).error().message, expected["negativeSlope"]);
    EXPECT_EQ(mutate([](auto& s) { s.bearing_capacity_kpa = 0; }).error().message, expected["zeroBearing"]);
    EXPECT_EQ(mutate([](auto& s) { s.contamination_index = 1.5; }).error().message, expected["contamination"]);
    EXPECT_EQ(mutate([](auto& s) { s.land_preparation_multiplier = 0; }).error().message, expected["preparation"]);
    EXPECT_EQ(world::TerrainField::fromSamples(2, 1, 30, base)->getPhysical(2, 0).error().message, expected["outOfBounds"]);
    EXPECT_EQ(world::TerrainGrid::generate(2, 2, 1)->get(-1, 0).error().message, expected["gridOutOfBounds"]);
    EXPECT_EQ(world::TerrainGrid::generate(0, 2, 1).error().message, expected["gridDimensions"]);
}

TEST(W002TerrainFieldParity, BuildableIsDerivedFromSlopeAndSurfaceWater) {
    auto samples = sampleRows(member(member(fixture().root(), "derivedBuildable"), "input"));
    samples[0].slope = 0.71;
    samples[0].buildable = true;
    samples[1].surface_water = world::SurfaceWaterClass::lake;
    samples[1].buildable = true;
    const auto field = world::TerrainField::fromSamples(2, 1, 30, samples);
    ASSERT_TRUE(field.has_value());
    auto* output = member(member(fixture().root(), "derivedBuildable"), "output");
    EXPECT_EQ(field->isBuildable(0, 0), boolean(at(output, 0)));
    EXPECT_EQ(field->isBuildable(1, 0), boolean(at(output, 1)));
    EXPECT_FALSE(field->isBuildable(5, 0));
    const auto restored = world::TerrainField::restore(field->snapshotAuthoritative());
    ASSERT_TRUE(restored.has_value());
    EXPECT_EQ(restored->snapshotAuthoritative().samples, field->snapshotAuthoritative().samples);
}
