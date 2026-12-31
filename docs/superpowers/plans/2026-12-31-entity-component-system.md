# Entity Component System Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking. Each phase is one roadmap claim.

**Goal:** Give Civic Foundry an ECS that makes changes and copies cheap, new systems easy, and several cores usable, without changing the game.

**Architecture:** `engine/prism/city/src/ecs/` has typed tables of columns in shared blocks, with changes, maintained lists, declared access and workers. Kinds of entities move into it one at a time, and their old stores go away in the same phase.

**Tech Stack:** Rust as pinned, no new dependency.

**Spec:** [Design](../specs/2026-12-31-entity-component-system-design.md)

## Global Constraints

- No `unsafe` in `domain`, `world`, `city` or `game`. No new dependency.
- Same save, edits and ticks give the same save, with any number of workers.
- `futures.txt` and the save format do not change in any phase.
- One owner for each piece of state. No kind is in two stores.
- Each phase plays 10,000 people no slower than before.

## Review Focus

1. A copy of a city is changed: the original must stay as it was, block for block (KRN-10).
2. An entity is removed and its slot used again before a maintained list looks: the list must drop the old one and have the new one (KRN-10).
3. A city is loaded in the middle of a month: maintained lists must equal those of the city that was not saved (KRN-12).
4. A worker panics: the tick must fail as an error does today, and not wait forever (KRN-15).
5. A browser without shared memory: everything must run on one worker with the same result (KRN-15).

## Phase 1 — KRN-10: The core, and a city to measure

### Task 1: Columns in shared blocks

**Files:** Create `city/src/ecs/mod.rs`, `city/src/ecs/column.rs`. Modify `city/src/lib.rs`.

**Interfaces:** Produces
`Column<T: Clone>` with `len()`, `get(usize) -> Option<&T>`, `push(T)`, `set(usize, T)`, `edit(usize) -> &mut T`, `iter()`, `blocks() -> impl Iterator<Item = &[T]>`, `shared_blocks(&self, other: &Self) -> usize`, and `const BLOCK: usize = 256`.

- [x] Tests: `a_change_copies_one_block` (1,000 entries, clone, `edit(300)`: 3 of 4 blocks still shared, the original unchanged), `it_is_like_a_list` (random pushes and edits against a `Vec`), `reading_copies_nothing`.
- [x] Run `cargo test -p prism-city ecs::column`; they fail as there is no such type.
- [x] Implement with `Vec<Arc<Vec<T>>>` and `Arc::make_mut`.
- [x] Run again; they pass. Commit.

### Task 2: What changed

**Files:** Create `city/src/ecs/changes.rs`. Modify `column.rs`.

**Interfaces:** Produces `Changes` with `note(usize)`, `now() -> Mark`, `since(Mark) -> Since<'_>`. `Since` is `Everything` or `These(..)`, sorted and each entry once. A `Mark` that is older than what is remembered gets `Everything`. `Column::changes()`.

- [x] Tests: `each_reader_sees_every_change_once`, `who_waited_too_long_looks_at_everything`, `edits_and_pushes_are_noted`.
- [x] Fail, implement as a list of entries with a limit of a quarter of the column, pass, commit.

### Task 3: Tables

**Files:** Create `city/src/ecs/table.rs`. Modify `kernel/store.rs` only to share the giving out of identities.

**Interfaces:** Produces `table! { pub struct Name of Kind { column: Type, .. } }`, with `insert(Row) -> Id<Kind>`, `remove(Id) -> Option<Row>`, `at(Id) -> Option<usize>`, `ids()`, `identity_state()`, `restore(..)`, and one `Column` field for each column.

- [x] Tests: `a_removed_entity_names_nothing`, `a_slot_used_again_is_another_entity`, `identities_survive_saving`, `columns_have_the_same_length`.
- [x] Fail, implement, pass, commit.

### Task 4: Maintained lists

**Files:** Create `city/src/ecs/kept.rs`.

**Interfaces:** Produces `trait Keep<S> { fn renew(&mut self, source: &S, since: Since); }`, `Kept<V>` with `get(&mut self, source) -> &V`, and `Groups<G: Ord>`: which entities are in each group, in order.

