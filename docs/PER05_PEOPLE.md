# People and households

Everyone in the city is a person who lives in a household. Nobody is a fraction, and nobody stands for others.

**A person** has a number that is never used again, a tick of birth, the highest education they finished, health from 0 to 100, and what they do. They go to school until they are 18. Then they study, work for the city or for one firm, look for work or stay at home, and at 65 they retire. The game knows since when somebody works at a place or looks for work. Names follow from the number and the seed of the city, and are not saved.

**A household** has one to six people, its own savings and debts in whole cents, low, middle or high incomes, and a home that it rents or owns, or none. If it lost its home, the game knows which one, and whether it was evicted. Households do everything as a whole: they come, move, lose their home and leave together. All counts of people in panels, layers and rules are counted from the households.

## What happens to people

Each month, chances decide what happens to each person and household. They follow from the seed of the city, the number and the tick, so the same city always has the same future.

| What                               | How often                                                                                                                                                                |
| ---------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| A first child | 20% of couples a year, if the younger is at most 45 |
| A second or third child | 16% and 4% a year |
| A child of someone who lives alone | 2% a year, if they have none |
| Leaving home                       | 90% of grown children a year. They take a quarter of the savings along                                                                                                  |
| Moving together                    | 6% of singles a year look for a partner with a similar income, at most 15 years older or younger. Both keep their children, and put their savings and debts together     |
| Separating                         | 2% of couples a year. They share savings and debts                                                                                                                      |
| Dying                              | From 0.02% a year for children to 30% for the very old. Health that is 15 points worse than usual for the age doubles the risk. Nobody gets older than 109               |

- **School.** At 18, 35% of children finish more than basic school where nobody teaches well. Up to 90% do where all pupils have good schools. Some then study for four years and get a degree.
- **Health** moves toward what is usual for the age, by two points a month at most. People without a clinic, with bad air or without a home become less healthy.
- **Work.** One in ten of those who could work stays at home. Everyone else has one job at most, and keeps it until the firm needs fewer people, the person retires, or it can no longer be reached.
- **Births need room.** If a home is full, a couple elsewhere in the city gets the child.
- **Children who lose their parents** go to another household in the same building that also rents or also owns, or to relatives outside the city.

## Coming and going

New people come as whole households. How many come in a month follows from how attractive the city is, its free homes and its open jobs. If the next household is larger than what is left of a month, it comes later. The best homes go to those who lost theirs, then to those who wait the longest. If too few homes are left, or nobody wants to stay, those without a home leave first.

## Who owns what

| State                                                                                    | Owner                                                    |
| ---------------------------------------------------------------------------------------- | -------------------------------------------------------- |
| People and households, where they live, what they own and what they do                   | `Households` in `engine/prism/city/src/households.rs`    |
| What a person and a household are, and the chances                                       | `engine/prism/city/src/people.rs`                        |
| Births, deaths, school, moving together and apart, and newcomers                         | `engine/prism/city/src/life.rs`, as part of `Households` |
| Who moves to which home. Only totals of moves are its own                                | `Residents` in `engine/prism/city/src/residents.rs`      |
| Which firm hires whom. The economy finds the matches, and `City` writes them to `Households` | `engine/prism/city/src/economy/labor.rs`                 |

`Households` counts who lives where once after each change, and answers all questions from that. Changes of money do not need a new count.

## Existing cities

Cities from format 1 and from V9 to V34 had groups with fractions of households. `engine/prism/city/src/old_people.rs` turns them into people when they are opened:

- The city keeps its whole number of residents. Each building gets the whole number nearest to what it had, and what is left goes to the largest fractions.
- All savings and debts are kept to the cent, and shared among the households of the same group.
- Ages, schooling and health are drawn from the seed of the city, so a save always opens as the same people.
- Firms and the city keep the workers they had, and those without work wait as long as before.

After that, the city develops differently than it would have before, as whole households do not split. See [the save format](SAVE_FORMAT.md#people).

## Not there yet

- A household does not say who is whose partner. Two grown-ups less than 18 years apart count as a couple, also if they are brothers or sisters who lost their parents.
- Savings of a household end at 10 billion dollars.
- Trips to work do not go to the firm where a person works (TRN-08).
- The college trains numbers of workers, and does not note who learned what (EDU-02).
- Nobody inherits, so savings of the last person in a household leave the city (HOU-05).
- Parents without a childcare place stay home; see [Childcare](HOU04_CHILDCARE.md) (HOU-04).
