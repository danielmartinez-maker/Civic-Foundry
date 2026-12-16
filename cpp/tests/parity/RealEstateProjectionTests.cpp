#include <civic/realestate/RealEstateProjection.hpp>
#include <civic/realestate/PostedSaleReplay.hpp>
#include <gtest/gtest.h>
#include <json-c/json.h>

#include <cstddef>
#include <initializer_list>
#include <memory>
#include <string>

namespace {
using JsonPtr = std::unique_ptr<json_object, decltype(&json_object_put)>;
}

TEST(RealEstateProjection, MatchesTypeScriptFixtureHashes) {
    const std::string directory{CIVIC_PRISM_REALESTATE_FIXTURE_DIR};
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
        const auto projection = civic::projectRealEstate(snapshot);
        ASSERT_TRUE(projection.has_value());
        const auto actual = civic::hashRealEstate(*projection);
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

TEST(RealEstateProjection, SortsOwnersWithoutMutatingSnapshot) {
    JsonPtr input{json_tokener_parse(R"({"owners":[{"ownerId":"z","cash":-10},{"ownerId":"a","cash":10}],"balances":{"region":0},"lastPostedTransaction":0,"transfers":0,"transferVolume":0,"transferTaxes":0})"), &json_object_put};
    ASSERT_NE(input, nullptr);
    const std::string before{json_object_to_json_string_ext(input.get(), JSON_C_TO_STRING_PLAIN)};
    const auto projection = civic::projectRealEstate(input.get());
    ASSERT_TRUE(projection.has_value());
    EXPECT_EQ(before, json_object_to_json_string_ext(input.get(), JSON_C_TO_STRING_PLAIN));
    JsonPtr output{json_tokener_parse(projection->c_str()), &json_object_put};
    ASSERT_NE(output, nullptr);
    json_object* owners = nullptr;
    json_object* id = nullptr;
    ASSERT_TRUE(json_object_object_get_ex(output.get(), "owners", &owners));
    ASSERT_TRUE(json_object_object_get_ex(json_object_array_get_idx(owners, 0U), "ownerId", &id));
    EXPECT_STREQ(json_object_get_string(id), "a");
}

TEST(RealEstateProjection, RejectsFractionalAndUnsafeLedgerAmounts) {
    for (const double amount : {1.5, 9007199254740992.0}) {
        JsonPtr input{json_tokener_parse(R"({"owners":[],"balances":{},"lastPostedTransaction":0,"transfers":0,"transferVolume":0,"transferTaxes":0})"), &json_object_put};
        ASSERT_NE(input, nullptr);
        json_object_object_add(input.get(), "transferVolume", json_object_new_double(amount));
        EXPECT_FALSE(civic::projectRealEstate(input.get()).has_value());
    }
}

TEST(RealEstateProjection, ReplaysPostedSaleWithoutLoadingPostSaleState) {
    const std::string directory{CIVIC_PRISM_REALESTATE_FIXTURE_DIR};
    JsonPtr inputs{json_object_from_file((directory + "/inputs.json").c_str()), &json_object_put};
    ASSERT_NE(inputs, nullptr);
    const auto readCents = [](json_object* object, const char* field) -> std::int64_t {
        json_object* value = nullptr;
        if (!object || !json_object_object_get_ex(object, field, &value) ||
            !json_object_is_type(value, json_type_int)) {
            ADD_FAILURE() << "Missing integer fixture field: " << field;
            return 0;
        }
        return json_object_get_int64(value);
    };
    const auto readState = [&](const char* name) {
        const auto snapshot = json_object_object_get(inputs.get(), name);
        const auto owners = json_object_object_get(snapshot, "owners");
        const auto balances = json_object_object_get(snapshot, "balances");
        const auto readAccount = [&](std::size_t index, const char* id) {
            auto* owner = json_object_array_get_idx(owners, index);
            auto* ownerId = json_object_object_get(owner, "ownerId");
            EXPECT_STREQ(json_object_get_string(ownerId), id);
            return civic::SalePostingAccount{readCents(owner, "cash"), readCents(owner, "debt"),
                readCents(owner, "purchases"), readCents(owner, "sales")};
        };
        return civic::SalePostingState{readAccount(0, "owner:a"), readAccount(1, "owner:z"),
            readCents(balances, "lenders"), readCents(balances, "municipal"),
            readCents(snapshot, "lastPostedTransaction"), readCents(snapshot, "transfers"),
            readCents(snapshot, "transferVolume"), readCents(snapshot, "transferTaxes")};
    };
    const auto initial = readState("initial");
    const auto actual = civic::replayPostedSale(initial, 1, 100000);
    ASSERT_TRUE(actual.has_value());
    EXPECT_EQ(*actual, readState("afterSale"));
    EXPECT_EQ(civic::replayPostedSale(*actual, 1, 100000), actual);
    EXPECT_EQ(civic::replayPostedSale(initial, 1, 100000), actual);
}

TEST(RealEstateProjection, SaleReplayRepaysSellerDebtAndConservesCash) {
    civic::SalePostingState initial{};
    initial.buyer.cash = 150;
    initial.seller.debt = 30;
    const auto actual = civic::replayPostedSale(initial, 1, 150);
    ASSERT_TRUE(actual.has_value());
    EXPECT_EQ(actual->taxes, 2);
    EXPECT_EQ(actual->buyer.cash, 0);
    EXPECT_EQ(actual->buyer.debt, 2);
    EXPECT_EQ(actual->seller.debt, 0);
    EXPECT_EQ(actual->lenders, 28);
    EXPECT_EQ(actual->seller.cash + actual->municipal + actual->lenders, 150);
    EXPECT_FALSE(civic::replayPostedSale(initial, 2, -1).has_value());
    EXPECT_FALSE(civic::replayPostedSale(initial, 2, 9007199254740991LL).has_value());
}
