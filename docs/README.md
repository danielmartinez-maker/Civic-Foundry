# Civic Foundry Documentation

This directory contains the project's canonical technical documentation, accepted architecture records, implementation/design material, and the repository-backed Civic Foundry wiki.

## Canonical product specification

- [Master specification and roadmap](MASTER_SPEC_AND_ROADMAP.md) — product scope, delivery tasks, acceptance gates and mandatory five-digit claim register.
- [Agent implementation prompt](AGENT_IMPLEMENTATION_PROMPT.md) — reusable claim-first workflow.

## Wiki

Start with **[Civic Foundry Wiki Home](wiki/Home.md)** for a structured overview of the product, current status, major simulation domains, rendering, persistence, contribution workflow, known technical debt, and terminology.

## Canonical technical references

- [Architecture](ARCHITECTURE.md) — runtime boundaries and authoritative ownership.
- [How to add a system](NEW_SYSTEMS.md) — where the parts of a new system go, by its shape.
- [Save Format](SAVE_FORMAT.md) — persistence and migration authority, including [when the save format may go up](SAVE_FORMAT.md#when-the-save-format-may-go-up).
- [Simulation](SIMULATION.md) — simulation-system behavior and contracts.
- [Testing](TESTING.md) — verification strategy and test gates.
- [Invariants and explanations](ANA07_INVARIANTS.md) — what must hold in every city, and how the Inspector explains prices and households.
- [Test Matrix](TEST_MATRIX.md) — local commands and CI ownership.
- [Engineering Standards](ENGINEERING_STANDARDS.md) — repository engineering rules.
- [Prism in Rust](PRISM_RUST.md) — the game that players run, where each system is, and how it is tested.
- [Native Engine — Stack 0](cpp/NATIVE_ENGINE.md) — transitional C++ mirror that the game does not load.
- [Mods, and the game's own data](MOD07_MODS.md) — how to make a mod, and the files with the numbers of the game.
- [ADRs](adr/) — accepted architecture decisions.
- [Art documentation](art/) — presentation and asset guidance.
- [Superpowers design/spec material](superpowers/) — approved designs, plans, and historical implementation material.

## Names from the old game

Documents of single features and the wiki often name files under `src/`, tests in `tests/*.test.ts` or systems such as `CivicInstitutionSystem`. Those belonged to the TypeScript game, which was [retired](adr/0005-retire-typescript.md) after commit `0926cf72`. The rules that they describe are in the Rust game. [This table](PRISM_RUST.md#where-the-systems-of-the-old-game-are) says where.

## Source-of-truth rule

When documents disagree, prefer accepted current code plus fresh verification evidence, then the root `README.md`, `docs/ARCHITECTURE.md`, `docs/SAVE_FORMAT.md`, and accepted ADRs before explanatory or historical planning documents.

A specification describes intent; it does not by itself prove implementation.
