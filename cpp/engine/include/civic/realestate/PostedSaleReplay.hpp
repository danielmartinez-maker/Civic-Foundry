#pragma once

#include <civic/core/Error.hpp>
#include <algorithm>
#include <compare>
#include <cstdint>

namespace civic {
struct SalePostingAccount final {
    std::int64_t cash{}, debt{}, purchases{}, sales{};
    auto operator<=>(const SalePostingAccount&) const = default;
};

struct SalePostingState final {
    SalePostingAccount buyer, seller;
    std::int64_t lenders{}, municipal{}, lastPosted{}, transfers{}, volume{}, taxes{};
    auto operator<=>(const SalePostingState&) const = default;
};

// Diagnostic only. The caller supplies two distinct, already registered accounts for a
// committed sale. This does not move title, change the save format, or own gameplay state.
[[nodiscard]] inline Result<SalePostingState> replayPostedSale(
    SalePostingState initial, std::int64_t sequence, std::int64_t priceCents) {
    constexpr std::int64_t limit = 9007199254740991LL;
    const auto valid = [](auto amount) { return amount >= 0 && amount <= limit; };
    const auto validAccount = [&](const auto& account) {
        return valid(account.cash) && valid(account.debt) &&
            valid(account.purchases) && valid(account.sales);
    };
    const auto validState = [&](const auto& state) {
        return validAccount(state.buyer) && validAccount(state.seller) &&
            state.lenders >= -limit && state.lenders <= limit &&
            valid(state.municipal) && valid(state.lastPosted) &&
            valid(state.transfers) && valid(state.volume) && valid(state.taxes);
    };
    const auto invalid = [] {
        return std::unexpected(make_error(ErrorCode::invalid_argument, "unsafe sale replay amount or sequence"));
    };
    if (!validState(initial) || !valid(sequence) || sequence == 0 || !valid(priceCents)) return invalid();
    if (sequence <= initial.lastPosted) return initial;

    // One-percent transfer tax, rounded half up; all arithmetic stays in integer cents.
    const auto tax = (priceCents + 50) / 100;
    const auto shortfall = std::max<std::int64_t>(0, priceCents + tax - initial.buyer.cash);
    initial.lenders -= shortfall;
    initial.buyer.debt += shortfall;
    initial.buyer.cash += shortfall - priceCents - tax;
    initial.seller.cash += priceCents;
    initial.municipal += tax;
    const auto repay = std::min(initial.seller.debt, initial.seller.cash);
    initial.seller.cash -= repay;
    initial.seller.debt -= repay;
    initial.lenders += repay;
    ++initial.buyer.purchases;
    ++initial.seller.sales;
    ++initial.transfers;
    initial.volume += priceCents;
    initial.taxes += tax;
    initial.lastPosted = sequence;
    if (!validState(initial)) return invalid();
    return initial;
}
} // namespace civic
