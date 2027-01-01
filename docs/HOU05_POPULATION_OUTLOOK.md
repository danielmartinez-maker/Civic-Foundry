# How the city would age

Schools, clinics and firms need time to plan for children who are not born yet and for workers who will retire. The Housing panel, under **Households & People**, now says how many people of working age, children and seniors would live here in 5, 10 and 20 years **if nobody moved in or out**, and how many children and seniors there would be for each 100 people of working age.

It is a calculation, not a promise. It starts with the people who live here now and takes each year as the game does: everyone gets a year older, some die, and some have children.

- **Deaths** follow from age and health. Each age group keeps the health that it has now, so a city with few clinics or bad air sees more deaths.
- **Births** follow from the households of today and their stress. In later years there are as many births for each person from 18 to 45 years old as there would be next year.
- **Left out:** people who come or leave, homes that are too small for another child, and couples who meet or separate.

A test lets a town of 8,000 live for five years without anybody moving. Children, workers and seniors end up within 8% of what the calculation said.

**Who owns it.** `Demography` (`engine/prism/city/src/demography.rs`) reads `Households` and uses the same chances of birth and death as `life.rs`. Nothing in the simulation reads it, and nothing is saved.

**Not there yet.** Inheritance: what the last of a household had still goes to relatives in other towns. Outlooks for districts, and for how many seats in schools the children will need.
