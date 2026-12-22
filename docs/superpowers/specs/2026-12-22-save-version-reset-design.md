# Save version reset

Status: design, awaiting owner approval, 2026-12-22. Nothing here is implemented.
The rules for raising the version are already in force: see
[When the save version may go up](../../SAVE_FORMAT.md#when-the-save-version-may-go-up).

## Why

The save version has reached 34. It climbed because every feature that saved
anything had to create a new version, and the game version was built from the
same number. The owner asked for a smaller, standard number and rules for
raising it.

## Goals

- A small number that rarely changes.
- One meaning per number: the save format and the game version become separate.
- Every existing city still loads and plays on identically.

## Approaches

| Approach | For | Against |
| --- | --- | --- |
| **Start a new count, keep old saves loading (chosen)** | Small number, clean break, no lost cities. | One careful change across the save code, tests and policy check. |
| Keep 34 and only apply the new rules | No code change. | The number stays large. |
| Renumber the old versions | One tidy sequence. | Unsafe: a file marked "5" could mean the old 5 or the new 5. |
| Drop support for old saves | Least code. | Players lose their cities. |

The first is this design's recommendation.

## Design

**Save format 1.** New saves carry `saveFormat: 1` and no longer carry
`saveVersion`. The different field name is what makes old and new files
impossible to confuse. The city data is exactly what V34 holds today.

**Old saves.** A file without `saveFormat` goes through today's V1–V34 loader,
which is then frozen. The next save writes format 1. A file with both fields, or
with a format newer than the game knows, is refused with a clear message and the
player's stored save is left alone.

**Game version.** `package.json` becomes a plain `0.35.0`, with no feature name
attached. It rises when the owner makes a release, not when a feature lands. It
continues from 0.34 so that an update never looks like a downgrade. New saves
record it as `savedWith` for support only; loading never depends on it.

**What the player sees.** "City saved at tick 1200" and "City loaded at tick
1200", with no version number. The save button's tooltip says "Save city". A
file from a newer game says "This city was saved by a newer version of Civic
Foundry."

**Enforcement.** The policy check in `scripts/repository-policy.mjs` stops
tying the game version to the save number. Reservations restart at format 1 in a
new registry schema, with the V31–V34 records kept as history. Each new
reservation must state which rule (1 or 2) requires it, or the check fails.

## Tests

- A saved example of V34 and of older formats loads, saves as format 1, and
  continues identically to the original city.
- Format 1 round trip, corrupt fields, both markers present, and an unknown
  newer format.
- A failed load leaves the stored save and the running city unchanged.
- The policy check rejects a reservation without a valid rule.
- Existing tests and browser smokes that expect 34 move to format 1.

## Cost and risk

It touches the save code, the save and load messages, the policy check, around
15 test files and five browser smokes. A build older than this change cannot
open a format 1 save. Any open branch that adds a save version must be updated
afterwards.

## Before building

KRN-01, which owns save-version allocation, is marked done. Claim a new scoped
KRN-01 slice under the roadmap protocol. Do this before the flood trial, so no
more versions are added in the meantime; the two do not depend on each other.
