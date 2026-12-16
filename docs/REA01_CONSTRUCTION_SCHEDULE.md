# REA-01: crew delays and construction availability (PIN 31847)

## What changes in play

Before this slice, the contractor book priced a delay during a boom, but the
physical building and the developer's equity used their original dates. New
awards now carry the actual underwriting delay into occupancy. The financing
board in **Housing → Real estate & construction finance** shows the physical
occupancy date, lender date, and equity release for up to eight open projects.
Housing and business systems still consume completions on their established
cadences; the date is when the completed building becomes available, not a
guarantee of a tenant, resident, operating firm, or rent receipt.

The base dates can differ: the lender estimates the canonical candidate's
floor area, while the currently playable building is the legacy prefab.
REA-01 couples the same integer delay to both dates without changing the
zero-delay timetable. In the construction-boom fixture a rowhouse is admitted
at tick 50. The lender's baseline is 103 and the prefab's is 120. A 19-tick
crew delay moves them to 122 and 139 respectively, and equity stays committed
until tick 239 (100 ticks from the later date). A bulldoze at tick 130 is a
cancellation, even though lender construction was already scheduled to end.

## Ownership and bounds

- `DevelopmentFinanceBook` calculates and owns the signed pro forma, contractor
  capacity, and posted debt. No extra cash draws, tuning parameters, or RNG
  streams are added.
- `BuildingSystem` validates the original award, records the adjusted physical
  deadline once at construction start, and waits for it before returning the
  building to occupied systems. New and replacement construction use the same
  seam; the V7 oracle still gets its original completion date.
- `DeveloperMarketSystem` owns the commitment. The nominal completion remains
  immutable for the finance/live-save cross-check. Only the existing capital
  release date moves, and repeating an already-applied or older valid cutoff is
  a no-op. The synchronous settlement hook repays the exact posted debt; when
  bulldozing, it uses the building's actual phase rather than interpreting an
  extended equity hold as evidence that construction is still under way.
- The calendar reads existing award and building data. It resolves at most
  eight linked buildings per panel refresh; it does not change either clock,
  create a ledger, or write to saves.

V28 already preserves the physical completion and commitment release. Existing
in-flight saves are not rescheduled, and the current envelope and rollback
checkpoint need no new fields. Ongoing work remaining under REA-01 is formal
residential lease contracts, including terms, renewals, and contracted rents.
