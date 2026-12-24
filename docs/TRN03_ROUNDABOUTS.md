# Roundabouts

Players choose how an intersection of three or more streets works: stop signs, signals or a roundabout. The **Roundabout** tool (key **U**) builds one for $2,500. Another click removes it, and the intersection works as is usual there again: signals where an arterial arrives, stop signs elsewhere. Money for a roundabout does not come back, so the Traffic signal tool does not replace one.

| | Stop signs | Signals | Roundabout |
| --- | --- | --- | --- |
| Who goes | One street at a time | Streets with a green light | All streets at once |
| Traffic that gets through | Half a lane, shared by all streets | All lanes of a street while it is green | One lane of each street, at 80%, less 15 points for each other street with traffic |
| Crash risk of a street that arrives | 1 | 0.7 | 0.45 |
| Price | none | none | $2,500 |

So a roundabout is the best choice for an intersection with light or medium traffic, as nobody waits for a red light. It is better than stop signs everywhere. Where all streets are busy, signals let more through, above all on wide roads.

**Routes.** Cars and service vehicles plan their way in time, so they know how long they will wait to enter, also because of those who come from the other streets then. Vehicles with a siren go in at once.

**People on foot** look for traffic before they cross, as at stop signs. They do not wait for a light.

**The map** shows the ring, the island with a plant on it, and vehicles that go around it against the clock. The simulation still moves them through the middle of the cell. The Inspector says how an intersection works.

**Who owns it.** `Junctions` in `engine/prism/city/src/junctions.rs` owns the control of each intersection. `City::set_junction_control` and `City::toggle_roundabout` take the money through `Treasury`.

**Saves.** An optional field, without a new format. See [the save format](SAVE_FORMAT.md#roundabouts).

**Not there yet.** Reversible lanes. The page **Build in 3D** shows the plant on the island, but not the ring, and vehicles there drive straight on.
