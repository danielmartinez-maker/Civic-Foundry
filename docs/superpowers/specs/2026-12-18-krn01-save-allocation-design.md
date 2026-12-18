# KRN-01 / 71746: Identifier policy and save allocation

Complete the remaining KRN-01 coordination contract. Existing owner counter validation remains authoritative. Document IDs as owner-scoped opaque values: consumers retain the full ID and resolve it through its owner, never compare numeric suffixes across domains or allocate another owner's IDs. Compatibility IDs remain distinct from canonical IDs.

## Approach

Extend `scripts/repository-policy.mjs` and its existing tests. A documentation-only policy would leave allocation conflicts unchecked; a new runtime allocator would duplicate owners and change persistence unnecessarily. The existing policy gate can validate a reviewed JSON allocation record against the actual `serializeCore` result, package version, and roadmap claim register.

`docs/SAVE_VERSION_RESERVATIONS.json` starts at baseline V30, the live envelope when this record is introduced. Each subsequent version needs one landed allocation. At most one next version can be reserved, for an exact accepted task, PIN and branch. Released reservations remain with a reason and do not consume the version. Landed entries remain after claims move to history. After the initial claim-only PR is accepted, reserving is done through a separate claim-update PR before implementation, then the implementation marks its allocation landed together with the new serializer. This is a repository integration contract, not runtime state or a lock outside GitHub's normal reviewed merges.

## Acceptance and constraints

- Reject malformed records, reused live versions, gaps, unallocated serializer advances, manifest mismatch, and reservations for the wrong task/PIN/branch or an inactive claim.
- Permit valid baseline, a single next reservation, allocated advances, explicit releases, and archived landed claims.
- Read the current envelope from the live serializer, never infer it from prose.
- No dependencies, new TypeScript files, save bump, simulation changes, native changes, or player UI.
- Run focused policy/counter tests and `npm run verify:fast`; review the complete diff before integration.
