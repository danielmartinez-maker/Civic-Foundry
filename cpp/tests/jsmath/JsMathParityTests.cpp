#include <gtest/gtest.h>

#include <cmath>
#include <functional>
#include <map>
#include <string>

#include <civic/jsmath/JsMath.hpp>
#include <civic/jsmath/JsString.hpp>

#include "../support/ParityFixture.hpp"

using civic::test::at;
using civic::test::bitsToDouble;
using civic::test::doubleBits;
using civic::test::length;
using civic::test::member;

namespace {

// NaN payloads are not observable from JavaScript; compare NaN by class.
bool sameBits(double expected, double actual) {
    if (std::isnan(expected)) return std::isnan(actual);
    return doubleBits(expected) == doubleBits(actual);
}

const civic::test::Fixture& fixture() {
    static const civic::test::Fixture loaded("jsmath.json");
    return loaded;
}

} // namespace

TEST(JsMathParity, UnaryFunctionsMatchNodeBitForBit) {
    const std::map<std::string, std::function<double(double)>> functions{
        {"sin", [](double x) { return civic::js::sin(x); }},
        {"cos", [](double x) { return civic::js::cos(x); }},
        {"exp", [](double x) { return civic::js::exp(x); }},
        {"log1p", [](double x) { return civic::js::log1p(x); }},
        {"sqrt", [](double x) { return civic::js::sqrt(x); }},
        {"round", [](double x) { return civic::js::round(x); }},
        {"floor", [](double x) { return civic::js::floor(x); }},
        {"ceil", [](double x) { return civic::js::ceil(x); }},
    };
    auto* unary = member(fixture().root(), "unary");
    for (const auto& [name, function] : functions) {
        auto* cases = member(unary, name.c_str());
        ASSERT_GT(length(cases), 300U) << name;
        for (std::size_t index = 0; index < length(cases); ++index) {
            const double input = bitsToDouble(at(at(cases, index), 0));
            const double expected = bitsToDouble(at(at(cases, index), 1));
            EXPECT_TRUE(sameBits(expected, function(input))) << name << "(" << input << ")";
        }
    }
}

TEST(JsMathParity, BinaryFunctionsMatchNodeBitForBit) {
    const std::map<std::string, std::function<double(double, double)>> functions{
        {"atan2", [](double a, double b) { return civic::js::atan2(a, b); }},
        {"hypot", [](double a, double b) { return civic::js::hypot(a, b); }},
        {"min", [](double a, double b) { return civic::js::min(a, b); }},
        {"max", [](double a, double b) { return civic::js::max(a, b); }},
        {"pow", [](double a, double b) { return civic::js::pow(a, b); }},
    };
    auto* binary = member(fixture().root(), "binary");
    for (const auto& [name, function] : functions) {
        auto* cases = member(binary, name.c_str());
        ASSERT_GT(length(cases), 300U) << name;
        for (std::size_t index = 0; index < length(cases); ++index) {
            const double a = bitsToDouble(at(at(cases, index), 0));
            const double b = bitsToDouble(at(at(cases, index), 1));
            const double expected = bitsToDouble(at(at(cases, index), 2));
            EXPECT_TRUE(sameBits(expected, function(a, b))) << name << "(" << a << ", " << b << ")";
        }
    }
}

TEST(JsMathParity, ToFixedMatchesEcmaScriptIncludingExactTies) {
    auto* cases = member(fixture().root(), "toFixed");
    ASSERT_GT(length(cases), 1000U);
    for (std::size_t index = 0; index < length(cases); ++index) {
        auto* item = at(cases, index);
        const double input = bitsToDouble(at(item, 0));
        const int digits = static_cast<int>(civic::test::integer(at(item, 1)));
        EXPECT_EQ(civic::js::toFixed(input, digits), civic::test::string(at(item, 2))) << input << " digits " << digits;
        EXPECT_TRUE(sameBits(bitsToDouble(at(item, 3)), civic::js::roundFixed(input, digits))) << input << " digits " << digits;
    }
    EXPECT_EQ(civic::js::toFixed(0.0078125, 6), "0.007813");
    EXPECT_EQ(civic::js::toFixed(2.5, 0), "3");
    EXPECT_EQ(civic::js::toFixed(-2.5, 0), "-3");
}

TEST(JsMathParity, ToStringMatchesNumberToString) {
    auto* cases = member(fixture().root(), "toString");
    for (std::size_t index = 0; index < length(cases); ++index) {
        const double input = bitsToDouble(at(at(cases, index), 0));
        EXPECT_EQ(civic::js::toString(input), civic::test::string(at(at(cases, index), 1)));
    }
}

TEST(JsMathParity, IntegerAndFinitePredicatesFollowNumberSemantics) {
    EXPECT_TRUE(civic::js::isInteger(3.0));
    EXPECT_TRUE(civic::js::isInteger(-0.0));
    EXPECT_FALSE(civic::js::isInteger(3.5));
    EXPECT_FALSE(civic::js::isInteger(INFINITY));
    EXPECT_FALSE(civic::js::isInteger(NAN));
    EXPECT_FALSE(civic::js::isFinite(-INFINITY));
    EXPECT_TRUE(civic::js::isFinite(1e308));
}

TEST(JsStringParity, LocaleCompareMatchesIcuRootCollationForAscii) {
    auto* cases = member(fixture().root(), "localeCompare");
    ASSERT_GT(length(cases), 1500U);
    for (std::size_t index = 0; index < length(cases); ++index) {
        auto* item = at(cases, index);
        const std::string a = civic::test::string(at(item, 0));
        const std::string b = civic::test::string(at(item, 1));
        EXPECT_EQ(civic::js::localeCompare(a, b), static_cast<int>(civic::test::integer(at(item, 2)))) << '"' << a << "\" vs \"" << b << '"';
    }
}

TEST(JsStringParity, NonAsciiFallsBackToUtf16OrderAndIsFlagged) {
    EXPECT_TRUE(civic::js::isLocaleCompareExact("block:0001"));
    EXPECT_FALSE(civic::js::isLocaleCompareExact("\xC3\xA9"));
    EXPECT_LT(civic::js::localeCompare("a", "\xC3\xA9"), 0);
}
