# CIV-02: Service facility capital renewal

Choose **Inspect**, select a service facility, then open its **Capital renewal** controls. An overhaul raises building condition to 100%; fleet replacement returns the existing fleet's aggregate condition to 100%. The inspector quotes the one-time treasury cost and the difference in staffed output, crewed vehicles and future restocking time, where applicable. It explains why healthy assets are not eligible and disables unaffordable purchases. A school has no fleet control.

| Action | Available | Price |
| --- | --- | --- |
| Building overhaul | At 80% building condition or below | Half the facility's construction cost multiplied by its lost condition share, rounded to the cent |
| Fleet replacement | At 70% fleet condition or below, and only where a fleet exists | Current catalog fleet slots × $5,000 per engine, $3,000 per patrol car, $5,500 per ambulance or $4,200 per garbage truck |

This is an immediate capital purchase, not recurring maintenance. Existing funding, fiscal payment, staffing and ordinary shift wear still apply. The fleet does not gain vehicles or staff. Unavailable slots that can already be crewed return to service immediately. En-route incidents, patient admissions, school rolls, waste queues and recovery already in progress are preserved. The benefit shown for restocking applies to future recovery, not vehicles already in recovery.

## Authority and persistence

- `CivicInstitutionSystem` owns building and fleet condition and uses the same current operations model for quoted output as for actual output. Quotes do not persist or advance the clock.
- The typed `SimulationCore.renewServiceFacilityAsset` command recomputes the quote and checks price, condition and projected operating impact before taking payment. Cash is checked again by the treasury; repeating a purchase, an outdated quote, missing assets and insufficient funds leave authoritative state untouched.
- `TreasurySystem` posts one purchase. `ServiceVehicleSystem` updates only the selected facility using its existing slot and availability rule. The existing core transaction checkpoint rolls back both domains if applying the purchase throws.
- The existing institution, treasury and service vehicle save fields contain the full result. Save schema, command queue format and migration chain are unchanged.
- This slice does not add service districts, individual fleet age or depreciation, bids, order delivery or construction downtime. Real upkeep still comes from the recurring service budget.

## Verification

- Service integration tests cover cost, exact funds, stale conditions and benefits, forged quotes, owner rollback, preservation of an engine answering a call and an ambulance restocking, and same-seed save/reload/continue.
- The presentation test verifies real quote amounts, affordability and a read-only inspection.
- Build then run `CIVIC_FOUNDRY_CHROMIUM=/usr/bin/chromium python tests/smoke/civ02_capital_renewal_smoke.py` to exercise the built game through actual canvas selection, keyboard activation, stale quotes, insufficient funds, treasury changes and persistent save/load at 1600×1000 and 1024×650.
