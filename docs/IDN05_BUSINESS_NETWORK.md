# Business network snapshot (IDN-05, 90020)

Open Economy and select **Sample business network**. The report is a snapshot of the current
tick, not an additional economic model. It distinguishes local supplier-to-customer links,
imports, exports, and unresolved cargo. Each commodity has independent figures for quantities
on actual trucks and unassigned supply/export requests; a dispatched order is not counted
again. Quantities of different commodities are never combined or ranked against one another.

A receiving firm with goods from one observed source may be dependent on that connection at
this tick. It is not evidence of a contract, exclusive supplier, delivered revenue, or future
availability. Up to four largest observed links per commodity show the actual firm ID, trade,
map cell, or outside gateway. Ties are resolved using the existing canonical partner order;
the counts include every observed valid edge, even when it is not listed. Status is current
only when sampled, and the result explicitly names its tick. Refresh after work or roads
change. Loading a city or successfully restoring a checkpoint clears the sample.

The Economy's existing truck and order owners remain authoritative: no route search, new fleet
or order, reservation, time advance, financial posting, or saved state. The report enumerates
only current active freight and waiting requests, with deterministic bounded per-good display.
No default periodic computation occurs; only explicit sampling builds the snapshot. The
single-source statistic counts distinct observed providers among in-flight cargo, including
gateway imports, not possible suppliers in the market.

Remaining roadmap scope: broader business networks, historical durable contracts, and urban
amenities. No migration or format change.

## Verification against the new freight and road-work rules

The original real-city Chromium regression passed at 1600×1000 and 1024×650
on verified Windows artifact 18427269954 (20 actual cargo trucks, exact
reload and deterministic continuation). On the refreshed main with LOG-04
and BLD-02, the three original native cases and both adjacent native cases
passed without modifying any previous assertions. A real five-unit shipment
on full designated loading bays moves from one active link to one waiting
order, then returns to one active link when the bay frees, and disappears
from the current snapshot upon actual delivery. Sampling did not change the
saved economy. A complete closure refused on a road occupied by a real
truck preserves the report and exact saved city, including after reload.
The expanded packaged smoke also checks the LOG-04 policy change and
successful undo/redo while live freight exists; fresh grouped package proof
is still pending.

Combined with UX-03's read-only Inspector ruler: the canonical 490-checkpoint
strict replay passed unchanged with both owners present. Neither creates a
city edit. The joint browser regression checks that dismissing Action history
preserves both presentations, successful restoration clears only the stale
freight snapshot, the geometric ruler remains through same-map undo, and a
full city reload clears both.
