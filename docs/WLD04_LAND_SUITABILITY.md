# WLD-04: Land suitability and terrain construction costs

> The scripts and tests named here belonged to the TypeScript game, which is [retired](adr/0005-retire-typescript.md). They are in commit `0926cf72`.

Task: **WLD-04**, claim PIN **18228**. This document describes the implemented derived-site decision contract. It does not replace the canonical roadmap or the authoritative terrain/hydrology models.

## Existing baseline and gap

Before WLD-04, `WorldFoundation` already held immutable terrain and hydrology, and `calculateLandPreparationMultiplier` raised road and development costs for difficult sites on generated worlds. Legacy imported/direct-terrain worlds intentionally retained multiplier 1. Development underwriting, however, did not expose a distinct engineering suitability assessment or reject a physically excluded site when evaluated directly; zoning legality and engineering buildability were conflated by omission. No terrain or hydrology state needed to be duplicated.

## Authority, units and cadence

`TerrainField` remains authoritative for buildability, surface-water class, unitless slope, bearing capacity (kPa), groundwater depth (meters), and contamination index [0,1]. `HydrologyModel` remains authoritative for flood susceptibility [0,1]. `WorldFoundation.suitabilityAt(x,y)` derives an immutable answer on demand at the existing integer terrain cell, without caching, mutation, new events, RNG calls or save fields. It also provides the existing preparation multiplier (unitless). Coordinates outside the field throw.

The result is `{status, constraints, rejectionReasons, preparationMultiplier}`:

- `suitable`: no hard exclusions or recorded conditional engineering issues.
- `conditional`: development remains allowable on physical grounds, but the caller can inspect named foundation, grading, groundwater, flood and remediation constraints. Existing cost factors already respond to these same physical variables; the assessment does not levy a second charge.
- `excluded`: unbuildable surface water, slope greater than 0.70, or the terrain owner's explicit no-build state. It is rejected by legacy and canonical feasibility calculations, independently of zoning.

Reasons have deterministic ordering and stable identifiers: `terrain-surface-water`, `terrain-steep-slope`, `terrain-unbuildable` (hard); `terrain-steep-grading`, `terrain-weak-bearing`, `terrain-shallow-groundwater`, `terrain-contamination`, `terrain-flood-exposure` (conditional). For diagnostics, hard and conditional reasons are separate lists; only hard reasons enter underwriting `rejectionReasons`.

## Engineering thresholds

| Input | Threshold | Classification effect |
| --- | --- | --- |
| Surface water | any class other than `none` | excluded |
| Slope | greater than 0.70 | excluded |
| Existing `buildable` flag | `false` | excluded, unless water/slope already explains it |
| Slope | at least 0.30 | steep grading |
| Bearing capacity | below 100 kPa | weak bearing |
| Groundwater depth | below 1.5 m | shallow groundwater |
| Contamination index | at least 0.50 | remediation constraint |
| Flood susceptibility | at least 0.65 | flood exposure |

These are game design thresholds, **not engineering or planning advice for real properties**. All numeric inputs are validated; invalid values fail rather than silently becoming a favorable suitability result.

## Construction and underwriting integration

`SimulationCoreBase` already installs the terrain preparation cost adapter on the existing `DevelopmentFeasibilitySystem` and its redevelopment counterpart. WLD-04 extends that adapter to pass `WorldFoundation.suitabilityAt(lot.x,lot.y)` as an explicit fourth argument to the existing lot evaluation. Canonical physical candidates consume the suitability of the deterministic first compatible lot for their parcel. A hard exclusion adds named reasons, forces `feasible=false`, and leaves `legal` driven exclusively by zoning. Soft constraints are informational; they do not create new automatic prohibitions. Evaluation is still a pure quote: a rejected site does not debit the treasury or modify any domain.

This representative-cell assessment is intentional: it preserves the existing cadastre/lot compatibility boundary and does not pretend to be a full site-wide geotechnical survey of multi-cell parcels. An eventual geometry-weighted parcel survey should be separately specified, tested and claimed before it can supersede this projection.

The existing `calculateLandPreparationMultiplier` formula and its 0.75–3.0 clamp are unchanged. Road construction still sums terrain-adjusted per-cell costs and rounds the total once. Legacy/direct-terrain world cost neutrality remains unchanged.

## Determinism and persistence

The assessment is a pure function of data already persisted in Save V27. It performs no additional state transition and needs **no new save version**. The same generated seed/configuration produces identical site advice, and hydrating a saved world reproduces the same advice. Current-player interactions and the standard physical-development result type remain backward compatible (the additional suitability argument is optional for test fixtures and external callers).

## Acceptance, constraints and verification

The focused regressions cover ordinary, conditional and excluded sites, stable reason ordering, invalid hydrological inputs, deterministic generated-world parity, saved-world parity, out-of-bounds failure, road-cost compatibility, unchanged treasury funds on rejected sites, legacy zoning legality and canonical physical feasibility rejection.

Run:

```sh
node --experimental-strip-types --test tests/world-terrain.test.ts tests/world-cost-integration.test.ts
npm run typecheck
npm run typecheck:tests
npm run verify:fast
```

Known limitations: the current player UI does not yet contain a dedicated suitability GIS overlay or a geotechnical parcel inspector. The new read API and existing feasibility rejection-reason contract provide the presentation boundary without editing files claimed by other UI agents. Real-time design-storm flood depths do not replace the static long-term flood-susceptibility input; a dynamic-flood construction policy would require a separate explicit design and save/transaction review.
