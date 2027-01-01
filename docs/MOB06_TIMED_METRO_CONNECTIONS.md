# Timed metro connections

Select a metro line in Transit. Set **Maximum extra dwell** to Off, 5, 10 or
20 ticks and apply the timed connection setting. It is independent of service
headway, fleet or fare. The live reading and the line Inspector report the
cumulative extra ticks allocated; the existing schedule total includes
both ordinary headway holds and these new connection holds.

## What causes a hold?

- At the receiving train's real arrival, the normal doors open and people
  alight before boarding. A snapshot of live feeder trains is taken before
  anyone moves that tick, so every receiver sees the same tunnel time.
- Only riders already aboard a running metro in a tunnel approaching this
  exact station qualify, and their next leg must be a distinct receiving
  metro with the correct direction and a real onward stop.
- After normal FIFO boarding and the shared station budget, a receiver with
  spare seats can hold if the additional time beyond normal dwell and any
  existing anti-bunching hold is no more than its limit. It waits for the
  latest eligible arrival within that limit, once per receiver arrival;
  multiple cohorts with identical ETAs are coalesced. One platform's window
  is consumed only by a receiver that actually allocates extra dwell.
- If the feeder arrives during ordinary dwell, no extra time is added.
  If the needed extra time exceeds the limit, no futile partial wait is
  added. A disabled/failing feeder does not qualify. A receiver already
  full cannot hold.

Example: seven people board a feeder at $4 each. When it enters a twenty-tick
tunnel, a receiver opens for ordinary twelve-tick dwell. Off and a five-tick
limit miss that feeder. A ten-tick limit adds just eight ticks, allowing
the seven to board. With integrated transfer fares enabled, they pay the
actual receiving fare discounted from $6 to $3 each, $21 in total; the first
$28 payment remains. The wait itself does not create a fare entitlement.

## Limitations and persistence

Surface services have no exact deterministic inbound ETA and are excluded
from this first slice. This is not a timetable promise, new route planner or
new crew/fleet system: delays, route edits, failures and shared capacity may
still prevent a connection. An already allocated dwell is finite and stays
on the existing vehicle if a policy or route changes; normal trip failure
and refund rules still apply. The per-line limit affects future arrivals only.
Normal dwell plus up to 12 legacy bunching ticks plus at most 20 additional
connection ticks is the upper bound for a newly opened metro train.

Two optional format-2 fields store the setting and its accumulated allocated
hold subset. Zero is omitted, invalid caps or incompatible modes are refused,
and the connection counter may not exceed the aggregate. Existing vehicle
dwell is the only persisted active-wait owner. Disabled/default saves preserve
old behavior; no format bump, duplicated ledger, extra service, or change to
fare/refund/settlement ownership.

Implementation claim #1371 (PIN 41167). Executable native RED on test-only
candidate 48caca2e, hosted Rust job 164521764127: cap 10 expected eight actual
additional ticks but legacy returned zero; invalid Bus 10 setting was silently
ignored instead of precise transit damage refusal. Original typed API tests
from parent 9b1b6ec3 are retained in the branch and reintroduced in the
implementation. Exact hosted GREEN and packaged verification are required.
