# Economy Advisor Implementation Plan

> **For agentic workers:** Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox syntax for tracking.

**Goal:** Explain current economic bottlenecks and useful next actions in the existing Economy drawer.

**Architecture:** A pure `deriveEconomyAdvice(snapshot, labor?)` function in `src/ui/EconomyPanel.ts` consumes existing authoritative read models. The same panel renders bounded advice above its unchanged detailed metrics. No new owner or save data.

**Tech Stack:** Existing strict TypeScript, CSS, Node tests and Python Playwright smoke infrastructure.

**Spec:** `docs/superpowers/specs/2026-12-19-economy-advisor-design.md`.

## Global constraints

- UX-07 / PIN 22361; preserve active GAM-01, ANA-01 and ANA-02 work.
- No new dependencies, tooling, TypeScript files or persisted state.
- Reuse existing economic and labor snapshots; never mutate simulation inputs.

## Review focus

- Empty versus forming versus re-letting businesses need distinct guidance.
- Missing optional labor data must not invent a skill or commute diagnosis.
- Very small shortages must not be displayed as zero while flagged.
- Multiple problems need a stable bounded order and no contradictory generic advice.
- Narrow drawers and repeated live refresh must remain readable and keyboard accessible.

### Task 1: Explain the economy

**Files:** `src/ui/EconomyPanel.ts`, append-only cases in `tests/economy-presentation.test.ts`, advisor-only selectors in `src/styles.css`, `tests/smoke/ux07_economy_advisor_smoke.py`, canonical architecture/testing notes and dedicated evidence document.

**Interface:** Export `deriveEconomyAdvice(snapshot: EconomyDomainSnapshot, labor?: SkilledLaborSnapshot | null): readonly EconomyAdvice[]`; each advice has a stable id, title, priority label, evidence, action and outcome check. `EconomyPanel.render` retains its existing arguments.

- [x] Add focused tests for first-business, forming/re-letting, actual shortages/distress, qualified-worker distance, skill shortage, job shortage, hiring, neutral fallback, priority limit/order, sub-percent evidence and read-only save behavior.
- [x] Run the focused file and observe failure because the advisor export is missing.
- [x] Implement the pure guidance and semantic markup in the existing panel; style scoped cards with existing color/type tokens.
- [x] Run focused tests and a real Chromium smoke at 1600×1000, 1024×650 and 800×600, including unchanged save data and updates after stepping.
- [x] Run `npm run format`, `npm run verify:fast`, `npm run build`; document actual results and remaining limits.
- [ ] Review and integrate through the authorized PR workflow, preserving the accepted claim and exact tested implementation.
