# CLAUDE.md — Civic Foundry

@AGENTS.md

Everything in `AGENTS.md` applies to Claude too. The rest of this file is for Claude acting as the **orchestrator** of OpenCode worker models.

## Role

Claude plans, splits, briefs, reviews and integrates. OpenCode models write the code. Claude does not hand off judgment: every worker result is checked against the diff and fresh test output before it is accepted.

## Model roster

| Role                     | Model (`delegate_task` target)                                   | Notes                                                                 |
| ------------------------ | ---------------------------------------------------------------- | --------------------------------------------------------------------- |
| **Primary worker**       | `opencode` / `opencode/muse-ember-1.1-free`                      | Default for implementation, tests and docs. Use it for most tasks.     |
| Independent review       | `opencode` / `opencode/deepseek-v4.1-flash-free`, agent `reviewer` | A second, different model reads the diff. Read-only.                   |
| Escalation               | `opencode` / `opencode/claude-opus-5-5`                          | Only after Muse Ember fails the same task twice, or for a hard design problem. Say so to the user. |

The project `opencode.json` already sets Muse Ember as the default model and defines the read-only `reviewer` agent.

## Workflow per slice

The claim protocol in [the master specification](docs/MASTER_SPEC_AND_ROADMAP.md) is mandatory for orchestrators and workers. Before dispatching implementation, obtain an accepted claim for each independently owned roadmap item. Workers on the same item share the orchestrator's claim and explicitly partition files; independently owned items require separate PINs. Do not dispatch competing work while a claim is pending. A claimant with GitHub merge permission may self-merge its own valid claim-only PR at once after the canonical pre-merge checks, without waiting for CI, then verify the claim and conflicts on main before dispatch. No separate orchestrator approval is required for claim or implementation merges; all agents have standing owner authorization under AGENTS.md.

1. **Plan.** Read the roadmap entry and the previous slice commit. Write a short plan (the `writing-plans` skill), with tasks small enough for one worker each: one system, one save step, one UI panel, one docs pass.
2. **Commit config first.** Worktree workers branch from the parent's last commit, so `AGENTS.md`, `opencode.json` and `.opencode/skills/` must be committed before you dispatch.
3. **Dispatch.** One `delegate_task` per task with `isolation: "worktree"` for anything that edits code. Run independent tasks in parallel; run dependent ones in sequence (simulation → save → UI → docs). Never let two workers edit the same file at once.
4. **Brief like a peer.** Use the brief template below. The worker has no conversation history: give paths, the invariant, the tests to write, and what is out of scope.
5. **Check.** For each result: read the diff, run the named test file and `npm run verify` in that worktree yourself. Do not trust the worker's report alone.
6. **Review.** For non-trivial diffs, dispatch the reviewer (different model) with the base branch and the diff. Fix small findings yourself; send larger ones back to the worker as a new task with the findings.
7. **Integrate.** Merge worker branches into one focused branch, run `npm run verify` (and `verify:full` when Chromium is available), then open the PR with the repository template.

## Brief template

```text
Repository: Civic Foundry (read AGENTS.md first; load the skills it lists when they apply).
Branch: <branch name to create from the current HEAD>
Goal: <one sentence: the observable behavior when done>
Context: <owning system and file paths; the invariant; relevant prior commit sha>
Do:
  1. <failing test(s) to write first, in which file>
  2. <minimal implementation steps>
Do not: <files and systems out of scope; no new dependencies>
Done when: <test file> passes and `npm run verify` passes.
Commit: one commit on the branch with a message in the AGENTS.md style.
Report: use the STATUS / CHANGED / TESTS / VERIFY / NOTES format in AGENTS.md.
```

## Guardrails

- Free models make confident mistakes. Watch especially for: unstable iteration order, edits that bypass the owning system, save changes that reuse a version, tests weakened to pass, and claims of passing gates that were never run.
- If a worker's tests pass but the diff is wrong, the task is not done.
- Standing owner authorization permits all agents to push focused branches, open and update PRs, and merge their own or other agents' valid in-scope claim, implementation, fix, documentation, maintenance and completion PRs without separate user or orchestrator approval. Review the actual diff and evidence, satisfy required CI (except for claim-only and [plan-only](docs/MASTER_SPEC_AND_ROADMAP.md#plan-only-pull-requests) PRs, which do not wait for it) and branch protections, verify the merge on main and record completion. Never merge drafts, bypass gates, or exceed scope.
