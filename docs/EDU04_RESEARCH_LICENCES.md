# Licences for research

What the [college](EDU02_COLLEGE.md) finds out helps the factories of the city. Players can also sell it: then firms in other cities pay for licences. The choice is in the City panel.

|                                                                    | Only for the city   | Licences for others                                    |
| ------------------------------------------------------------------ | ------------------- | ------------------------------------------------------ |
| Income each month                                                  | $0                  | $60 for each 1% of all that can be known, up to $6,000 |
| What factories of the city gain from [research](EDU03_RESEARCH.md) | All of it, up to 8% | Half of it, as others make the same                    |

So licences help a city with much research and few factories, and cost a city with many factories more than they bring. Players can change their mind at any time. Knowledge fades without research, and the income with it. [Public patents](EDU03_RESEARCH.md) stay as they are.

**What players see.** The City panel says what firms elsewhere would pay or paid, and how much more the factories make. The money is in the cash statement of the Budget panel, as "Research licences".

**Who owns it.** `ResearchLicences` in `engine/prism/city/src/city/research_licences.rs` has the choice and the last income. `Research` still owns what is known, and the treasury gets the money once a month.

**Saves.** The optional field [`researchLicences`](SAVE_FORMAT.md#research-licences). Older cities sell none.

**Not there yet.** Firms in the city that begin with an idea of the college, and single ideas with a price of their own. The numbers are first guesses.