- [x] Tests: `kept_groups_equal_new_ones` (3,000 random inserts, removals and moves, compared after each 10), `a_reused_slot_moves_to_its_new_group`, `nothing_is_done_if_nothing_changed` (counts visits).
- [x] Fail, implement, pass, commit.

### Task 5: A city of up to 400,000 people

**Files:** Modify `game/examples/pace.rs`, `game/examples/grid/mod.rs`. Docs `PERFORMANCE_BENCHMARKS.md`.

**Interfaces:** `cargo run --release -p prism-game --example pace -- grow <people> <file>` writes a save.

- [x] Grow a city to 400,000 people, or as far as memory allows, and record size of the save, memory, tick, copy, and the slowest systems.
- [x] If it cannot be done, write down what stopped it and at how many people. Commit.

**Acceptance:** all tests above, futures unchanged, numbers for the largest city in the docs.

**What became different:** `Column::put` sets an entry or adds the next one, in place of `push` and `set`. `Changes::since` returns `None` when anything may have changed, and `Kept` removes doubles. `Keep::renew` gets one entry at a time, so that a list cannot forget to look at everything. `Kept::of` is `get`. The test for equal lengths of columns fell away, as each row fills all of them.

**What it found:** one round of vehicles took 53 seconds with 100,000 people, and a new zone more than a second in a city for 40,000. PRF-03 brought them down to 0.3 and 0.5 seconds. In the largest city, journeys take half of the time and the reach of services a third, so phases 2 to 5 alone will not make it playable.

## Phase 2 — KRN-11: What costs most to copy

- [x] `Records` (calls and emergencies) keep their entries in a `Column`. A `Name` is the number of a record, and takes memory of its own only for odd names in old saves. Tests compare it with a plain list and with the order of the texts.
- [x] Waste collection remembers calls by `Name`.
- [x] The treasury keeps its payments in a `Column`.
- [x] Copies share the best uses of land, land that could be redeveloped, the lists of the land market and the accounts of owners as a whole. They change once a month or less often.
- [x] The outcomes of trips stay as they are: there are never more than 128. What costs time to copy in traffic are the vehicles, which are part of phase 5.

**Result**, in ms, the fastest of 25 copies in a grown city of 40,000 people, four times in turns: 23.9 to 25.5 before, 9.8 to 10.1 after. That is only just what was asked for.

## Phase 3 — KRN-12: Households

- [x] `Numbered`: entities in the order of numbers that are never used again. Whoever goes leaves a hole, and `tidy` closes holes when there are many. A test compares it with a map.
- [x] `Households` is `Numbered`. A change of one household copies its block and nothing else.
- [x] `Residences` is a kept list in place of `Index`: who lives in which homes, groups, who works where, people, needs and pupils by building. It counts only buildings where somebody changed.
- [x] `Shown` lets an owner be asked while nobody may change it.
- [x] The invariant "everyone is counted once" compares the kept counts with new ones in every city that tests play.

**What became different:**

- Households and people have no slots with generations. Their numbers are saved and never used again, so they are identities already, and the game goes through households in this order. A second identity would be a second source of truth.
- People stay inside their household. Nearly everything that reads people goes through whole households, and a table of their own would be slower for it.
- There are no lists by band or employer. In 100 ticks of a city of 40,000, nobody was laid off, so nothing would have used them. What was asked most often was people by building, 119 times, and that is kept.

**Result:** saves are the same, byte for byte. Counts that took about 300 ms in 100 ticks take about 70. All ticks together are 1 to 2% faster with 40,000 people, and as fast as before with 10,000. The copy of the city and dropping the old one take 1.3 ms more per tick, though households take no time to copy. Why is not known.

## Phase 4 — KRN-13: Buildings and firms

- [x] Firms are `Numbered`, in the order in which they were founded. `Directory` keeps the order of their names, where 12 comes before 2, as rules go through them in that order. It finds the firm in a building without a search.
- [x] Buildings that stand are in a `Column`. A change copies one block.
- [x] `Buildings` remembers which building stands in which cell and which are near a cell, until one is built, removed or replaced.
- [x] Renovations and flood insurance change only buildings that they are about.
- [x] The invariant "what stands on a lot is what was built there" also compares what is remembered with a new search.

