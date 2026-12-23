# ADR 0005: The TypeScript Game Is Retired

- Status: Accepted
- Date: 2026-12-23
- Completes: [ADR 0004](0004-rust-game.md), which kept TypeScript as the reference until a decision of its own.

## Context

Players run the Rust game in `engine/prism`. TypeScript stayed to check it, so every change was made and tested twice, and CI played the same cities in both for almost half an hour. The owner decided to stop that.

A comparison only shows that two programs agree. Before TypeScript went, Rust got evidence of its own while the comparison still proved it right:

- The game calculates with its own mathematics, so browsers and tests make the same city to the last digit.
- `engine/prism/game/tests/played` opens the same city in all 27 save formats, refuses hundreds of damaged saves, and plays new, saved and random cities. After every hour of play it compares all texts, pictures and the save with fingerprints recorded when both games agreed.

## Decision

- `src/`, its tests, its older browser smokes, the comparison and the TypeScript tool chain are removed.
- Rust is the only authority. Its tests decide whether a change is right.
- A change that is meant to alter how cities develop records the fingerprints again and says so in its pull request.
- V1 to V34 saves keep loading.
- `cpp/` stays for now. It is tested only when it changes, and no longer against TypeScript.

## Consequences

- A gameplay change is made once, and CI no longer waits for the comparison.
- Rust may now depart from habits of the old game that were kept only to match it.
- The last commit with TypeScript is `0926cf72`. Older documents name files under `src/` and `tests/*.test.ts`. [Prism in Rust](../PRISM_RUST.md#where-the-systems-of-the-old-game-are) says where each system is now.
- Tests of single rules in TypeScript are gone, with the browser checks of the old page. The fingerprints notice a change in any rule that a played city uses, but not in one that none reaches, and they do not say which rule is meant. New work in Rust needs tests of its own.
- To go back, restore that commit's files. Saves need no change.
