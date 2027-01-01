# City radio

The city can run a radio station that tells voters the side of the mayor. Players choose that in the City panel.

**What it changes.** [Newspapers](MED01_NEWSPAPERS.md) make voters care more about what is on their front pages. With the station, that is only half as much. That helps a mayor whose trouble is in the papers, and it also takes half of what good news brings.

**What it risks.** Who praises the city on air and hides trouble loses more. What reporters find out costs 50% more voters: 6% and not 4% if it was a secret, and 1.5% and not 1% if the books are public.

**What it costs.** $80 a month, and $0.10 for each resident. In a city without newspapers there is nothing to answer, so a station is a waste of money.

**What players see.** The City panel says what the station costs, what it helps and what it risks. The News panel shows how people would vote with and without newspapers, as before.

**Who owns it.** `CityRadio` in `engine/prism/city/src/city/city_radio.rs` has the choice. `Press` keeps what newspapers wrote, and public opinion asks both.

**Saves.** The optional field [`cityRadio`](SAVE_FORMAT.md#city-radio). Older cities have none.

**Not there yet.** Private stations, owners and money of the media, and programs. The numbers are first guesses.
