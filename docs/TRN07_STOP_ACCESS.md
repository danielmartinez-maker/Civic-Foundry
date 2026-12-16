# TRN-07: Transit stop street connections

Open **Layers → Transit → Stop access** to see the actual road nodes from which the trip planner can walk to a stop. Every dashed stroke is one of the existing eight-tick walking connectors. Amber marks a stop that depends on one road tile; teal marks two or more connections. A crossed mark indicates a stop without a connector in the current routing projection. The links are topology, not a promise of active transit service, an estimate of waiting time, or a measure of step-free access.

Routing and presentation share the existing cardinal-neighbor lookup and walking cost. The read-only map shows no routes or passenger counts in this mode and does not scan queues or fleets. Its GPU geometry is retained in world coordinates: panning and zooming transform it, while rotation or graph/stop revisions refresh it. Other overlay modes, surface-route reachability, passenger and road capacities, path costs, road demolition protection, and save formats keep the same behavior.

A stop with two neighboring roads continues to use the other when one is removed. Removing its last road is still rejected by the existing frontage rule. Save and reload preserve the roads and stops; the connectors come from the reconstructed graph, not persisted overlay state.

Verification: run the transit presentation, routing, and mode-choice Node tests, then run the focused live renderer check after building: `python tests/smoke/phase5_smoke.py --stop-access-only`. Set `CIVIC_FOUNDRY_CHROMIUM` to the Chromium executable if needed.
