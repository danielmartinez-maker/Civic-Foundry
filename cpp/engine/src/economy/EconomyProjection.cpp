#include <civic/economy/EconomyProjection.hpp>
#include <civic/core/Utf16Ordinal.hpp>
#include <civic/world/WorldProjection.hpp>
#include "../persistence/detail/SaveV9Json.hpp"
#include "../projection/CanonicalJson.hpp"
#include <json-c/json.h>

#include <algorithm>
#include <cmath>
#include <cstddef>
#include <initializer_list>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

namespace {
using civic::Result;
using JsonPtr = civic::save_v9_detail::JsonPtr;

civic::Error invalid(const char* message) {
    return civic::make_error(civic::ErrorCode::serialization_failure, message);
}

Result<json_object*> normalize(json_object* value) {
    switch (json_object_get_type(value)) {
    case json_type_null: return static_cast<json_object*>(nullptr);
    case json_type_boolean: return json_object_new_boolean(json_object_get_boolean(value));
    case json_type_string:
        return json_object_new_string_len(json_object_get_string(value), json_object_get_string_len(value));
    case json_type_int:
    case json_type_double: {
        const double number = json_object_get_double(value);
        if (!std::isfinite(number) || std::trunc(number) != number ||
            std::abs(number) > 9007199254740991.0) {
            return std::unexpected(invalid("economy number must be a safe integer"));
        }
        const auto result = civic::projection_detail::quantize(number, 1.0);
        if (!result) return std::unexpected(result.error());
        return json_object_new_int64(*result);
    }
    case json_type_array: {
        JsonPtr output{json_object_new_array(), &json_object_put};
        for (std::size_t index = 0; index < json_object_array_length(value); ++index) {
            auto child = normalize(json_object_array_get_idx(value, index));
            if (!child) return std::unexpected(child.error());
            json_object_array_add(output.get(), *child);
        }
        return output.release();
    }
    case json_type_object: {
        JsonPtr output{json_object_new_object(), &json_object_put};
        json_object_object_foreach(value, economy_key, economy_child) {
            auto child = normalize(economy_child);
            if (!child) return std::unexpected(child.error());
            json_object_object_add(output.get(), economy_key, *child);
        }
        return output.release();
    }
    }
    return std::unexpected(invalid("invalid economy value"));
}

std::string_view firmId(json_object* account) {
    json_object* id = nullptr;
    json_object_object_get_ex(account, "firmId", &id);
    return {json_object_get_string(id), static_cast<std::size_t>(json_object_get_string_len(id))};
}
Result<json_object*> sortedAccounts(json_object* source) {
    std::vector<json_object*> accounts;
    for (std::size_t index = 0; index < json_object_array_length(source); ++index) {
        auto* account = json_object_array_get_idx(source, index);
        if (!civic::save_v9_detail::isObject(account)) return std::unexpected(invalid("economy account must be an object"));
        auto id = civic::save_v9_detail::requireField(account, "firmId", json_type_string);
        if (!id) return std::unexpected(id.error());
        accounts.push_back(account);
    }
    std::stable_sort(accounts.begin(), accounts.end(), [](json_object* left, json_object* right) {
        return civic::Utf16OrdinalLess{}(firmId(left), firmId(right));
    });
    JsonPtr sorted{json_object_new_array(), &json_object_put};
    for (auto* account : accounts) {
        auto normalized = normalize(account);
        if (!normalized) return std::unexpected(normalized.error());
        json_object_array_add(sorted.get(), *normalized);
    }
    return sorted.release();
}
}

namespace civic {
Result<std::string> projectEconomy(json_object* snapshot) {
    if (!save_v9_detail::isObject(snapshot)) return std::unexpected(invalid("economy snapshot must be an object"));
    auto source_accounts = save_v9_detail::requireField(snapshot, "accounts", json_type_array);
    if (!source_accounts) return std::unexpected(source_accounts.error());
    auto accounts = sortedAccounts(*source_accounts);
    if (!accounts) return std::unexpected(accounts.error());
    JsonPtr root{json_object_new_object(), &json_object_put};
    auto* account_section = json_object_new_object();
    json_object_object_add(account_section, "accounts", *accounts);
    json_object_object_add(root.get(), "accounts", account_section);
    JsonPtr ledger{json_object_new_object(), &json_object_put};
    for (const char* name : {"balances", "flows", "writtenOff", "insolvencies"}) {
        json_object* value = nullptr;
        if (!json_object_object_get_ex(snapshot, name, &value)) return std::unexpected(invalid("missing economy ledger field"));
        auto normalized = normalize(value);
        if (!normalized) return std::unexpected(normalized.error());
        json_object_object_add(ledger.get(), name, *normalized);
    }
    json_object_object_add(root.get(), "ledger", ledger.release());
    return projection_detail::canonicalJson(root.get());
}
Result<EconomyHash> hashEconomy(std::string_view projection) {
    auto hash = hashWorld(projection);
    if (!hash) return std::unexpected(hash.error());
    EconomyHash result;
    result.value = hash->value;
    result.sections = std::move(hash->sections);
    return result;
}
}
