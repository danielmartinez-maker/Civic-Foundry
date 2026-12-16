#include <civic/economy/EconomyProjection.hpp>
#include <gtest/gtest.h>
#include <json-c/json.h>

#include <cstddef>
#include <initializer_list>
#include <limits>
#include <memory>
#include <string>

namespace {
using JsonPtr = std::unique_ptr<json_object, decltype(&json_object_put)>;
}

TEST(EconomyProjection, RejectsFractionalAndUnsafeNumbersAtAnyDepth) {
    for (const double number : {-9007199254740992.0, -1.5, -0.5, 0.5, 1.5, 9007199254740992.0,
                                std::numeric_limits<double>::infinity()}) {
        SCOPED_TRACE(number);
        JsonPtr input{json_tokener_parse(R"({"accounts":[{"firmId":"a","last":{}}],"balances":{},"flows":{},"writtenOff":0,"insolvencies":0})"), &json_object_put};
        json_object* accounts = nullptr;
        json_object* last = nullptr;
        ASSERT_TRUE(json_object_object_get_ex(input.get(), "accounts", &accounts));
        auto* account = json_object_array_get_idx(accounts, 0U);
        ASSERT_TRUE(json_object_object_get_ex(account, "last", &last));
        json_object_object_add(last, "revenue", json_object_new_double(number));
        EXPECT_FALSE(civic::projectEconomy(input.get()).has_value());
    }
}

TEST(EconomyProjection, SortsAccountsWithoutMutatingInputAndIsolatesChanges) {
    JsonPtr input{json_tokener_parse(R"({"accounts":[{"firmId":"z","cash":0},{"firmId":"a","cash":9007199254740991}],"balances":{"region":-9007199254740991},"flows":{"revenue":0},"writtenOff":0,"insolvencies":0})"), &json_object_put};
    ASSERT_NE(input, nullptr);
    const std::string before{json_object_to_json_string_ext(input.get(), JSON_C_TO_STRING_PLAIN)};
    const auto projection = civic::projectEconomy(input.get());
    ASSERT_TRUE(projection.has_value());
    EXPECT_EQ(before, json_object_to_json_string_ext(input.get(), JSON_C_TO_STRING_PLAIN));
    JsonPtr output{json_tokener_parse(projection->c_str()), &json_object_put};
    ASSERT_NE(output, nullptr);
    json_object* account_section = nullptr;
    json_object* accounts = nullptr;
    json_object* firm_id = nullptr;
    ASSERT_TRUE(json_object_object_get_ex(output.get(), "accounts", &account_section));
    ASSERT_TRUE(json_object_object_get_ex(account_section, "accounts", &accounts));
    ASSERT_TRUE(json_object_object_get_ex(json_object_array_get_idx(accounts, 0U), "firmId", &firm_id));
    EXPECT_STREQ(json_object_get_string(firm_id), "a");
    const auto original = civic::hashEconomy(*projection);
    ASSERT_TRUE(original.has_value());
    ASSERT_EQ(original->sections.size(), 2U);
    json_object* source_accounts = nullptr;
    ASSERT_TRUE(json_object_object_get_ex(input.get(), "accounts", &source_accounts));
    json_object_object_add(json_object_array_get_idx(source_accounts, 0U), "cash", json_object_new_int(1));
    const auto changed_accounts_projection = civic::projectEconomy(input.get());
    ASSERT_TRUE(changed_accounts_projection.has_value());
    const auto changed_accounts = civic::hashEconomy(*changed_accounts_projection);
    ASSERT_TRUE(changed_accounts.has_value());
    EXPECT_NE(original->sections.at("accounts"), changed_accounts->sections.at("accounts"));
    EXPECT_EQ(original->sections.at("ledger"), changed_accounts->sections.at("ledger"));
    json_object* flows = nullptr;
    ASSERT_TRUE(json_object_object_get_ex(input.get(), "flows", &flows));
    json_object_object_add(flows, "revenue", json_object_new_int(1));
    const auto changed_ledger_projection = civic::projectEconomy(input.get());
    ASSERT_TRUE(changed_ledger_projection.has_value());
    const auto changed_ledger = civic::hashEconomy(*changed_ledger_projection);
    ASSERT_TRUE(changed_ledger.has_value());
    EXPECT_EQ(changed_accounts->sections.at("accounts"), changed_ledger->sections.at("accounts"));
    EXPECT_NE(changed_accounts->sections.at("ledger"), changed_ledger->sections.at("ledger"));
}

TEST(EconomyProjection, MatchesTypeScriptFixtureHashes) {
    const std::string directory{CIVIC_PRISM_ECONOMY_FIXTURE_DIR};
    JsonPtr inputs{json_object_from_file((directory + "/inputs.json").c_str()), &json_object_put};
    JsonPtr hashes{json_object_from_file((directory + "/hashes.json").c_str()), &json_object_put};
    ASSERT_NE(inputs, nullptr);
    ASSERT_NE(hashes, nullptr);
    for (const char* name : {"initial", "after1200", "after1500"}) {
        SCOPED_TRACE(name);
        json_object* snapshot = nullptr;
        json_object* expected = nullptr;
        ASSERT_TRUE(json_object_object_get_ex(inputs.get(), name, &snapshot));
        ASSERT_TRUE(json_object_object_get_ex(hashes.get(), name, &expected));
        const auto projection = civic::projectEconomy(snapshot);
        ASSERT_TRUE(projection.has_value());
        const auto actual = civic::hashEconomy(*projection);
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
