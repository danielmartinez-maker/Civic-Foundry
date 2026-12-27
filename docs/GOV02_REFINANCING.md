# Lower rates for old bonds

A bond keeps the rate of the day it was sold. If lenders trust the city more now, it can ask them for the rate of today. The list in **Budget → Bonds** has a button for each bond where that saves money.

**What it costs.** Lenders take 1% of what the city still owes on the bond, at once and in cash.

**What it changes.** Only the rate. The city owes as much as before and has as many months left, so each payment is lower.

**The rate of today.** It is worked out as for a new bond with the same term. It follows the usual interest rate, all that the city owes compared with its limit, and [its credit history](GOV05_CREDIT_HISTORY.md). It falls when the city pays its bills for years, earns more or pays another bond back.

**When there is no button.** The city would save no more than the fee, or nobody lends to it: it did not pay all its bills last month, owes more than its limit, owes the region money, or refused to pay its bonds. A council that allows no new debt does not mind, because the city borrows nothing.

**Who owns it.** `Bonds` in `engine/prism/city/src/bonds.rs` owns the rate, as before. `City` in `engine/prism/city/src/city/refinancing.rs` pays the fee through `Treasury`. The offer is worked out when it is asked for, and not stored.

**Saves.** Nothing new. `rate` of a bond in a save can be lower than on the day it was sold.

**Not there yet.** Another term for an old bond, one bond for several old ones, and lenders who ask for more when they lose interest.
