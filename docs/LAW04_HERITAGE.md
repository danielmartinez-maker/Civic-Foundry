# Heritage

Players can protect old buildings, so that they stay when the city grows.

**How it works.** Choose a finished building that is at least 5 years old, and press **Protect building** in the Inspector. Homes, shops and factories can all be protected. It does not work while a developer still has money in the building.

**What it does.**

- Nobody replaces the building or changes it to another use, and the bulldozer does not work on it. Owners can still renovate it.
- The city pays half as much as the usual upkeep on top of what the owner pays. So the building lasts longer. In months in which the city cannot pay its bills, it does not pay for this either.
- Homes up to 8 tiles of road away are better to live in. Four buildings nearby are worth the most, and more of them add nothing.
- Visitors like each protected building as much as 2 shops. Only the first 10 count for how many visitors come.

**What it costs.** About $330 a month for a small house, and $800 for a workshop. In a sample town, protecting all 40 buildings used up all of the city's money in less than two years. The land also stays as it is: the Inspector says for how many people or jobs the rules would allow a larger building.

**How it ends.** Players can end the protection, and it stays for 6 more months. Until then they can change their mind.

**What players see.** The Inspector says whether a building is protected, and homes say how many protected buildings are nearby. The Budget panel has the cost of all of them. Search finds them, and the Housing panel names them if developers would like to replace them.

**Who owns it.** `Heritage` in `engine/prism/city/src/heritage.rs`. See [the save format](SAVE_FORMAT.md#heritage).

**Not there yet.** Protection of whole districts, inspections and fines for owners who break building rules, a map layer, and own models for old buildings.
