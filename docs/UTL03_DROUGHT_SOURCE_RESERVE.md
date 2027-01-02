# UTL-03: drought source reserve (PIN 75063)

Open City → Water and droughts to choose **Reserve 20% in droughts**. The rule
leaves floor(one fifth) of each modeled mapped surface intake's already
drought-adjusted, cleanable yield unused. This occurs only during a drought.
The current and worst-drought forecast use the same allocator as ordinary
water supply.

The physical-source selection order, terrain, lift limits, existing
per-source deterministic allocation order and well production stay unchanged.
The selected intake's adjusted shared cap is entered once per source cell
into the existing water allocation budget. Other pumps cannot spend that cap
again. Existing tank water is not withheld, and the withheld amount is not a
new saved stock, payment, ecological recovery measure, or underground supply.
It is a restriction on modeled fresh water extraction, not an environmental
outcome simulation.

Last-pass Inspector readings show the withheld units separately when
positive. The cap in the shared intake reading is the amount available after
the restriction, so the unused part of that cap excludes withheld units.

The choice is a journaled City edit. Optional format 2
`droughtSourceReserve` accepts a boolean and is omitted for disabled cities.
No migration or version change is required. Existing droughts remain determined
by climate and seed, with no new persisted authority.

Verification: generated-map shared-budget and conservation test; existing
ordinary-well comparison, typed invalid-save refusal and exact continuation.
The portable map acceptance uses actual water plants beside the existing
Mountain Valley road, the game’s own forecast and drought status, a
controlled clock in a real drought, and committed Inspector readings at two
viewport sizes.

Remaining: broader source-specific policies, reserves at individual plants,
ecological effects and physical surface-water stocks.
