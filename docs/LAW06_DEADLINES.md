# Deadlines for permits

Everybody who wants to build privately needs a permit first. The city can promise to decide in half of the time.

| A project                                  | Without | With deadlines |
| ------------------------------------------ | ------: | -------------: |
| Small, as zoning wants it                  |      25 |             15 |
| Small, with a [hearing](LAW01_HEARINGS.md) |      75 |             40 |

The numbers are ticks until the permit is there; 50 ticks are a month. Planning the project itself takes 5 of them, and the city cannot change that. A review of a larger building also takes half of the time.

**What it costs.** Extra staff for $250 for each new project, which the next settlement pays.

**What changes.** Homes, shops and factories come sooner where people want to build and lenders give a loan. In a city where nobody builds, nothing changes and nothing is paid. Projects that asked for a permit before go on as they were.

**What players see.** The City panel, under Public hearings, has the choice, what it costs, and what is not paid yet.

**Who owns it.** `Deadlines` in `engine/prism/city/src/deadlines.rs`. `Permits` in `city/src/property/permits.rs` works out when a permit is there.

**Saves.** The optional field [`deadlines`](SAVE_FORMAT.md#deadlines).

**Also available.** A paid [written continuance](LAW06_APPEAL_CONTINUANCE.md) for an unanswered firm appeal.

**Not there yet.** Other appeal deadlines, elections or the city's own projects, and fees for late decisions. The prices are first guesses.
