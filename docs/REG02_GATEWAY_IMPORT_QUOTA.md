# REG-02: regional gateway import quotas (PIN 93183)

Inspect an actual road gateway. Legacy/default preserves the old rule: there is no general import booking cap unless the existing road-work restriction applies to the nominal capacity of 60. Explicit 0, 15, 30 or 60 units is a hard maximum per dispatch pass. Zero blocks new import bookings through that gateway. The existing road-work entrance share scales the configured cap; the UI shows both configured and effective values.

Economy is the only owner. The existing supplier dispatch map consumes each successful newly booked import's actual quantity; other available gateways and local suppliers stay in competition. Existing truck cargo is grandfathered; routes, export dispatch, prices, inventory and financial settlement remain unchanged. Removing a gateway clears its policy.

Format 2 saves optionally contain `economyDomain.gatewayImportQuotas` listing actual gateway IDs and explicit units. Empty/default is omitted, the existing saved gateway records remain unchanged, invalid values/missing or duplicate IDs are refused, and prior formats cannot contain a configured rule. A typed edit participates in ordinary undo and deterministic reload.

Tests cover real dispatch depletion, alternate gate, grandfathered trucks and actual delivery/stock totals; invalid values and IDs, duplicate entries, save/undo/replay and exact default omission. The browser smoke uses real naturally dispatched cargo at both standard viewport sizes.
