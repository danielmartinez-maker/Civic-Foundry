# ANA-04: Compare housing outcomes against a baseline

In the Housing drawer, choose **Pin baseline** before changing a policy or letting the city grow. The comparison shows the pinned and current simulation ticks, then the baseline value, current value and signed change for each measure. **Replace baseline** starts a new comparison at the current tick; **Clear baseline** removes it.

- Counts use the Housing Relocation snapshot: actual housed and unplaced residents, citywide and for each of the lower-, middle- and upper-income bands. These are simulated population weights and may be fractional.
- The housing cost-burden share divides cost-burdened residents by housed residents. Changes use percentage points. A moment with no housed residents has no share or share delta.
- Pinning samples the current tick immediately. The current column follows the Housing drawer refresh (every ten ticks, and on an explicit panel refresh). During the same tick, an action that refreshes the drawer can change the displayed values. This is a point-in-time comparison, not an estimate that a change was caused by a policy.
- One baseline of scalar values lives in the UI controller. Loading a city or leaving the page clears it. There is no save schema change, persistence, new simulation authority or cross-city comparison.
- Use the existing Housing map layers to see current affordability, occupancy, owner/renter tenure and relocation pressure by location. The baseline does not store a map history.

Node coverage checks exact changes and units, unavailable shares, determinism and an unchanged canonical save. The phase-seven browser smoke covers keyboard capture, stable focus over a tick refresh, replacement, clear and reset on save hydration.