**What became different:** buildings have no table of their own. They have identities already (KRN-05), and what stands is stored in the order of names that saves have. A second order by slot would have to be kept in step for nothing.

**Result:** saves are the same, byte for byte. The maps of earthquakes and of the condition of buildings stopped the page for 1.6 seconds each time they were drawn, with 40,000 people. Now it is 29 ms and 6 ms, and it grows with the city and not with its square. Ticks with their copies are 2% faster with 40,000 people and 1 to 5% with 10,000.

## Phase 5 — KRN-14: Vehicles, trips, trucks and calls

- [x] Measured what a tick pays for its copy, part by part, with cold caches: 11.5 ms to copy and 5.8 ms to drop the old city, with 40,000 people.
- [x] `Lookup`: a map in small parts that copies share. Cars that park (27,000), waste of buildings, orders, credits of turns and names of calls are in one.
- [x] Places to park (19,000) are shared, and only how many are taken is copied.
- [x] `Shared`: state that stays the same in most ticks. 24 parts of the city are.
- [x] The way and trip of a car are shared, and only where it is changes.
- [x] A test checks that a tick does not copy what it does not change.

**What became different:** vehicles, trips and calls have no `table!`. Rules go through them in the order of names that saves have, and only what is copied cost time. So what stays the same on a trip is shared instead. `table!` waits for a new kind of entity in KRN-16, or goes.

**Result:** saves are the same, byte for byte. A copy that nothing changed in takes 0.6 ms with 40,000 people, where it took 5 to 8. In ticks it takes 2 to 3 ms, where it took 11 to 12, and dropping the old city 2 to 3 ms and not 5. Ticks with their copies are 9% faster with 40,000 people and 14% with 10,000. Most systems are 3 to 5% slower than before, probably because the copy used to bring the city into the caches of the processor before they ran.

## Phase 6 — KRN-15: Several cores

- [x] `Workers`: a job is cut into numbered parts in the same way for any number of workers, and results come back in the order of the parts. `Threads` does it in `game` and tests, and one worker is the default.
- [x] A search for a way no longer clears lists as long as the city. It writes on a `Board`, and each worker has one of its own.
- [x] Parts that do not need each other run at the same time: reach of services, nearness, the land market, sites for developers, noise, air, the ways by transit, bicycle and foot of all trips of a tick, stress, wealth, places to park, power and water, and the money of households (block by block, `Column::edit_blocks`).
- [x] In the browser, `web/src/crew.rs`: Web Workers that wait in the shared memory and join the jobs of the thread for ticks. The page never waits for them.
- [x] Tests: the same results for 0 to 8 workers, cities that are played with 1, 2 and 5 workers have the same saves, and the smoke of ticks compares the browser with helpers to ticks on the page.

**What became different:** systems do not run side by side. A tick is a list in which each system reads what those above it wrote, and most of the time goes to a few systems that are long by themselves. So the work inside of these is cut instead. Ways by car stay one after another, because each choice changes the next one.

## Phase 7 — KRN-16: A system in one place

- [x] `Feature`: what saves have of a small system, what must hold, what it reads of the city and what a month does are declared together. `features!` lists all of them, and loads, bills and checks them.
- [x] Eight systems are features: counselors, hearings, trees along streets, family doctors, groups of neighbors, ramps and lifts, deep wells and deadlines. The city pays them in the order of before, and the bill is added up in the same way.
- [x] Family doctors are all in one file, as the example.
- [x] What must hold of a feature is the same rule for saves and for cities that tests play.
- [x] [How to add a system](../../NEW_SYSTEMS.md), and the skill says when to read it.

**What became different:** the time of a feature is always the end of a month, and its order in the tick is that of the list. Large systems have no common declaration: each has a shape of its own, and `City::SYSTEMS` already has their time and order in one place. `table!` is gone, as no kind of entity needed it. Identities (`Store`) and columns do the same without a macro.

**Stop and ask the owner if** a phase would change futures or saves, or make 10,000 people slower.
