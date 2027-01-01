# Municipal utility corridors

Inspect a vacant, unowned, surveyed zoned parcel. Under **Utility corridor**, choose **Reserve utility corridor**. The reservation covers the whole existing parcel, not a fictitious pipe or a new parcel. It excludes new private and public buildings, conflicting roads, zone edits and demolition of the reserve. The existing cadastral resurvey also refuses changes that would erase an encumbered parcel.

The Inspector explains refusals on private or occupied land, existing easements and invalid geometry. Choose **Release municipal corridor** on a reserved parcel to restore its ordinary development rights. Only this explicitly named municipal reservation can be released here; third-party access, drainage and utility easements retain their previous semantics. No ownership, money, capacity, utility service or existing building is changed.

## Ownership and persistence

The cadastral graph owns the right. Its existing utility-easement identifier has a reserved municipal namespace, distinct from older utility easements. Two points within a selected cadastral tile anchor it; the legal restriction covers the identified whole parcel. Creation validates the actual parcel, land-title ledger, zoning, occupancy, and other easements, then atomically replaces the survey and derived Plots cache together. The default city has no extra corridor cache allocation. The development auction and public-home plans use the same parcel-derived restriction; roads, zoning, clearing and subdivision consult the existing protected parcel authority.

The original `urbanFabric.easements` save field represents the right. The loader validates identifier, kind, exact anchor, known sole parcel, title, zoning and occupancy. No save schema or version is changed. The two administrative edits are journalled, with normal undo and redo. [BLD-03](BLD03_CORRIDOR_RELOCATION.md) adds a separate atomic relocation edit for construction conflicts, still using this same right and cache.

## Verification

- Domain test distinguishes municipal identity from ordinary utility easements and rejects repeated reservations atomically.
- The private-development auction test compares actual proposals before reservation, during protection and after release. City integration covers actual public-home construction refusal, protected road/zoning/clear/subdivision, wrong-identity refusal, atomic saved state, release, reload, journal replay, occupied and privately held parcels, corrupted anchors and older utility rights.
- Portable browser tests at 1600×1000 and 1024×650 cover the actual Inspector, keyboard, blocked demolition, undo, redo, reload and explicit release.

Broader legal instruments, private easement negotiations, partial rights-of-way and physical utility infrastructure remain outside this slice.

The first exact native suite passed 1,837 tests (zero failures, eight ignored), and the Windows package passed both viewport behavior tests. Full acceptance and a focused test on that packaged game exposed the corridor explanation's 1.2:1 contrast on the light Inspector. The explanation now uses the same normal Inspector paragraph as the existing readable text. The focused smoke checks 4.5:1 standard and 7:1 strong contrast before and after reservation, without removing any instructions or weakening the existing full Inspector contrast test.
