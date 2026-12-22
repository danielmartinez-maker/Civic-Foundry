# Civic Foundry Documentation

This directory contains the project's canonical technical documentation, accepted architecture records, implementation/design material, and the repository-backed Civic Foundry wiki.

## Canonical product specification

- [Master specification and roadmap](MASTER_SPEC_AND_ROADMAP.md) — product scope, delivery tasks, acceptance gates and mandatory five-digit claim register.
- [Agent implementation prompt](AGENT_IMPLEMENTATION_PROMPT.md) — reusable claim-first workflow.

## Wiki

Start with **[Civic Foundry Wiki Home](wiki/Home.md)** for a structured overview of the product, current status, major simulation domains, rendering, persistence, contribution workflow, known technical debt, and terminology.

## Canonical technical references

- [Architecture](ARCHITECTURE.md) — runtime boundaries and authoritative ownership.
- [Save Format](SAVE_FORMAT.md) — persistence and migration authority, including [when the save version may go up](SAVE_FORMAT.md#when-the-save-version-may-go-up).
- [Simulation](SIMULATION.md) — simulation-system behavior and contracts.
- [Testing](TESTING.md) — verification strategy and test gates.
- [Test Matrix](TEST_MATRIX.md) — local commands and CI ownership.
- [Engineering Standards](ENGINEERING_STANDARDS.md) — repository engineering rules.
- [Native Engine — Stack 0](cpp/NATIVE_ENGINE.md) — transitional/shadow C++ mirror; TypeScript remains gameplay-authoritative. New Prism work targets Rust, starting with the approved [flood trial](superpowers/specs/2026-12-22-prism-rust-flood-trial-design.md).
- [Balancing](BALANCING.md) — balancing/calibration guidance.
- [ADRs](adr/) — accepted architecture decisions.
- [Art documentation](art/) — presentation and asset guidance.
- [Superpowers design/spec material](superpowers/) — approved designs, plans, and historical implementation material.

## Source-of-truth rule

When documents disagree, prefer accepted current code plus fresh verification evidence, then the root `README.md`, `docs/ARCHITECTURE.md`, `docs/SAVE_FORMAT.md`, and accepted ADRs before explanatory or historical planning documents.

A specification describes intent; it does not by itself prove implementation.
