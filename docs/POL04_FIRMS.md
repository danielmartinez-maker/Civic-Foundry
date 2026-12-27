# Petitions of firms

Residents are not the only ones who want something. Firms ask for lower taxes, or for power and water that do not run short.

**When firms ask.** Every five months, if at least four firms are open and nothing else is asked, they choose what bothers them most:

| Wish                              | When they ask               | What they accept           |
| --------------------------------- | --------------------------- | -------------------------- |
| A lower profit tax                | It is above 5%              | Halfway back to 5%         |
| Lower taxes on shops and industry | One of them is above 12%    | Halfway back to 12%        |
| Enough power and water            | More than 5% of one missing | No more than 5% is missing |

**What the mayor can do.** Promise it or decline, within two months. A promise has to be kept within six months. Firms and residents remember the answer for a year, less and less. Until then, firms do not ask for the same again.

**What an answer changes.** It changes how firms trust the city. A kept promise wins trust, and more people start firms. To decline costs a little, no answer costs more, and a broken promise costs most.

**What residents think.** If firms get lower taxes while residents miss safety, doctors, schools, parks or waste collection, the mayor loses up to 5% of the votes. The more is missing, the more votes. Power and water are good for everyone and cost no votes.

**What players see.** The Economy panel says who asks, how it is now, how much time is left, how firms trust the mayor and what that costs in votes. News comes when firms ask, and a message when a promise is kept or broken.

**Who owns it.** `Appeals` in `engine/prism/city/src/appeals.rs` owns what firms ask for and which answers they remember. Taxes, power and water stay with their own systems. The economy reads the trust when founders decide, and public opinion reads the lost votes.

**Saves.** The optional field [`appeals`](SAVE_FORMAT.md#appeals). In an older city, firms remember nothing.

**Not there yet.** Better roads for freight as a wish, money for campaigns, associations with names, and several petitions of firms at once. The numbers are first guesses.
