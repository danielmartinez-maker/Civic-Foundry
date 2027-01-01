# Integrated transfer fares (MOB-10)

Open **Transit** and toggle **Integrated transfer fares**. Default separate fares
are unchanged. While enabled, the next boarding costs half its posted fare,
rounded to cents per traveler, if it begins 0 through 30 simulation ticks after
the preceding actual successful ride ended. The first ride always costs its
posted fare (even if that is zero); a completed free ride can qualify too.

The itinerary planner's estimated fare uses half the scheduled waiting interval
for later boardings. It does not predict traffic disruption, available seats or
actual waiting. Riders use the existing platform queue and may pay the full
fare if a connection misses the window. An itinerary cannot earn a discount
from an empty or reversed ride. Reduced-mobility access still applies.

Splitting a waiting group preserves the same completion timestamp, and each
boarded portion pays only for its weight. Existing revenue, the actual paid
amount, the fiscal settlement and failed-run refunds remain authoritative;
a failed ride reverses only what it collected. Failed or forced early alighting
does not renew the connection time. In-flight vehicles repositioned by a route edit
alight only riders due off at the relocated stop, on the edit’s next operational
tick, without issuing a fabricated entitlement; any still-valid prior right remains. A successful actual later connection opens
a fresh window for any further planned leg. Turning the policy off ends all
outstanding connection rights without changing already charged fares; turning
it back on does not revive them. No operator revenue allocation or timetable
rescheduling is introduced.

Format 2 retains both opt-in policy and actual entitlement only where present;
the legacy omitted fields preserve default simulation and save output.
