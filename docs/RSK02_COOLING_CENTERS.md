# Cooling centers

Public buildings can take people in while a [heat wave](RSK01_HEAT_WAVES.md) lasts. Players choose that under **City → Weather → Cooling centers**. New cities and older saves have them closed.

**Which buildings.**

| Building                     | Places | Cost each month that it is hot |
| ---------------------------- | ------ | ------------------------------ |
| Elementary school            | 60     | $150                           |
| Fire station, police station | 20     | $50                            |

Clinics and hospitals need their room for patients. If the city has too little power, only that share of the places is cool enough: half of the power, half of the places.

**Who goes.** People walk along streets for up to 10 cells. Those in the homes with the highest risk get a place first, until the buildings are full.

**What it does.** The [heat risk](RSK01_HEAT_WAVES.md) of those who find a place falls by 70%. So fewer people need healthcare. In the living starter town, 80 of 167 residents find a place, for $200 a month.

**What it costs.** Only buildings that somebody needs open, and only in a heat wave. They cost the same whether they are full or not. The next settlement pays that with the services.

**What players see.** The panel tells how many people find a place and what that costs, also before a heat wave and while the centers are closed. The Inspector shows the places of a building, and for a home how many of its people find one. The layer **Services → Heat risk** has the risk that is left.

**Who owns it.** `CoolingCenters` in `engine/prism/city/src/cooling_centers.rs`. See [the save format](SAVE_FORMAT.md) for the one optional field.

**Not there yet.** Visitors are not on the streets, and lessons, crews and the power that a building takes stay the same. There are no shelters for other disasters and no emergency budget.
