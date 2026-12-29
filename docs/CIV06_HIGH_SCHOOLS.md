# High schools

## What changes for players

- **High school** is a new building ($32,000, key `[`) with seats for 192 children from 14 to 17 years.
- **Elementary schools** teach children from 6 to 13. Before, everyone up to 17 went there, babies too, so elementary schools need fewer seats than before.
- More children finish school where they get a seat at a high school nearby. That decides who can go to college or do skilled work later.
- The City panel says how many are old enough and how many have a seat.

## Rules

- Seats are given as at all schools: the shortest ways first, until none are left. See [Services that run out](CIV06_SHARED_CAPACITY.md).
- When somebody turns 18, the chance to finish school follows how well elementary schools teach and who is there, as before, and now also the high school that children of their home get to. Without a seat, they learn 70% as much, at home or in other towns.
- Children travel to their high school in the morning like others do to elementary school. School buses shorten both ways. Free meals and attendance still count only elementary pupils.
- The quality of a neighborhood counts elementary schools only.

A city without a high school goes on as before: its children learn at 70%, but its elementary schools have more room for each child.

## Saves

`high_school` is a new type of facility in `services.facilities`. The format stays 2. Older versions of the game do not know the type and refuse such a save. Who has a seat is worked out again and not saved.

## Where it is

`City::high_schools` in `engine/prism/city/src/city.rs` assigns seats, and `Households::teenagers` counts who needs one. The building looks like a college, as it has no picture of its own yet.
