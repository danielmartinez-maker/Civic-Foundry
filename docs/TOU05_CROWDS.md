# Crowds of visitors

If a city has many visitors for its size, those who live near hotels mind.

**Who minds.** Up to 10 guests in [hotels](TOU01_HOTELS.md) for 100 residents bother nobody. From there on, fewer of those who live in a district with a hotel vote for the mayor or for what the mayor asks: 3 points less at 20 guests for 100 residents, and 12 at 50 or more. Other districts do not notice.

**A limit on rooms.** The city can let hotels rent out all of their rooms, 75% or 50%. Guests who are there already stay as long as they wanted to. With fewer guests, there is less room tax, and shops sell less.

**What players see.** The Budget panel, below the room tax, tells how many guests there are for 100 residents, how many mind, and about how much the room tax brings with the limit of now.

**Who owns it.** `Hotels` in `engine/prism/city/src/hotels.rs` keeps the limit. `engine/prism/city/src/crowds.rs` has the numbers for crowds, and nothing about crowds is saved.

**Saves.** The optional field [`roomLimit`](SAVE_FORMAT.md#room-limit) in `hotels`.

**Not there yet.** How visitors reach the city, and crowds at single sights, at festivals or in the stadium. The numbers are first guesses.
