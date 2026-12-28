# ADR 0009: A journal of edits and a table of systems

- Status: accepted
- Date: 2026-12-28
- Task: KRN-06 (claim 86054), Phase 2 of the
  [kernel and simulation overhaul](../superpowers/plans/2026-12-26-kernel-simulation-overhaul.md)

## Context

A tick was one long method, and an error in it did not say where it came from. What
players do went into the city through about 120 methods that left no trace, so nobody could
play a session again to find an error or a difference between machines.

## Decision

- Everything that players can change is in one list, `edits!` in
  `engine/prism/city/src/city/edits.rs`. The list makes the public method of `City`, the
  `Edit` with its arguments, and `City::redo`. The rule itself stays in the module that owns
  the state, in a method that starts with `do_`. A test fails if `City` gets another public
  method that changes it.
- `Journal` in `city/src/journal.rs` has the city from before the first edit, the way it
  would be saved, and every edit since that was not refused, with its tick. After 10,000
  edits it starts anew. It stays in memory.
- `Recording` in `city/src/recording.rs` is a journal as a file, with a mark of the city at
  the end. Edits in it only get another meaning with a new number of the file format.
- A tick is the table `City::SYSTEMS`: each system has a name, and runs every tick, round,
  month or land market. Errors have the name of the system.

## What the plan had, and why it is different

- **The journal is not in saves.** It would make every save larger and add a part to the save
  format that the simulation never reads. A recording is a file of its own.
- **Undo still loads the city from before an edit.** Playing a journal again takes seconds in
  a large city, and loading takes a fraction of one. Undo brings back the journal from then,
  so a recording never has what was taken back.
- **The order of systems is written down, not worked out from what they read and write.**
  Most systems read what others wrote in the same tick, so there is one right order.
  `futures.txt` fails if it changes. Lists of reads and writes for some 55 systems would be
  a second description of the code that can be wrong.
- **A tick that fails is not taken back.** As before, the city stops, and the page neither
  plays nor saves it any more, so older saves stay whole. A copy of the city in each tick
  would cost time (5 ms with 10,000 people) for something that should never happen. The
  error now names the system, and a recording plays up to it again.

## Consequences

- A new edit takes one more line in the list. Its arguments must be able to be written down.
- `game/examples/pace.rs` shows how long each system takes, which PRF-07 needs.
- The first edit of a session takes as long as one save more.
