# Municipal rental covenants

Inspect an existing privately owned residential building with renters. The
Municipal rental covenant section quotes its current gross monthly rental
offer and a fixed ceiling at 90% of that offer, in whole cents (rounded down).
Choose 3, 6, or 12 monthly bills. The city applies this building-specific
policy immediately; it does not simulate a private owner's consent, create
a lease, or spend city money. The actual rent is the lowest of the market
offer, any citywide rent limit, and the covenant ceiling. Lower-income rent
aid is recalculated against that actual rent. Owners receive payments under
the existing property and household books, and the existing upkeep model
sees the rent held back.

For example, a three-month covenant applied at tick 123 covers monthly
bills at ticks 150, 200 and 250. It expires at the regular market reappraisal
at tick 256. The next quoted covenant reflects today's actual rent.
The player cannot cancel or stack the covenant before expiry.

A covenant binds the building's stable identity rather than the coordinate
where it stands. Demolition retires it. It does not pass to a replacement
building, and it cannot be imposed on public homes. Ownership changes of
the same existing building do not end the municipal policy.

Applying the covenant keeps every published asking price unchanged,
changes only the selected building’s ceiling, and does not move residents.
The normal monthly market reappraisal still takes place. The current quote
is rechecked when applying, including the selected identity, gross monthly
offer and first bill date. A changed quote is
refused without modifying the city. Active covenants show the ceiling and
expiry in the Inspector and survive save/reload.

Without any covenant, the ordinary citywide rent-limit rules are unchanged;
the format-2 optional list is absent.
