# Medicines

People with a [long-term illness](HLT02_LONG_ILLNESS.md) need medicines for years. Some do without them because of the price. The city can pay for them, in the City panel under Long-term illness.

**What it does.** Of the ill who do not have it under control, 4 of 10 now do, also where no clinic is near. So they work as much as others. All of the ill need 30% fewer of their additional visits to a doctor, so clinics have more room.

**What it does not do.** Medicines do not prevent an illness, and nobody gets well faster.

**What it costs.** $8 a month for each of the ill, in one bill with the check-ups.

**What players see.** How many of the ill have it under control with and without medicines, how many fewer patients doctors have, and the price.

**Who owns it.** `LongIllness` in `engine/prism/city/src/long_illness.rs` owns the choice, together with the check-ups.

**In saves.** `medicines` in `longIllness`; see [the save format](SAVE_FORMAT.md#medicines).

**Not there yet.** Pharmacies on the map, medicines that run out, prices that the city negotiates, and nurses and doctors with credentials. The numbers are first guesses.
