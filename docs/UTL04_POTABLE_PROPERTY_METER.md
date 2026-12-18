# UTL-04: Metered potable delivery

Inspect an occupied property to see its last measured potable water delivery in integer simulation units. Demand equals delivered plus unmet; delivered is split into primary and alternate-frontage backup receipts. The display names the simulation tick, so it is a pass reading rather than a continuous sensor, cumulative meter, tariff quote, or bill. An observed zero is distinct from pending.

WaterSupplySystem owns the authoritative completed pass. The meter derives directly from that immutable record and has no second accounting store. A road/facility revision invalidates old readings until the next ten-tick supply pass. Newly occupied properties await a sample, and save load or rollback clears the transient pass; estimates from preview never count as observations. The meter changes neither stored reserves, service, economy, nor the save format.

Test coverage includes exact full and zero readings, alternate-frontage totals, topology invalidation, preview isolation, inspector immutability, and deterministic recovery after hydration.
