# Elementary school enrollment

> Since [people are persons](PER05_PEOPLE.md), pupils are counted from the children who live in each building, in whole numbers. The rest of this page describes how it was before; which school takes whom has not changed.

The live city counts children in the HouseholdRegistry's weighted household cohorts, not a citywide percentage applied to theoretical housing capacity. Only occupied residential buildings contribute. The service-demand model and school allocator read the same cohort projection each service pass; zero housed child weight means zero elementary demand. Fractional counts represent cohorts, not invented individual profiles.

Pupils keep the existing deterministic route and school ordering. Unreachable pupils are eligible but cannot enroll; reachable pupils who cannot fit staffed seats count as unmet seat demand. The school Inspector reports enrollment plus citywide reachable and eligible totals. The existing aggregate graduation mechanism still responds to education quality; individual progression and skills are separate work. No save fields were added. The legacy V7 reference retains its original estimated cohort.

Per-home weights sum by stable household key and are rounded to one billionth of a pupil (maximum error 0.0000000005 per home). This removes machine-epsilon differences in household weights reconstructed from older saves without changing the registry or relaxing exact continuation comparisons.

A loaded city retains its last citywide education snapshot, but does not save per-school enrollment. The Inspector names the city totals as the last pass and marks school details pending until the next education pass.
