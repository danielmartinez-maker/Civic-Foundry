# How to add a system

A system owns one kind of state and changes it over time. This page says where its parts go, so that nothing is forgotten and big cities stay fast. For the steps of a whole slice, with tests and documents, see [the skill](../.opencode/skills/civic-foundry-slice/SKILL.md). For who owns what today, see [Architecture](ARCHITECTURE.md).

First choose the shape:

| What it is | Shape |
| --- | --- |
| A choice of the player that remembers a little and has a monthly bill, such as family doctors or deep wells | A [feature](#a-feature) |
| Many things that each have state of their own, such as firms or trips | A [kind of entity](#a-kind-of-entity) |
| A rule that runs in ticks and works on state that others own | A [line in the tick](#a-line-in-the-tick) |
| Something that can be worked out from what is there | No system: a method of `City` that only reads |

## A feature

A feature is declared in one file. The example is [`city/src/city/family_doctors.rs`](../engine/prism/city/src/city/family_doctors.rs). It has:

1. **The type** with its state. The default is a city that never had the feature.
2. **`impl Feature`** ([`city/src/features.rs`](../engine/prism/city/src/features.rs)):
   - `Saved`, `of_saved` and `to_saved`: what saves have of it. Saves have nothing of a feature that is at its default.
   - `can_be`: what must hold. Saves that say otherwise are refused, and tests that play cities ask after every tick.
   - `Reads`: all that a month has to know of the city. The rule gets nothing else, so the compiler checks what it depends on.
   - `pass_month`: what a month does, and what the city pays for it.
3. **`impl InCity`**: `read` gets the `Reads` from the city, and `REFUSED` is the error for a save that cannot be.
4. **`impl City`**: what panels ask, and the `do_…` method of the choice.
5. **Tests** of the rule, of saves, and of a city that is loaded and goes on in the same way.

Then these lines elsewhere. The compiler or a test complains if one is missing, except for the first line, without which the file is not compiled at all:

| Where | What |
| --- | --- |
| `city/src/city.rs` | `pub mod name;`, and a variant of `CityError` with the next free number |
| `city/src/lib.rs` | `pub use city::name;` if panels need its numbers |
| `city/src/city/features.rs` | A line in `features!`. The order of the lines is the order in which the city pays. Add new ones at the end |
| `domain/src/name.rs`, `domain/src/lib.rs` | The saved type |
| `domain/src/compat/city_save.rs` | An optional field, everywhere the compiler asks for it. See [Save format](SAVE_FORMAT.md) |
| `city/src/city/saving.rs` | `name: self.features.name.saved(),` |
| `city/src/city/edits.rs` | A line in `edits!` for the choice |
| `game/src/settings.rs`, `web/src/page.html` | A line in `SETTINGS` if the choice is for the whole city and from a short list, and its `<select>`. Showing it, changing it, the answer and undoing it then need no more code |

Loading, the bill, the month and the check then happen by themselves. A feature that does something at another time than the end of a month, such as counselors who are charged each month before the bill, also needs a line in the tick.

Features from before this page have their rule in `city/src/name.rs` and the rest in `city/src/city/name.rs`. Both ways work. New ones are in one file.

## A kind of entity

Choose where its state is by how the game finds and changes it. All of these are in [`city/src/ecs/`](../engine/prism/city/src/ecs/), and copies of a city share what did not change. That matters, because each job of the thread for ticks begins with a copy.

| What it is | Use |
| --- | --- |
| Entities with numbers that are saved and never used again, such as households | `Numbered` |
| Entities whose places are used again, such as buildings | `Store` of `kernel` for identities, and a `Column` for each thing that is known about them |
| A list that grows, or of which a few entries change in a tick | `Column` |
| Something found by a name or a cell, of which a few entries change in a tick | `Lookup`. It has no order |
| State that stays the same in most ticks | `Shared`. Ask to change it only when something changes, because asking copies all of it |
| Groups, counts or an order that follow from entities | `Kept`: it reads only what changed. A test must compare it with a new one |

- Use the type of its number or `Id` everywhere, never a plain number or text.
- Go through entities in the order of their numbers or in one that is sorted. Two orders give two futures.
- Keep a count or a list only if something asks for it often. Measure first.

## A line in the tick

Add the rule to `City::SYSTEMS` in [`city/src/city/tick.rs`](../engine/prism/city/src/city/tick.rs). Systems run one after another in this order, and each reads what those above it wrote.

- Is there nothing to do in most ticks? Then find that out first, and cheaply.
- Is it long in a big city? Cut the part that only reads with `self.cores`: `each` for a list, `map` for numbered parts, `both` for two things. `Column::edit_blocks` cuts work that changes each entry on its own. Parts must not depend on another. Add up fractions afterwards and in the usual order, never inside of the parts, because their sums depend on the order.
- Measure with a grown city, not with the starting one. [Performance](PERFORMANCE_BENCHMARKS.md) says how.

What must hold goes to [`city/src/invariants.rs`](../engine/prism/city/src/invariants.rs). See [Invariants](ANA07_INVARIANTS.md).
