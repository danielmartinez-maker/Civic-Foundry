#include <gtest/gtest.h>

#include <cmath>
#include <limits>

#include <civic/core/CoreTypes.hpp>
#include <civic/core/Kernel.hpp>

// K012: parity with src/simulation/core/SimulationClock.ts and types.ts.

TEST(SimulationClockParity, DefaultsMatchTypeScriptClock) {
    const civic::SimulationClock clock;
    EXPECT_EQ(clock.tick(), 0U);
    EXPECT_EQ(clock.speed(), civic::SpeedMode::normal);
}

TEST(SimulationClockParity, SpeedModesMatchTypeScriptUnion) {
    // TS: export type SpeedMode = 0 | 1 | 2 | 4;
    EXPECT_EQ(static_cast<std::uint32_t>(civic::SpeedMode::paused), 0U);
    EXPECT_EQ(static_cast<std::uint32_t>(civic::SpeedMode::normal), 1U);
    EXPECT_EQ(static_cast<std::uint32_t>(civic::SpeedMode::fast), 2U);
    EXPECT_EQ(static_cast<std::uint32_t>(civic::SpeedMode::fastest), 4U);
    for (std::uint32_t value = 0; value < 8U; ++value) {
        EXPECT_EQ(civic::validSpeed(value), value == 0U || value == 1U || value == 2U || value == 4U) << value;
    }
}

TEST(SimulationClockParity, StepAdvancesByWholeTicksIncludingZero) {
    civic::SimulationClock clock;
    ASSERT_TRUE(clock.step(1U));
    ASSERT_TRUE(clock.step(0U));
    ASSERT_TRUE(clock.step(41U));
    EXPECT_EQ(clock.tick(), 42U);
}

TEST(SimulationClockParity, SetSpeedDoesNotTouchTick) {
    civic::SimulationClock clock(7U);
    ASSERT_TRUE(clock.setSpeed(civic::SpeedMode::fastest));
    EXPECT_EQ(clock.speed(), civic::SpeedMode::fastest);
    EXPECT_EQ(clock.tick(), 7U);
    EXPECT_FALSE(clock.setSpeed(static_cast<civic::SpeedMode>(3U)));
    EXPECT_EQ(clock.speed(), civic::SpeedMode::fastest);
}

TEST(SimulationClockParity, RestoreReplacesTickAndSpeed) {
    civic::SimulationClock clock(100U, civic::SpeedMode::fast);
    clock.restore(12U, civic::SpeedMode::paused);
    EXPECT_EQ(clock.tick(), 12U);
    EXPECT_EQ(clock.speed(), civic::SpeedMode::paused);
}

TEST(SimulationClockParity, StepRejectsOverflowInsteadOfWrapping) {
    civic::SimulationClock clock(std::numeric_limits<std::uint64_t>::max() - 1U);
    EXPECT_TRUE(clock.step(1U));
    EXPECT_FALSE(clock.step(1U));
    EXPECT_EQ(clock.tick(), std::numeric_limits<std::uint64_t>::max());
}

TEST(CoreTypesParity, CellKeyUsesJavaScriptNumberFormatting) {
    EXPECT_EQ(civic::cellKey(3, 4), "3,4");
    EXPECT_EQ(civic::cellKey(-0.0, 0), "0,0");
    EXPECT_EQ(civic::cellKey(1.5, -2), "1.5,-2");
    EXPECT_EQ(civic::cellKey(1e21, 1e-7), "1e+21,1e-7");
}

TEST(CoreTypesParity, ClampMatchesMathMaxMinComposition) {
    EXPECT_EQ(civic::clamp(5, 0, 3), 3);
    EXPECT_EQ(civic::clamp(-5, 0, 3), 0);
    EXPECT_EQ(civic::clamp(2, 0, 3), 2);
    // Math.max(min, Math.min(max, v)) returns min when min > max.
    EXPECT_EQ(civic::clamp(2, 5, 1), 5);
    EXPECT_TRUE(std::isnan(civic::clamp(NAN, 0, 1)));
    EXPECT_EQ(civic::clamp01(1.25), 1);
    EXPECT_EQ(civic::clamp01(-0.25), 0);
    EXPECT_EQ(civic::clamp01(0.5), 0.5);
    // Math.max(0, -0) is +0.
    EXPECT_FALSE(std::signbit(civic::clamp01(-0.0)));
}

TEST(CoreTypesParity, ZoneTypeNamesMatchTypeScriptUnion) {
    EXPECT_EQ(civic::toString(civic::ZoneType::residential), "residential");
    EXPECT_EQ(civic::toString(civic::ZoneType::commercial), "commercial");
    EXPECT_EQ(civic::toString(civic::ZoneType::industrial), "industrial");
    EXPECT_EQ(civic::parseZoneType("industrial"), civic::ZoneType::industrial);
    EXPECT_FALSE(civic::parseZoneType("Industrial").has_value());
}
