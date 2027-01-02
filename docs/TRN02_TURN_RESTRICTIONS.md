# TRN-02: directional left-turn restrictions

In Inspect mode, select a road tile with a left turn. Under **Private-car left turns**, check the approach and destination direction to restrict that movement. Uncheck it to restore default routing. A restriction has no charge and affects only newly planned private-car routes. A car already traveling or queued can finish its original trip. Transit, freight, emergency responders, cyclists, and signal timing are unchanged. If no other legal approach exists, the normal mobility decision chooses a viable alternative or records unmet demand.

Road types already determine directional design speeds. The live Transportation3R runtime owns the restriction IDs and removes the private-car bit from its derived movement permissions. It does not close an intersection movement to existing vehicles or layer new road state over the graph. The topology revision invalidates route caches on set, clear, or removal. Demolishing an endpoint removes its restriction; rebuilding later does not restore it.

Save V32 stores sorted allowed-geometry restriction IDs under privateCarLeftTurnBans. Loading V31 or earlier creates no restrictions. Malformed, duplicate or missing movement IDs are rejected. The same IDs participate in authoritative rollback, without duplicating vehicle state. Frozen legacy routing remains unchanged.

## Directional through movements (TRN-02-TURNS)

Inspect a road tile and use **Private-car through movements** to restrict a straight movement from one approach to its opposite exit. The reverse direction is independent. This is a planning restriction, not a physical road closure: journeys already planned finish on their original route, while newly planned private-car trips use the same Network movement-permission search as left restrictions. Transit, freight, emergency and cycling permissions are unchanged. Removing either endpoint clears the restriction; rebuilding does not recover it. The choice itself has no fee.

The optional format-2-only `privateCarThroughTurnBans` list is sorted by canonical movement ID and omitted when empty. Geometry, duplicates and movement kind are checked on load; the legacy `privateCarLeftTurnBans` list still rejects through movements. Neither the game version nor the save format changes. A normal typed edit records the action for undo, replay and redo. Right-turn bans and in-flight enforcement remain open.
