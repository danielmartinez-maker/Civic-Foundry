# Family doctors

Family doctors treat many patients themselves, so that clinics and hospitals have room for the others. The city can pay for them in the City panel, under Family doctors.

**Who has one.** Doctors come slowly: each month 5% more of the residents find one, up to 90%. If the city no longer pays, 10% lose theirs each month.

**What it changes.** 40% of the patients of family doctors do not need a clinic any more. If 90% of the residents have one, 36% fewer patients come. So beds stay free, and the others wait less. Ambulances and people who are hurt in disasters still need a hospital.

**What it costs.** $1.80 a month for each resident who has one. Another clinic also brings room for patients, but only near it.

**Specialist referrals.** In the same panel, turn on **Use free hospital beds**. A quarter of the expected walk-ins from people who have a family doctor and still need care after primary treatment are considered for direct hospital referral, rounded down per intake. At 90% coverage, up to about 21% of all remaining walk-ins can qualify. Only a staffed bed that will be free after discharges and existing queues can be used. Hospitals are tried in service-ID order. Anyone without an available referral bed stays in the normal capacity-weighted allocation. Total walk-in demand, stay lengths, regular treatment, ambulance rules, and what the city pays for doctors do not change. A hospital gets one walk-in cohort per intake even if some were referred. There is no separate referral charge. Turning off payment lets existing coverage wind down; those residents can still use referrals until their coverage ends.

**What players see.** Coverage now and at its limit, how much it reduces walk-in demand, the price, and whether any remaining walk-ins can be referred. Check a hospital in the Inspector to see actual stays and waiting.

**Who owns it.** `FamilyDoctors` owns payment, coverage, and the referral switch. `City::future_patients` still sets total demand. `Services` allocates the same patients to its existing queues; it owns beds and admissions. No other state tracks referrals.

**Saves.** The optional field [`familyDoctors`](SAVE_FORMAT.md#family-doctors) includes `specialistReferrals` only when on. Old saves stay off. Format 2 is unchanged.

**Not there yet.** Practices on the map and doctors who learn their trade in the city. The numbers are first guesses.
