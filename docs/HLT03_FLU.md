# Flu

About seven in ten winters bring the flu. It spares the first winter of a city. People know of it 120 ticks before.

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

**What players see.** The City panel tells when flu comes, how many are ill or immune, and how many workers and pupils are missing. Messages tell of it before and when many are ill. The layer **Services → Flu** shows how many are ill in each home, and the Inspector tells that for the one that is selected.

**Who owns it.** `Flu` in `engine/prism/city/src/flu.rs`. See [the save format](SAVE_FORMAT.md) for the one optional field.

**Not there yet.** Shares belong to buildings: people who move do not take the flu with them. The game does not know which home works in which firm for this, so workplaces and schools are one for the whole city. There are no chronic illnesses and no other epidemics, and schools and firms cannot be closed.
