# MOB-04: Live shared-street bicycle routing

The live mobility scheduler uses the same local/collector movement graph as the parcel bicycle preview. New bicycle cohorts require a connected path that permits bicycles; no legal route means normal mode choice falls back to walking, transit, driving or unmet demand as appropriate. Bicycle traces follow the chosen bicycle path, not the walking path. The walk, parking and transit rules are unchanged.

Mode choice keeps its former per-cell bicycle time, comfort cost and distance bound; the Inspector provides a separate physical time estimate. New cycle routes honor current topology and directional movement permissions. No saved fields, new buildable lane types, or ferry service are introduced. The frozen compatibility scheduler still uses its existing rules.
