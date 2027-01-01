# Chronicle

The city writes down what happened in it and when. Players read it in the City panel, with the newest year first.

**What is told.**

- The first time that the city has 1, 100, 250, 500, 1,000 residents and so on up to 250,000. If a city grows past several of these in one month, only the largest is told.
- Elections that the mayor won or lost, and referendums.
- Storms, floods, droughts and earthquakes.
- The third month in a row in which the city could not pay its bills, and a default on its bonds.
- The first transit line, library, hotel, shelter and homes of the city, the college and the stadium.
- At the end of each year: residents, people with work, the money of the city and how many adults approve of the mayor.

Most of this is written down at the end of a month. Disasters have the month in which they began.

**Your notes.** Players write notes of their own, of up to 200 characters. Each gets the month in which it was written and stands among what happened then. Notes can be taken out again. A city keeps up to 100 of them and forgets none by itself.

**What it changes.** Nothing. The chronicle only watches, and nothing in the city reads it.

**How long it gets.** At most 300 events and 200 years. After that, the oldest disasters, elections, votes and money troubles go first, and then the oldest years. The sizes of the city and the first buildings stay.

**Older cities.** Their chronicle starts when they are opened. The elections and referendums that their saves still have are told with their real dates. Buildings that are already there are told as if they were new, because nobody wrote down when they were built.

**Who owns it.** `Chronicle` in `engine/prism/city/src/chronicle.rs`. `City::write_chronicle` runs at the end of each round and reads the other systems.

**Saves.** The optional field [`chronicle`](SAVE_FORMAT.md#chronicle).

**Not there yet.** Changes in how the city gets its energy, pictures, and maps of earlier years.
