# Flu

About seven in ten winters bring the flu. It spares the first winter of a city. People know of it 120 ticks before, or 180 with a [laboratory](HLT06_EARLY_WARNING.md).

**How it spreads.** It starts in some homes, where one in ten falls ill. Every ten ticks, more people catch it:

| Where     | Who they meet               |
| --------- | --------------------------- |
| At home   | Those in the same building  |
| At work   | Workers from the whole city |
| At school | Pupils from the whole city  |
| Elsewhere | Everyone                    |

So homes with many workers and children are hit more. After winter, it spreads at 40% of the pace. Of the sick, 40% recover every ten ticks and are immune until summer. In the living starter town, about 10% of the residents are ill at the worst moment, and more than 40% catch it.

**What it does**

- **Healthcare.** Someone who is ill needs eleven times the usual care, so clinics fill up.
- **Work.** The sick do not work, but they are paid. Firms make and sell less if they have too few people left.

Nobody dies of it.

**Vaccinations.** Under **City → Flu → Vaccines**, the city can offer them each autumn and winter. Clinics and hospitals vaccinate 5% of the people they reach every ten ticks, up to 60% who are immune; the others do not want to. Where healthcare does not reach, nobody is vaccinated. Each dose costs $5, which the next settlement pays with the services. In the starter town that is about $600 a year, and hardly more than 1% are ill at once. Those who start in autumn are done before the flu comes. The city pays also in years without flu.

**Closing schools and keeping distance.** Under **City → Flu → Rules**, the city can choose what happens while 2% of the residents or more have the flu:

| Rule                        | What it stops                                          | What it costs                                                    |
| --------------------------- | ------------------------------------------------------ | ---------------------------------------------------------------- |
| Close schools               | 90% of what pupils catch at school                     | Pupils learn half as much; one worker stays at home for 4 pupils |
| Close schools, work at home | That, 60% of what spreads at work and 40% of elsewhere | The same for pupils; at least 15% of all work is not done        |

Once fewer are ill, all opens again. If schools are closed at the end of a month, that month counts half for [what pupils learn](EDU01_ATTENDANCE.md), and the city pays for no meals.

**Shops and parks.** Under **City → Flu → Shops and parks**, the city can let few people into shops and close playgrounds and courts, also while 2% of the residents or more have the flu. That stops half of what people catch elsewhere. Shops sell 25% less meanwhile, and parks are worth half to those who live near them. The rule works with the others or alone. Visitors, festivals and matches stay as they are.

**What players see.** The City panel tells when flu comes, how many are ill or immune, and how many workers and pupils are missing, and whether schools or firms are closed. Messages tell of it before and when many are ill. The layer **Services → Flu** shows how many are ill in each home, and the Inspector tells that for the one that is selected.

**Who owns it.** `Flu` in `engine/prism/city/src/flu.rs`. Its optional field `flu` is in [the save format](SAVE_FORMAT.md#flu-guests), too.

**Not there yet.** Shares belong to buildings: people who move do not take the flu with them. The game does not know which home works in which firm for this, so workplaces and schools are one for the whole city. There are no other epidemics, and single schools or firms cannot be closed.
