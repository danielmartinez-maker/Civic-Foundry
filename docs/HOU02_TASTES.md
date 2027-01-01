# What people of an age look for in a home

Everyone wants a home that costs little, is in a good place and that they can rent or own as they like. On top of that, some want one thing more than others do:

| Who                                               | What they look for                                    |
| ------------------------------------------------- | ----------------------------------------------------- |
| Families and parents who live alone with children | Schools that reach the home, and parks nearby         |
| Old people                                        | Medical help that reaches the home, and quiet streets |
| Young people who live alone                       | Good ways to jobs                                     |
| Everyone else                                     | Nothing more                                          |

**How much it counts.** People rate homes from 0 to 1. Having all of what they look for adds 0.1, and having none of it takes 0.1 away. People who move by choice only do so for a home that is better by 0.1. Of this, 70% is for schools or medical help and 30% for parks or quiet. So a family leaves a home without a school for one that costs as much and has a school, but not for one that costs far more.

**When it matters.** For newcomers, people who lost their home, and those who move by choice or because a home costs too much. If more people have to leave than stay, those go first who like their homes the least. Who is in which group follows from the ages in the household, so parents stop looking for schools when their children are grown up.

**What players can do with it.** A new school brings families to the streets that it reaches, and a clinic brings old people. A new park nearby helps to keep families, and a busy street drives old people away. The Inspector says for each residential building who finds what they look for and who does not, for example "As a home: good for families (good schools and parks) · bad for old people (poor medical help and quiet)".

**Who owns it.** `Taste` in `engine/prism/city/src/homes.rs` says who looks for what, and `Offer::score` rates homes. `Residents` decides who moves. How well schools and clinics reach a home comes from the coverage of services, what parks are worth from `ParkAccess`, and quiet from the noise of traffic around the home.

**Saves.** Homes in `homePrices` have `schools`, `clinics`, `parks` and `quiet`, as they were when homes were priced last. Without `schools` or `clinics`, that wish counts as average until the next month. Without `parks` or `quiet`, only the other part counts. See [the save format](SAVE_FORMAT.md).

**Not there yet.** Rents do not follow from who wants a home. The size of homes counts the same for all. The numbers are first guesses.
