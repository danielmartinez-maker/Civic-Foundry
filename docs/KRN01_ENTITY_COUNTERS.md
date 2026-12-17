# Entity ID counter integrity

Utilities, civic facilities, dispatch jobs and incidents each own their own monotonically increasing ID counter. On restore, an owner validates its counter and all existing IDs before changing its state. Counters must be positive safe integers and greater than every existing canonical numeric ID in that owner's namespace; duplicate IDs are rejected. Gaps are valid. A counter at the maximum safe integer represents an exhausted namespace, so new allocations fail before charging money or mutating state. Incident creation also leaves its counter unchanged if dispatch cannot allocate a job.

These checks use existing save fields and add no save version. Candidate hydration rejects a forged counter; an unsuccessful direct restore leaves the owner unchanged. Older saves with valid counters continue unchanged. Other entity families and cross-domain identifier policy remain KRN-01 follow-up work.
