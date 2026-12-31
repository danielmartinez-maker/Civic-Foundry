# Family doctors

Family doctors treat many patients themselves, so that clinics and hospitals have room for the others. The city can pay for them in the City panel, under Family doctors.

**Who has one.** Doctors come slowly: each month 5% more of the residents find one, up to 90%. If the city no longer pays, 10% lose theirs each month.

**What it changes.** 40% of the patients of family doctors do not need a clinic any more. If 90% of the residents have one, 36% fewer patients come. So beds stay free, and the others wait less. Ambulances and people who are hurt in disasters still need a hospital.

**What it costs.** $1.80 a month for each resident who has one. Another clinic also brings room for patients, but only near it.

**What players see.** How many residents have a family doctor now and in the end, how many fewer patients that means, and the price.

**Who owns it.** `FamilyDoctors` in `engine/prism/city/src/city/family_doctors.rs` owns whether the city pays and how many residents have one. Clinics and hospitals get fewer patients from `City::future_patients`.

**Saves.** The optional field [`familyDoctors`](SAVE_FORMAT.md#family-doctors), absent if nobody has one and the city pays none.

**Not there yet.** Practices on the map, doctors who send patients to specialists, and doctors who have to learn their trade in the city. The numbers are first guesses.
