# Entity component system — Design

Approved by the owner on 2026-12-31, who then asked for it to be more ambitious. The decision and what was measured are in [ADR 0010](../../adr/0010-entity-component-system.md).

## Intent

The game will get many more systems and cities of up to 400,000 people. Today, the cost of a small change grows with the city, each system finds its own way to its data, and one tick uses one processor core.

**Goals**

1. A change costs as much as what changed, not as much as the city.
2. Copying a city for the background thread costs almost nothing: under 3 ms with 40,000 people, from 27.
3. A new system is declared in one place: when it runs, what it reads and writes, what it saves and what must hold.
4. Work that allows it runs on several cores, with the same saves for any number of them.
5. Everything that there is many of is an entity: households, people, buildings, firms, vehicles, trips and calls.
6. A city of 400,000 people can be built and measured.

**Not goals:** another game. Cities develop as before, and saves keep their format. Traffic as flows is a decision of its own. There is no promise that 400,000 people play at normal speed after this, as planning ways is most of the work.

**What would make it a failure:** two places that own the same state, an ECS beside the game that few systems use, or a slower city of 10,000 people.

## Approaches

- **A library such as `bevy_ecs`.** Mature and fast, but a large dependency that decides order and storage. Refused.
- **All kinds at once.** One mistake could be anywhere. Refused.
- **An ECS of our own, one kind at a time.** Chosen by the owner. Each step can be compared with the city before it, byte for byte.

## Parts

| Part | What it does |
| --- | --- |
| `Column<T>` | Values in shared blocks of 256, which notes what changed |
| `Table` | The identities of a kind and its columns, declared by `table!` |
| `Changes` | Which entries changed since a reader last looked |
| `Kept<V>` | A list or total that is kept up to date from the changes |
| `Access` | What a system reads and writes. Shown by the timetable |
| `Workers` | Runs parts of a job, on one thread or several |

**Order.** Entities are gone through by slot. Where the game depends on another order, a `Kept` list has it.

**Copies.** A clone of a column is a clone of a list of shared blocks. The thread changes its copy, and only blocks that changed are its own.

**Several cores.** Two things can run at once: parts of one system, each with blocks of its own, and systems whose declared access does not overlap. The timetable gives the order in which results count.

**Errors.** A stale identity names nothing. A save that contradicts itself is refused whole, as before.

## Proof

For each phase: the recorded futures do not change, saves of 10,000 and 40,000 people are the same byte for byte, a loaded city goes on in the same way, and each maintained list equals one made from nothing. Times are compared by playing both builds in turns, with the fastest of several runs, because the machine is shared.

## Left to the builder

Names of columns, which totals are kept, and how each kind is split over tasks.
