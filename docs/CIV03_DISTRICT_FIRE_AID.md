# CIV-03: Fire response across districts

The existing staffed fire fleet serves its home district first if it has an available vehicle and a feasible two-way road route. If no eligible local vehicle can reach the call, another district can release a unit immediately for severity 0.8 or higher, or after the original call has waited 20 simulation ticks. Dispatch still runs on the service cadence. The existing predicted route cost and stable tie-breaks choose between otherwise equivalent responders. Unclassified geography retains pooled dispatch; one-district maps behave as before. Other emergency and civic services keep existing rules.

The building Inspector identifies active cross-district assistance. The district comparison continues to show actual cross-boundary assignments. There are no added stations, vehicle slots, payments, or save fields. This is mutual aid within the city, not a contract with a neighboring municipality; paid external response remains open.
