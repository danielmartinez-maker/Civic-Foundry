# Entity ID counter integrity

> The scripts and tests named here belonged to the TypeScript game, which is [retired](adr/0005-retire-typescript.md). They are in commit `0926cf72`.

Utilities, civic facilities, dispatch jobs, incidents, traffic vehicles, trips, transit stops, lines, vehicles, passenger splits, depots, units, freight vehicles, freight orders, shipments, firms and property transactions each own their own monotonically increasing ID counter. On restore, an owner validates its counter and all existing IDs before changing its state. Counters must be positive safe integers and greater than every existing canonical numeric ID in that owner's namespace; duplicate IDs are rejected. Gaps are valid. A counter at the maximum safe integer represents an exhausted namespace, so new allocations fail before charging money or mutating state. Incident creation also leaves its counter unchanged if dispatch cannot allocate a job.

These checks use existing save fields and add no save version. Candidate hydration rejects a forged counter; an unsuccessful direct restore leaves the owner unchanged. Older saves with valid counters continue unchanged. Two counters are owner-local by necessity: trip generation retains no issued trips (in-flight trips live with traffic vehicles), so it validates form and exhaustion only; the shipment counter is validated by the economy scheduler against the shipment IDs retained on its freight vehicles before any subsystem restores.

## Cross-domain identifier policy

An ID identifies an entity within its authoritative owner's namespace. Consumers retain the complete opaque ID and use the owner's typed API to resolve it. Numeric suffixes do not establish identity across domains: `trip:1` and `transit-vehicle:1` are unrelated. Never strip prefixes, infer another owner's next counter, renumber foreign IDs, or join collections by matching suffixes. A shared physical location also does not imply shared identity.

Canonical cadastral parcels, canonical buildings and legacy lots/buildings retain their distinct identities. A compatibility lookup is a projection through the existing adapter, not a new ID allocator. Geometry-derived IDs use the generating owner's stable inputs and ordering; monotonic counters belong to their existing owners. Do not introduce a global counter, wall-clock identity, or random identity stream to bridge those models.

Only an owner issues or retires its IDs. Cross-domain commands use typed references and the existing transaction boundary. Before hydration commits a candidate, resolve every required live reference through its owner and reject missing or duplicate identities. Owners may retain historical references to removed entities only where their existing save contract explicitly permits it; an ended road incident is not a live lane. Never silently bind a stale reference to a newly allocated entity. Each persisted allocator participates in checkpoints, save validation and deterministic continuation.

The existing counter and reference tests in `tests/save-v9-adversarial.test.ts`, save suites and kernel rollback suites exercise these rules. This policy does not reinterpret valid older saves or rename existing entities.

## Save-format allocation

`docs/SAVE_VERSION_RESERVATIONS.json` is the reviewed repository allocation record. It is coordination metadata, never simulation state. Schema 2 has a frozen baseline of format 1 and keeps the V31 to V34 allocations as `legacyAllocations`; change neither when a new format lands. `npm run policy:check` calls the public `serializeCore` on a small seeded core, checks that `savedWith` matches `package.json`, and requires one landed allocation for every format after the baseline. It rejects duplicate live formats and gaps.

First check that a new format is allowed at all: see [when the save format may go up](SAVE_FORMAT.md#when-the-save-format-may-go-up). `rule` must be `1` or `2`, the rule that requires it.

After the initial claim-only PR is accepted, reserve the next format through a separate claim-update PR before implementing the change. Refresh main, verify other claims and reservations, and merge that record before implementation. An allocation contains `format` (safe integer), `rule` (`1` or `2`), `taskId`, five-digit string `pin`, exact implementation `branch`, `state`, and a nonempty `reason`. A `reserved` entry must match an accepted CLAIMED, IN_PROGRESS, REVIEW or BLOCKED task/PIN/branch row. Only one next-format reservation may be active. A blocked claim retains its reservation until explicitly released; it never expires automatically.

Example for a future accepted claim (replace every identity with its real merged claim):

```json
{
  "format": 2,
  "taskId": "WLD-01",
  "pin": "12345",
  "branch": "feature/wld-01-12345-terrain",
  "state": "reserved",
  "reason": "Persist the claimed terrain edit state"
}
```

The implementation changes its reservation to `landed` together with the new serializer, migration, manifest and tests. Keep the landed entry; its task/PIN must remain in the current register or append-only claim history. A cancelled reservation changes to `released` with an explicit reason, and stays in the record; it does not consume the version, which can then be reserved for another accepted claim. Do not remove landed or released history. Reviewers check the record against refreshed main and the exact PR head before merging. The gate validates the candidate record, while the claim and PR process establishes who may change it; JSON alone is not an atomic lock.

No version is reserved by this KRN-01 policy change. Save V30 remains unchanged.

## KRN-01 / 71746 verification

On 2026-12-18, the focused policy and existing counter/adversarial suite passed 43 tests with no failures. `npm run verify:fast` passed: 1,487 Node tests passed, 0 failed, 5 configured skips; the guard suites, formatting, lint, policy, architecture, typechecks and asset policy also passed. The run used the already installed Blender Python 3.13 on the verification process's PATH after the default Windows Python alias failed; no installation or dependency change was needed.

Independent review identified Node versions without default TypeScript stripping and fenced documentation examples being counted as accepted claims. Both were reproduced with failing tests and fixed. The policy invokes the live serializer with explicit stripping and reads only the canonical register/history outside fenced blocks. The bootstrap baseline is fixed, and blocked reservations remain allocated until an explicit release. Production build and browser smoke were not run for this repository-policy-only change.
