# Branch naming standard

Every branch name is `<purpose>/<topic>` in lowercase kebab-case, with one of these purposes:

| Prefix | Use |
|---|---|
| `feature/` | New capability or integration work, including stack integration branches |
| `fix/` | Bug fixes |
| `design/` | Designs, specs and implementation plans |
| `docs/` | Documentation-only work |
| `chore/` | Repository, tooling and CI maintenance |
| `archive/<family>/` | Historical, backup, sync, verification and temporary branches kept for evidence |
| `claude/` | Branches owned by an automated Claude Code session (left as is) |

`main` is the integration branch. Do not reuse legacy roadmap phase numbers in new names.

## Migration of existing branches

`branch-rename-map.json` lists every legacy branch and its standard name (158 renames; branches that already used a standard prefix keep their names). The rules were:

- branches behind an open pull request, or used as the base of one, get an active prefix (`feature/`, `design/`), e.g. `feat/cpp-stack-0-migration-foundation` → `feature/cpp-stack-0-migration-foundation`, `civic-2.0-3r-b-intersection-control` → `design/3r-b-intersection-control`;
- `feat/` becomes `feature/`;
- the mislabeled Personhood Core branches become `feature/personhood-core` and `design/personhood-core-plan` (see `BRANCH_PR_CLASSIFICATION.md`, PR #72);
- everything else moves under `archive/<family>/`: `phase0b-*` → `archive/phase-0b/*`, `phase7-*` → `archive/phase-7/*`, `civic-2.0-*` → `archive/civic-2.0/*`, `backup/`, `integration/`, `plan/`, `restack/`, `sync/`, `verify/` → `archive/<same>/`, `temp/`, `tmp/` → `archive/temp/`, and the unexplained `metropolitan-era` / `rebuild-phase3` → `archive/unknown/`.

Nothing is deleted. The renames use GitHub's branch-rename operation, which retargets open pull requests and redirects the old name.

### Applying it

The rename needs a GitHub login with push access (and admin for protected branches):

```bash
node scripts/repository/rename-branches.mjs            # dry run: prints the plan and current state
node scripts/repository/rename-branches.mjs --apply    # performs the renames with `gh api`
```

The script is idempotent: branches already renamed are skipped, and if the new name already exists at the same commit (for example `archive/noop`, created while preparing this migration) the old duplicate name is removed instead. Anyone with a local clone should afterwards run `git fetch --prune` and `git branch -u origin/<new-name>` for checked-out branches.

| Current name | Standard name | Notes |
|---|---|---|
| `__discarded` | `archive/discarded` |  |
| `__noop` | `archive/noop` |  |
| `backup/3r-b-pre-urban-fabric-restack-20260827` | `archive/backup/3r-b-pre-urban-fabric-restack-20260827` |  |
| `backup/isometric-pass-b1-pre-main-restack-20260827` | `archive/backup/isometric-pass-b1-pre-main-restack-20260827` |  |
| `backup/k006-pre-k007-integration-20260905` | `archive/backup/k006-pre-k007-integration-20260905` |  |
| `backup/k009-pre-dependency-rebase-20260905` | `archive/backup/k009-pre-dependency-rebase-20260905` |  |
| `backup/phase-0b-forward-port-pre-main-sync-20260827` | `archive/backup/phase-0b-forward-port-pre-main-sync-20260827` |  |
| `civic-2.0-3r-a-network-semantics` | `archive/civic-2.0/3r-a-network-semantics` |  |
| `civic-2.0-3r-b-intersection-control` | `design/3r-b-intersection-control` | open PR #88 |
| `civic-2.0-phase-0a-inline` | `archive/civic-2.0/phase-0a-inline` |  |
| `civic-2.0-phase-0b-design` | `archive/civic-2.0/phase-0b-design` |  |
| `civic-2.0-phase-0b-forward-port` | `feature/phase-0b-entity-registry-forward-port` | open PR #89; base of PR #72 |
| `civic-2.0-phase-0b-inline` | `feature/phase-0b-entity-registry-inline` | open PR #20 |
| `civic-2.0-phase-0c-design-handoff` | `archive/civic-2.0/phase-0c-design-handoff` |  |
| `feat/1r-world-foundation-2` | `feature/1r-world-foundation-2` |  |
| `feat/c003-monotonic-ts-count-guard` | `feature/c003-monotonic-ts-count-guard` |  |
| `feat/cpp-stack-0-migration-foundation` | `feature/cpp-stack-0-migration-foundation` | base of PR #124, #123 |
| `feat/cpp-stack-2-transportation-mobility-rewrite` | `feature/cpp-stack-2-transportation-mobility-rewrite` | open PR #127 |
| `feat/k003-invariant-runner-cpp-rewrite` | `feature/k003-invariant-runner-cpp-rewrite` |  |
| `feat/k008-system-scheduler-cpp-rewrite` | `feature/k008-system-scheduler-cpp-rewrite` |  |
| `feature/phase-3r-personhood-core` | `feature/personhood-core` | open PR #72 |
| `integration/b1-uf-941a9d5-verify` | `archive/integration/b1-uf-941a9d5-verify` |  |
| `integration/b1-uf-941a9d5-verify-2` | `archive/integration/b1-uf-941a9d5-verify-2` |  |
| `integration/b1-uf-941a9d5-verify-3` | `archive/integration/b1-uf-941a9d5-verify-3` |  |
| `integration/b1-uf-941a9d5-verify-4` | `archive/integration/b1-uf-941a9d5-verify-4` |  |
| `integration/b1-uf-941a9d5-verify-5` | `archive/integration/b1-uf-941a9d5-verify-5` |  |
| `integration/b1-uf-941a9d5-verify-6` | `archive/integration/b1-uf-941a9d5-verify-6` |  |
| `integration/b1-uf-941a9d5-verify-7` | `archive/integration/b1-uf-941a9d5-verify-7` |  |
| `integration/b1-uf-941a9d5-verify-9` | `archive/integration/b1-uf-941a9d5-verify-9` |  |
| `integration/n3-phase0b-main-clean` | `archive/integration/n3-phase0b-main-clean` |  |
| `integration/stack-0-stack-2-transportation` | `feature/integration-stack-0-stack-2-transportation` | open PR #124 |
| `integration/stack-0-through-4-native-authority` | `feature/integration-stack-0-through-4-native-authority` | open PR #131 |
| `metropolitan-era` | `archive/unknown/metropolitan-era` |  |
| `phase0a-browser-smoke` | `archive/phase-0a/browser-smoke` |  |
| `phase0a-perf-post` | `archive/phase-0a/perf-post` |  |
| `phase0a-perf-pre` | `archive/phase-0a/perf-pre` |  |
| `phase0b-current-profile` | `archive/phase-0b/current-profile` |  |
| `phase0b-current-profile2` | `archive/phase-0b/current-profile2` |  |
| `phase0b-global-revision-fastpath-red` | `archive/phase-0b/global-revision-fastpath-red` |  |
| `phase0b-green-focus` | `archive/phase-0b/green-focus` |  |
| `phase0b-incremental-integrity-green-gate` | `archive/phase-0b/incremental-integrity-green-gate` |  |
| `phase0b-incremental-integrity-red` | `archive/phase-0b/incremental-integrity-red` |  |
| `phase0b-integrity-profile` | `archive/phase-0b/integrity-profile` |  |
| `phase0b-integrity-profile2` | `archive/phase-0b/integrity-profile2` |  |
| `phase0b-layer-profile` | `archive/phase-0b/layer-profile` |  |
| `phase0b-method-profile` | `archive/phase-0b/method-profile` |  |
| `phase0b-optimized-method-profile` | `archive/phase-0b/optimized-method-profile` |  |
| `phase0b-outer-noop-patch-runner` | `archive/phase-0b/outer-noop-patch-runner` |  |
| `phase0b-outer-noop-red` | `archive/phase-0b/outer-noop-red` |  |
| `phase0b-partition-index-apply` | `archive/phase-0b/partition-index-apply` |  |
| `phase0b-partition-index-red` | `archive/phase-0b/partition-index-red` |  |
| `phase0b-perf-anchor-rerun` | `archive/phase-0b/perf-anchor-rerun` |  |
| `phase0b-perf-base-anchor` | `archive/phase-0b/perf-base-anchor` |  |
| `phase0b-perf-paired-optimized` | `archive/phase-0b/perf-paired-optimized` |  |
| `phase0b-perf-paired-runner` | `archive/phase-0b/perf-paired-runner` |  |
| `phase0b-perf-paired-source-delta` | `archive/phase-0b/perf-paired-source-delta` |  |
| `phase0b-perf-post` | `archive/phase-0b/perf-post` |  |
| `phase0b-perf-post-rerun` | `archive/phase-0b/perf-post-rerun` |  |
| `phase0b-perf-post2` | `archive/phase-0b/perf-post2` |  |
| `phase0b-perf-post3` | `archive/phase-0b/perf-post3` |  |
| `phase0b-perf-pre` | `archive/phase-0b/perf-pre` |  |
| `phase0b-perf-profile` | `archive/phase-0b/perf-profile` |  |
| `phase0b-record-green` | `archive/phase-0b/record-green` |  |
| `phase0b-record-red` | `archive/phase-0b/record-red` |  |
| `phase0b-record-red2` | `archive/phase-0b/record-red2` |  |
| `phase0b-red-focus` | `archive/phase-0b/red-focus` |  |
| `phase0b-reference-delta-red` | `archive/phase-0b/reference-delta-red` |  |
| `phase0b-source-delta-cycle-a-gate` | `archive/phase-0b/source-delta-cycle-a-gate` |  |
| `phase0b-source-delta-cycle-b-gate` | `archive/phase-0b/source-delta-cycle-b-gate` |  |
| `phase0b-source-delta-profile` | `archive/phase-0b/source-delta-profile` |  |
| `phase0b-task1-green-gate` | `archive/phase-0b/task1-green-gate` |  |
| `phase0b-task2-green-gate` | `archive/phase-0b/task2-green-gate` |  |
| `phase0b-task2-green-gate2` | `archive/phase-0b/task2-green-gate2` |  |
| `phase0b-task2-red-gate` | `archive/phase-0b/task2-red-gate` |  |
| `phase0b-task3-green-gate` | `archive/phase-0b/task3-green-gate` |  |
| `phase0b-task3-red-gate` | `archive/phase-0b/task3-red-gate` |  |
| `phase0b-task4-green-gate` | `archive/phase-0b/task4-green-gate` |  |
| `phase0b-task4-red-gate` | `archive/phase-0b/task4-red-gate` |  |
| `phase0b-task5-green-gate` | `archive/phase-0b/task5-green-gate` |  |
| `phase0b-task5-red-gate` | `archive/phase-0b/task5-red-gate` |  |
| `phase0b-task6-green-gate` | `archive/phase-0b/task6-green-gate` |  |
| `phase0b-task6-red-gate` | `archive/phase-0b/task6-red-gate` |  |
| `phase0b-top-level-revision-red` | `archive/phase-0b/top-level-revision-red` |  |
| `phase0b-top-level-revision-red2` | `archive/phase-0b/top-level-revision-red2` |  |
| `phase0b-top-revision-apply` | `archive/phase-0b/top-revision-apply` |  |
| `phase0b-traffic-identity-green-gate` | `archive/phase-0b/traffic-identity-green-gate` |  |
| `phase0b-traffic-identity-perf` | `archive/phase-0b/traffic-identity-perf` |  |
| `phase0b-traffic-identity-red` | `archive/phase-0b/traffic-identity-red` |  |
| `phase0b-validation-fastpath-profile` | `archive/phase-0b/validation-fastpath-profile` |  |
| `phase0b-validation-fastpath-profile2` | `archive/phase-0b/validation-fastpath-profile2` |  |
| `phase0b-validation-fastpath-red` | `archive/phase-0b/validation-fastpath-red` |  |
| `phase4-final-audit` | `archive/phase-4/final-audit` |  |
| `phase4-public-services` | `archive/phase-4/public-services` |  |
| `phase5-publish-staging` | `archive/phase-5/publish-staging` |  |
| `phase6-execution` | `archive/phase-6/execution` |  |
| `phase6-plan-staging` | `archive/phase-6/plan-staging` |  |
| `phase6-source-export` | `archive/phase-6/source-export` |  |
| `phase7-housing-choice-redevelopment` | `archive/phase-7/housing-choice-redevelopment` |  |
| `phase7-housing-development-policy-controls` | `archive/phase-7/housing-development-policy-controls` |  |
| `phase7-land-housing-intelligence-ui` | `archive/phase-7/land-housing-intelligence-ui` |  |
| `phase7-land-housing-intelligence-ui-red` | `archive/phase-7/land-housing-intelligence-ui-red` |  |
| `phase7-land-housing-market` | `archive/phase-7/land-housing-market` |  |
| `phase7-redevelopment-execution` | `archive/phase-7/redevelopment-execution` |  |
| `phase7-tenure-relocation` | `archive/phase-7/tenure-relocation` |  |
| `phase8a-utility-networks` | `feature/legacy-phase-8a-utility-networks` | open PR #14 |
| `plan/phase-3r-personhood-core` | `archive/plan/phase-3r-personhood-core` |  |
| `plan/phase-3r-personhood-core-final` | `archive/plan/phase-3r-personhood-core-final` |  |
| `plan/phase-3r-personhood-core-final2` | `archive/plan/phase-3r-personhood-core-final2` |  |
| `plan/phase-3r-personhood-core-final3` | `design/personhood-core-plan` | open PR #71 |
| `plan/phase-3r-personhood-core-real` | `archive/plan/phase-3r-personhood-core-real` |  |
| `plan/phase-3r-personhood-core-real2` | `archive/plan/phase-3r-personhood-core-real2` |  |
| `plan/phase-3r-personhood-core-v2` | `archive/plan/phase-3r-personhood-core-v2` |  |
| `plan/phase-3r-personhood-core-v3` | `archive/plan/phase-3r-personhood-core-v3` |  |
| `plan/phase-3r-personhood-core-v4` | `archive/plan/phase-3r-personhood-core-v4` |  |
| `plan/phase-3r-personhood-core-v5` | `archive/plan/phase-3r-personhood-core-v5` |  |
| `plan/phase-3r-v9-restack` | `archive/plan/phase-3r-v9-restack` |  |
| `plan/phase-3r-v9-restack-final` | `archive/plan/phase-3r-v9-restack-final` |  |
| `plan/phase-3r-v9-restack-final10` | `archive/plan/phase-3r-v9-restack-final10` |  |
| `plan/phase-3r-v9-restack-final11` | `archive/plan/phase-3r-v9-restack-final11` |  |
| `plan/phase-3r-v9-restack-final12` | `archive/plan/phase-3r-v9-restack-final12` |  |
| `plan/phase-3r-v9-restack-final13` | `archive/plan/phase-3r-v9-restack-final13` |  |
| `plan/phase-3r-v9-restack-final2` | `archive/plan/phase-3r-v9-restack-final2` |  |
| `plan/phase-3r-v9-restack-final3` | `archive/plan/phase-3r-v9-restack-final3` |  |
| `plan/phase-3r-v9-restack-final4` | `archive/plan/phase-3r-v9-restack-final4` |  |
| `plan/phase-3r-v9-restack-final5` | `archive/plan/phase-3r-v9-restack-final5` |  |
| `plan/phase-3r-v9-restack-final6` | `archive/plan/phase-3r-v9-restack-final6` |  |
| `plan/phase-3r-v9-restack-final7` | `archive/plan/phase-3r-v9-restack-final7` |  |
| `plan/phase-3r-v9-restack-final8` | `archive/plan/phase-3r-v9-restack-final8` |  |
| `plan/phase-3r-v9-restack-final9` | `archive/plan/phase-3r-v9-restack-final9` |  |
| `rebuild-phase3` | `archive/unknown/rebuild-phase3` |  |
| `restack/3r-b-urban-fabric-v10-20260827` | `archive/restack/3r-b-urban-fabric-v10-20260827` |  |
| `restack/isometric-pass-b1-main-20260827` | `archive/restack/isometric-pass-b1-main-20260827` |  |
| `stack-c005-standardize-parity-evidence` | `chore/stack-c005-standardize-parity-evidence` |  |
| `sync/main-into-phase-0b-forward-port` | `archive/sync/main-into-phase-0b-forward-port` |  |
| `sync/main-into-phase-0b-forward-port-clean` | `archive/sync/main-into-phase-0b-forward-port-clean` |  |
| `sync/main-into-phase-0b-forward-port-exact` | `archive/sync/main-into-phase-0b-forward-port-exact` |  |
| `sync/main-into-phase-0b-forward-port-final` | `archive/sync/main-into-phase-0b-forward-port-final` |  |
| `sync/main-into-phase-0b-forward-port-final-final` | `archive/sync/main-into-phase-0b-forward-port-final-final` |  |
| `sync/main-into-phase-0b-forward-port-last` | `archive/sync/main-into-phase-0b-forward-port-last` |  |
| `sync/main-into-phase-0b-forward-port-merge` | `archive/sync/main-into-phase-0b-forward-port-merge` |  |
| `sync/main-into-phase-0b-forward-port-merge-main` | `archive/sync/main-into-phase-0b-forward-port-merge-main` |  |
| `sync/main-into-phase-0b-forward-port-one` | `archive/sync/main-into-phase-0b-forward-port-one` |  |
| `sync/main-into-phase-0b-forward-port-pr` | `archive/sync/main-into-phase-0b-forward-port-pr` |  |
| `sync/main-into-phase-0b-forward-port-use-this` | `archive/sync/main-into-phase-0b-forward-port-use-this` |  |
| `sync/main-into-urban-fabric-2.0` | `archive/sync/main-into-urban-fabric-2.0` |  |
| `sync/phase0b-reconcile-v4` | `archive/sync/phase0b-reconcile-v4` |  |
| `sync/phase0b-reconcile-v5` | `archive/sync/phase0b-reconcile-v5` |  |
| `sync/urban-fabric-lock` | `archive/sync/urban-fabric-lock` |  |
| `temp/14r-a-final-verify` | `archive/temp/14r-a-final-verify` |  |
| `temp/14r-a-final-verify-2` | `archive/temp/14r-a-final-verify-2` |  |
| `temp/phase-0b-ci-base` | `archive/temp/phase-0b-ci-base` |  |
| `temp/phase-0b-delta-index-green` | `archive/temp/phase-0b-delta-index-green` |  |
| `temp/phase-0b-delta-index-red` | `archive/temp/phase-0b-delta-index-red` |  |
| `tmp-stack0-do-not-use` | `archive/temp/stack0-do-not-use` |  |
| `tmp/c002-ledger-generation` | `archive/temp/c002-ledger-generation` |  |
| `tmp/stack1-stack0-integration` | `archive/temp/stack1-stack0-integration` |  |
| `verify-phase0a-browser-smoke` | `archive/verify/phase0a-browser-smoke` |  |
| `verify/k004-c005-parity-evidence` | `archive/verify/k004-c005-parity-evidence` |  |
