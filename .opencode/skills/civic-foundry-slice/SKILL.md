---
name: civic-foundry-slice
description: Use when adding or changing Civic Foundry simulation behavior, authoritative state, save data, or landing a roadmap slice (for example "Phase 8 slice 2"). Gives the checklist of files and tests a slice must touch so nothing is missed.
---

# Landing a Civic Foundry slice

A slice is one reviewable step of the roadmap in `docs/MASTER_SPEC_AND_ROADMAP.md`. Use the latest slice commit as your template: `git log --oneline -5`, then `git show <sha> --stat` and `git show <sha> -- <file>`.

## 0. Before you write code

- Read the owning system's section in `docs/ARCHITECTURE.md`. Name the **one** system that will own the new state.
- Read the current save format from `SAVE_FORMAT` in `engine/prism/domain/src/compat/city_save.rs`. Keep it unless `docs/SAVE_FORMAT.md` ("When the save format may go up") requires a bump. Leave the game version alone.
- Choose the shape of the system in `docs/NEW_SYSTEMS.md`: a feature, a kind of entity, a line in the tick, or no system at all.
- `docs/PRISM_RUST.md` says which module holds which system.
- Write down the invariant the slice must keep (for example "household members equal housed residents").

## 1. Tests first (RED)

Add tests next to the rule, or in the crate's `tests/`. Cover:

- the new behavior, with numbers that a reader can check by hand;
- the invariant, after many ticks;
- refusals: the city is as it was;
- saves: what is saved opens as the same and goes on the same; a save without the new state opens; a save that contradicts itself is refused.

Run each new test and watch it fail for the reason you expect.

## 2. Simulation (GREEN)

- Implement it in the module of `engine/prism/city` that owns the state. If it happens over time, add it to `City::SYSTEMS` in `city/src/city/tick.rs`. If a player does it, add it to `edits!` in `city/src/city/edits.rs`.
- A choice with a monthly bill is a feature: one file as `city/src/city/family_doctors.rs`, and the lines that `docs/NEW_SYSTEMS.md` lists. Loading, saving nothing at the default, the bill and the check of what must hold are then done.
- State of many entities goes to `city/src/ecs/`, so that copies of a big city stay cheap. Long work in a tick is cut with `self.cores`.
- An edit that can fail checks everything first, or works on a copy.
- Sort before iterating a `HashMap`. Use the city's seeded random streams and `prism_domain::math`.

## 3. Persistence

Skip this if the slice saves nothing. By default, add an optional field: leave it out of the save at its default, document what a missing field means, and check it while loading. Do not touch the save format or `package.json`.

Only when the save format rules require a bump, reserve it in `docs/SAVE_VERSION_RESERVATIONS.json`, name the rule there and in the PR, migrate the previous format in `engine/prism/domain/src/compat/`, and add a city in that format to `game/tests/saves/`.

## 4. Presentation

Texts of panels and the Inspector are in `engine/prism/game`, the page in `engine/prism/web`. They read the city and never decide outcomes.

## 5. Played cities

`cargo test -p prism-game --test played` fails if played cities develop differently. If the slice is meant to do that, look at what differs with `PRISM_TEXTS`, record `futures.txt` again with `PRISM_RECORD=1`, and explain it in the PR. If the random player never uses the new edit, teach it to in `game/tests/played/player.rs`.

## 6. Docs

- `README.md` (feature list);
- `docs/ARCHITECTURE.md` (owner, order in the tick, invariant);
- `docs/SAVE_FORMAT.md` (new fields, what a missing field means);
- `docs/MASTER_SPEC_AND_ROADMAP.md` (slice status, known gaps);
- `docs/wiki/Glossary.md` for new terms.

## 7. Verify

```bash
npm run verify
```

All of it must pass. Report the real counts. If `verify:full` can run (Chromium installed), run it too; otherwise say it was not run.
