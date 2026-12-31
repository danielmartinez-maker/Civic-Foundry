# ADR 0010: An entity component system of our own

- Status: Accepted (the owner asked for it and approved the design on 2026-12-31)
- Date: 2026-12-31
- Supersedes: the sentence of [ADR 0008](0008-kernel-authority.md) that its stores are deliberately not a general ECS

## Context

Many more systems and much larger cities are to come. Measured on 2026-12-31 with 40,000 people (31,807 households), in the optimized build:

- A copy of the city takes 27 ms. The thread that plays ticks makes one for each job. The records of calls and crews are 6.8 ms of it, the land market 2.8, traffic 1.2.
- A change of any household throws away the lists of who lives where. All of them are made again, 7.1 ms each time, 11 times in 100 ticks. After a copy, a change of one household copies all of them, 2.5 ms.
- A tick takes about 100 ms, and most of a tick with journeys is planning ways. An ECS does not make that faster.

## Decision

- The ECS lives in `engine/prism/city/src/ecs/`, without `unsafe` and without a new dependency. A library would decide the order in which entities and systems run, and cities must have the same future everywhere.
- **Entities** keep the identities of ADR 0008. What is known about a kind is in typed columns of its owner. Nothing is looked up by type at run time. (A macro that declares identities and columns together was tried. No kind of today needed it, and it was removed in KRN-16.)
- **Columns** are cut into blocks of 256 entries. Copies of a city share blocks, and a change copies one block.
- **Changes** are written down by the columns. Maintained lists read them and update only what changed. A test makes each list again from nothing and compares.
- **Access** is declared by each system. A small system is a `Feature` and gets only the `Reads` that it declared, so the compiler checks it. Large systems take what they need as arguments, as before.
- **Workers** are passed in. `game` and tests use threads of the system, the page uses Web Workers, and one worker is always possible. Work is cut in the same way whatever their number, and results are put together in the order of the parts. Systems still run one after another, as each reads what those above it wrote; only the work inside of a system is cut.
- One system changes each column. Saves, `futures.txt` and the order of entities stay as they are, unless a phase says otherwise.

## Consequences

- Kinds move one at a time. While that goes on, a kind is either in its old store or in columns, never in both.
- Order by name (firms, orders) or by number (households) is kept by a maintained list, as the order of slots is another.
- Numbers added up over blocks must be whole, or be added in the order of today. Otherwise, sums of fractions would differ from before.
- Traffic as flows is not part of this. It changes the game and is the owner's decision.
