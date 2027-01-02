# Public opinion

Residents judge the city by ten things, and approve of it if it gives them what they care about.

| Concern           | Satisfied by                                                           | Matters most to          |
| ----------------- | ---------------------------------------------------------------------- | ------------------------ |
| Work              | Employment: nobody below 50%, everybody from 95%                       | everyone but the elderly |
| Cost of homes     | What their own home costs, as a share of their income                  | lower incomes            |
| Safety            | Fire and police at their home, half each                               | the elderly, parents     |
| Healthcare        | Healthcare at their home                                               | the elderly              |
| Schools           | Education at their home                                                | parents                  |
| Waste collection  | How reliably waste is collected                                        | all alike                |
| Power and water   | What arrives, by the one that lacks more                               | all alike                |
| Getting around    | How well people in the city get where they want                        | all alike                |
| Parks             | The worth of parks within a walk                                       | parents, the elderly     |
| Taxes and charges | The tax on homes: everybody up to 10%, nobody at 25%; and pricey water | higher incomes           |

**From satisfaction to approval.** Each group of households weighs the ten concerns by its income and its kind. Nobody in a group approves if its weighted satisfaction is 30% or less, everybody does from 80%, and in between the share grows evenly. What is not measured yet, such as services at a new home, does not count. Only adults count, and youths from 18 are adults. Adults without a home do not approve, and only care about homes. The _main concern_ is what costs a group the most satisfaction.

**What players see.** The City panel shows the approval, the number of adults and the main concern of the city and of each service district, and how satisfied people are with each concern. The layer **Housing → Approval of the city** shows it for each home, and the Inspector for the home that is selected.

**Districts** are the service districts of the map, with the numbers that the district report uses. A home outside of any district counts for the city only. So does someone without a home.

**Player-drawn opinion areas.** Draw an ordinary Policy Area over homes and select **Sample drawn areas** in the City panel to see a separate snapshot report of the actual adults living on its cells, their adult-weighted approval and main concern in the City panel. Empty areas report no measured adult opinion; people without a home count only in the citywide report. These reports use the existing area IDs (a cell belongs to at most one area), not electoral constituencies or service district boundaries. Sample again after redrawing or removing areas; the report labels its sampling tick and resets when another city is loaded.

**Who owns it.** Nobody: `engine/prism/city/src/city/opinion.rs` works it out from what other systems own, whenever someone asks. The panel aggregates the very same home tallies into the existing area geometry; no separate poll or saved fields. Opinion itself changes nothing and is not saved. Residents vote by it in [elections](POL02_ELECTIONS.md).

**Not there yet.** There are no parties. [Campaigns](POL03_CAMPAIGNS.md) and [petitions](POL04_PETITIONS.md) change votes and not opinions. People do not remember what a city was like before, or hear what others think.
