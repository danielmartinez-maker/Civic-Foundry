#include <civic/propertymarkets/PropertyMarketsProjection.hpp>
#include <gtest/gtest.h>
#include <json-c/json.h>

#include <cstddef>
#include <initializer_list>
#include <memory>
#include <string>
#include <string_view>

namespace {
using JsonPtr = std::unique_ptr<json_object, decltype(&json_object_put)>;
}

TEST(PropertyMarketsProjection, MatchesTypeScriptFixtureHashes) {
    const std::string directory{CIVIC_PRISM_PROPERTYMARKETS_FIXTURE_DIR};
    JsonPtr inputs{json_object_from_file((directory + "/inputs.json").c_str()), &json_object_put};
    JsonPtr hashes{json_object_from_file((directory + "/hashes.json").c_str()), &json_object_put};
    ASSERT_NE(inputs, nullptr);
    ASSERT_NE(hashes, nullptr);
    for (const char* name : {"initial", "afterSale"}) {
        SCOPED_TRACE(name);
        json_object* snapshot = nullptr;
        json_object* expected = nullptr;
        ASSERT_TRUE(json_object_object_get_ex(inputs.get(), name, &snapshot));
        ASSERT_TRUE(json_object_object_get_ex(hashes.get(), name, &expected));
        const auto projection = civic::projectPropertyMarkets(snapshot);
        ASSERT_TRUE(projection.has_value());
        const auto actual = civic::hashPropertyMarkets(*projection);
        ASSERT_TRUE(actual.has_value());
        EXPECT_EQ(actual->version, 1U);
        json_object* total = nullptr;
        ASSERT_TRUE(json_object_object_get_ex(expected, "value", &total));
        EXPECT_EQ(std::to_string(actual->value), json_object_get_string(total));
        EXPECT_EQ(actual->sections.size() + 1U, static_cast<std::size_t>(json_object_object_length(expected)));
        for (const auto& [section, hash] : actual->sections) {
            json_object* expected_section = nullptr;
            ASSERT_TRUE(json_object_object_get_ex(expected, section.c_str(), &expected_section));
            EXPECT_EQ(std::to_string(hash), json_object_get_string(expected_section));
        }
    }
}

TEST(PropertyMarketsProjection, SortsIdentifiersAndPreservesHistoryWithoutMutation) {
    JsonPtr input{json_tokener_parse(R"({"property":{"holdings":[{"parcelId":"z","reservationValue":12.345},{"parcelId":"a","reservationValue":7.5}],"transactions":[{"parcelIds":["z","a"],"tick":2},{"parcelIds":["a"],"tick":1}]},"markets":{"listings":[{"buildingId":"z"},{"buildingId":"a"}],"comparables":[{"tick":2},{"tick":1}]}})"), &json_object_put};
    ASSERT_NE(input, nullptr);
    const std::string before{json_object_to_json_string_ext(input.get(), JSON_C_TO_STRING_PLAIN)};
    const auto projection = civic::projectPropertyMarkets(input.get());
    ASSERT_TRUE(projection.has_value());
    EXPECT_EQ(before, json_object_to_json_string_ext(input.get(), JSON_C_TO_STRING_PLAIN));
    JsonPtr output{json_tokener_parse(projection->c_str()), &json_object_put};
    ASSERT_NE(output, nullptr);
    json_object* property = nullptr;
    json_object* holdings = nullptr;
    json_object* value = nullptr;
    ASSERT_TRUE(json_object_object_get_ex(output.get(), "property", &property));
    ASSERT_TRUE(json_object_object_get_ex(property, "holdings", &holdings));
    ASSERT_TRUE(json_object_object_get_ex(json_object_array_get_idx(holdings, 0U), "parcelId", &value));
    EXPECT_STREQ(json_object_get_string(value), "a");
    ASSERT_TRUE(json_object_object_get_ex(json_object_array_get_idx(holdings, 1U), "reservationValue", &value));
    EXPECT_EQ(json_object_get_int64(value), 1235);
    json_object* transactions = nullptr;
    ASSERT_TRUE(json_object_object_get_ex(property, "transactions", &transactions));
    ASSERT_TRUE(json_object_object_get_ex(json_object_array_get_idx(transactions, 0U), "tick", &value));
    EXPECT_EQ(json_object_get_int64(value), 2);
    json_object* parcel_ids = nullptr;
    ASSERT_TRUE(json_object_object_get_ex(json_object_array_get_idx(transactions, 0U), "parcelIds", &parcel_ids));
    EXPECT_STREQ(json_object_get_string(json_object_array_get_idx(parcel_ids, 0U)), "a");
}

TEST(PropertyMarketsProjection, RejectsUnsafeCentsAndFractionalCounts) {
    for (const char* name : {"price", "count"}) {
        JsonPtr input{json_tokener_parse(R"({"property":{"holdings":[],"transactions":[]},"markets":{"listings":[]}})"), &json_object_put};
        ASSERT_NE(input, nullptr);
        json_object* markets = nullptr;
        ASSERT_TRUE(json_object_object_get_ex(input.get(), "markets", &markets));
        json_object_object_add(markets, name, json_object_new_double(std::string_view{name} == "price" ? 90071992547409.92 : 1.5));
        EXPECT_FALSE(civic::projectPropertyMarkets(input.get()).has_value());
    }
}
