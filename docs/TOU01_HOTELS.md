# Hotels and visitors

Players build hotels beside roads, on free land without a zone. The toolbar has a group for them, and the keys are H and N. A company runs a hotel, so it costs the city nothing after it is built.

| Hotel       |    Price | Guests at once |
| ----------- | -------: | -------------: |
| Hotel       |  $45,000 |             40 |
| Grand hotel | $110,000 |            120 |

**Who comes.** Every 10 ticks, visitors decide whether to come. A shop that is open is one sight, a park is three, and every 100 residents are one more, because they have guests. For each sight, 1.5 visitors want to come if all works well. Bad streets, or too little power or water, lower that by the same share: in a city where people reach half of what they want to reach, half as many come. Visitors drive in where streets leave the city. A hotel that no open street joins to such a place gets nobody.

**Where they stay.** They first take rooms where there are the most shops and parks within a walk of 12 road cells, then at the next hotel. Who finds no room does not come. A visitor stays for 20 ticks. A month has 50.

**What they do.** Visitors arrive and leave by car, up to ten in each car on the map, and take part in traffic like everyone else. From the hotel they travel to shops, by car, by public transport or on foot. In shops, a guest spends as much as three residents. All guests together add 50% to what shops can sell at most. The city gets room tax for each guest every 10 ticks, and it comes with the monthly settlement.

They also go to the [parks](PUB01_PARKS.md) within a walk, where they take room and wear down paths and lawns. Residents nearby then have less of a crowded park, until the city builds another.

**The room tax.** It is $2 at first. In the Budget panel, players choose none, $1, $2, $4, $6 or $8. Each dollar above $2 keeps 10% of the visitors away, and each dollar below brings 10% more. If more people want to come than there are rooms, a higher tax costs nothing. If rooms are empty, it costs guests, and what they would have spent in shops. The panel says what hotels can expect, and which tax would bring the most money.

**Visitors are not residents.** They have no home, job or household, do not vote, and are not in the number of citizens. Reports about how residents travel leave them out.

**What players see.** The Inspector shows the guests, the sights within a walk, the room tax, who wants to come and why, and what keeps others away. The cash statement has the guests of all hotels and the tax. Search finds hotels. Bulldozing a hotel gives no money back, and its guests are gone.

**Who owns it.** `engine/prism/city/src/hotels.rs` owns where hotels are, how many guests they have and the tax they owe. `city/src/city/visitors.rs` works out who wants to come and sends their cars into traffic. Shops and the monthly settlement read the result. Hotels are drawn with two pictures that used to be offices and shops, so all that looks like a hotel is one.

**Saves.** Optional fields, without a new format. See [the save format](SAVE_FORMAT.md#hotels).

**Not there yet.** Nobody comes by train or plane. Hotels do not use power, water or services themselves, and nobody works in them. A guest has the room from the moment of setting off, not from arriving. There are no conventions. More come in summer than in winter; see [Seasons](TOU04_SEASONS.md).
