# High-school preparation

City → Schools → High-school preparation opts into using observed preparation rather than the ordinary graduation estimate. It is off by default; older or untouched cities retain the same graduation rule and save bytes.

Each lifecycle month, the existing high-school allocator supplies actual fractional seat shares by home. The denominator is the same counted real household residents aged 14–17 that supplied demand. For each eligible resident, divide the home's allocated shares by that count, cap at one, multiply once by the existing modeled attendance share, and round down to a thousandth. The resulting seat-equivalent instruction is a conservative allocation of the modeled total, not a claim that each resident literally holds an identified seat. No extra seat, grade, exam, teacher, or diploma is created. Unhoused and unreachable pupils earn zero for that observed month. The elementary catch-up bonus is not applied again.

Person tracks up to 48 observed months and a sum of earned thousandths. The existing seeded age-18 graduation chance uses the average over enabled observed months; the original base chance, tertiary path, event owner and education records remain. Disabling the option pauses observation and returns graduation to the ordinary model; a prior sample remains visible until that person leaves the eligible age window. A new resident has no fabricated history. Modeled preparation is visible in the home's resident Inspector. No individual grades or exams are implied.

In format 2, `attendance.preparation` is omitted when false; each `residents.households[].preparation` optional list contains strictly ordered records of resident ID, observed months and earned milli-seat-months. The original fixed person tuple and frozen legacy migrations remain unchanged. The loader rejects duplicate/stale/non-pupil IDs and invalid bounds.

Tests: existing city high-school allocation, no school, opt-in/off, real graduation behavior, invalid save and round-trip. The dedicated `tests/smoke/rust_school_preparation_smoke.py` exercises both supported viewports.
