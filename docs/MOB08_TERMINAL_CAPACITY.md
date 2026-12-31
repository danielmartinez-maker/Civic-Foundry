# Terminal boarding capacity

Select any transit stop in the Inspector and choose **Check boarding capacity**. The tick
on the result tells you when you sampled it. Select the button again after the situation
changes. At the start of Market Street 1954, the first stop has four waiting passengers
and no open service. It shows all four held for a matching vehicle. The second stop
has no waiting passengers.

- **No matching vehicle:** no running vehicle has already opened its doors for this line
  and direction. An empty bus going the other way cannot pick up this queue.
- **Short of matching seats:** the matching doors are open, but those vehicles do not have
  enough free seats. Check the line's fleet or its timetable.
- **Shared platform throughput:** enough passengers and seats coincide, but the physical
  stop restricts how many can board in one tick. All lines and directions at that stop
  share this limit. A second bus does not provide a second platform budget.

The projection uses the dispatcher's vehicle-ID order. Only already-serviced vehicles
dwelling here qualify. In-transit vehicles and newly arrived vehicles that still have to
let passengers off do not count. Unused seats do not carry over between directions, and
unmatched queues never consume the stop budget. Up to eight line-directions are displayed, largest held queue first;
the totals include them all. Passenger counts can be fractional and are displayed to one
decimal place, so rounded subtotals may not add exactly.

This is a point-in-time comparison, not a prediction of the next dispatch. Vehicles may
arrive, leave or drop transferring passengers before the next boarding round. No action
in this report changes the timetable, fare ledger, queues or save.

### Played-city regression

Against main `81e888f3`, 21 scenarios produced all 490 expected checkpoint keys. All
save, panel, overlay and picture hashes stayed identical. Raw Inspector text changed at
25 checkpoints: 26 insertions of the exact button and result-region markup, and three
previous-stop vehicle counts with their three associated onboard load/capacity lines.
The latter only decreased because the moving vehicles had already left. Removing those
specific differences reproduced the baseline cell texts. No gameplay fingerprints
were re-recorded.
