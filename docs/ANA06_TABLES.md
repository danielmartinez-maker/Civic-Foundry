# Numbers of a city as tables

Players can take numbers of their city to other programs, such as those for spreadsheets. In the menu, under **Saved cities**, there are two buttons next to those for files of the city.

| Button                              | File                              | Rows                                                                                                                                       |
| ----------------------------------- | --------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------ |
| Download the last months as a table | `civic-foundry-months-tick-….csv` | One for each of the last 24 months: people, households, those with and without work, and what all households earned, spent, saved and owed |
| Download all payments as a table    | `civic-foundry-cash-tick-….csv`   | One for each payment in or out of the treasury, in order, with its reason and the balance after it                                         |

**The form.** Columns have commas between them and the first line says what they are. Money is in dollars. Texts are in quotes. One that begins like a formula gets an apostrophe, so that no program runs it.

**The same city gives the same file.** The tables only have what the city itself knows. They do not depend on the time, the language or the computer, so two players with the same save get the same bytes. To see how a city got there, download a [recording](KRN06_RECORDINGS.md).

**Who owns it.** `Table` in `engine/prism/game/src/tables.rs` reads the months of `Households` and the payments of `Treasury`. Nothing is kept or changed.

**Not there yet.** Tables of districts, firms, traffic and services, more than 24 months, and diagnostics of speed.
