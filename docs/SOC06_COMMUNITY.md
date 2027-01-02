# Groups of neighbors

Clubs and groups of neighbors help their members through hard times. The city can help them with free rooms, or with rooms and staff. Players choose that in the City panel, under Groups of neighbors.

**What it changes.** Two of the worries that cause [stress](SOC04_STRESS.md) weigh less: little money, and debts for the home. If everybody were in a group, 30% of these worries would be gone. Fewer people under stress means fewer patients, more births, and fewer people who leave.

**Who joins.** That takes time, and people under stress have no time to join:

| Help            | Members in time, if nobody is under stress | Price a month for each resident |
| --------------- | ------------------------------------------ | ------------------------------- |
| None            | 0%                                         | $0                              |
| Free rooms      | 35%                                        | $0.30                           |
| Rooms and staff | 70%                                        | $0.90                           |

If half of the households are under stress, half as many join. Each month the share of members comes 5% closer to that. If the city stops, members leave just as slowly.

**What players see.** How many residents are in a group, how many would be in time, and the price.

**Who owns it.** `Community` in `engine/prism/city/src/community.rs` owns the choice and the share of members. Stress is still worked out from what other systems measure.

**Saves.** The optional field [`community`](SAVE_FORMAT.md#community), absent if there are no groups and the city helps none.

**Not there yet.** Who knows whom, groups with a place on the map, groups that differ by district, and what groups ask of the mayor. The numbers are first guesses.

## Localized neighborhood association (SOC-06 PIN 72768)

In City → Groups of neighbors, select an existing numbered Policy area and
Apply scope. The same Community owner continues to model one aggregate membership
share. When localized, the monthly bill and participation target use actual
residents and measured household stress only at homes inside the painted area;
the stress relief reaches only those homes. The percentages are modeled group
participation, not named memberships or a claim that individual residents know
one another.

To change scopes, turn off support and let the existing share gradually reach
zero; this avoids transferring memberships from the whole city or another area.
When a boundary expands, the modeled membership of residents in the overlapping
cells is preserved and new cells add no inherited members; when cells leave,
their share is discarded. The existing aggregate model applies its bounded share
to the currently housed population, not individual migration histories. Removing
the selected area clears the scope, support and membership in the same edit;
number reuse cannot inherit a program. A current-format optional
`communityArea` contains the existing area number; unknown IDs are invalid.
No new membership stock or save-format bump. Missing scope preserves the ordinary
citywide policy.
