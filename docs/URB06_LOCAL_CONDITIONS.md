# Services and supplies by place

The game measures for each building how good its services are and how much of the power and water it needs it gets. But prices of land, rents, projects and firms used one average of the whole city. A street without water was worth as much as one with it.

## What changes for players

- A home, shop or lot with a clinic, school and police nearby is worth more than one without, and brings a higher rent. Before, a new school raised all rents of the city a little.
- Where power or water is short, land is worth less there, building costs more there and only smaller buildings are possible there. The rest of the city is not affected.
- A factory without power makes less, and one with power is not held back by the others.
- Firms open where people can get to them and where there is power, and not everywhere at once.

## Rules

- A building counts with what was measured for it in the last round.
- An empty lot is like the average of the buildings in its block of 8 × 8 cells. In a block without buildings, it is like the average of the city.
- How good services are for a shop is still the average of police and waste collection, and for others that of all services. What workers get done depends on all services, also in shops.
- Without a power station or a water plant, no lot has any supplies. A city without services is still not blamed for that.

## What stays as it was

- How much people want to live in the city, how many can go to work, and what citizens think of the city as a whole still depend on averages.
- What is saved stays the same, as all of this follows from it.

## Where it is

`City::services_at` and `City::supplies_at` in `engine/prism/city/src/city/local.rs`. Firms get theirs as a `Locality`.
