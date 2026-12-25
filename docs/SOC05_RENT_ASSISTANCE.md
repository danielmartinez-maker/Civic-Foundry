# Rent assistance

In the Housing panel, players can help renters with low incomes to pay their rent. A city starts without.

**Who gets it.** Households with low incomes that rent a home for more than $525 a month, which is a fair share (35%) of their income. Those who own their home, and people with middle and high incomes, get nothing.

**How much.** With half of the help, they get half of what their rent is above that, up to $200 a month. With all of it, they get all of that, up to $400. The landlord gets the same rent as before.

**What it costs.** The country pays nine tenths, and the city one tenth, with the bills of the month after. The money of the country is not modeled. If the city had to pay all of it, a town whose taxes bring $800 a month would pay about $13,000. The cost follows the rents and the people as they are now. It is a part of the costs of services.

**What it does.**

- Households keep more money, or borrow less.
- People with low incomes choose among homes by what they pay themselves. So they can move to better ones, and stay where they would have to leave otherwise.
- More homes count as affordable. That makes the city more attractive, and people who live there more content.
- Landlords raise rents when few homes are empty, as before. So in a crowded city, help does not replace new homes: rents can rise until many get the most there is, and still pay too much.

**If the city cannot pay.** In a month after one in which the city did not pay all its bills, nobody gets help. It goes on by itself when the city pays its bills again.

**What players see.** The Housing panel says how many households get help, how much, and what the city pays. Before players choose any, it says what all of the help would do. The Inspector shows the help for each building. The figures about burdens and budgets in the panel count what people pay themselves.

**Who owns it.** `RentAssistance` in `engine/prism/city/src/rent_assistance.rs` owns the choice and what the city still owes. `Market` works out what each home costs people of each income. See [the save format](SAVE_FORMAT.md).

**Not there yet.** Inequality measures, homes that the city builds, limits on rents, help for owners, and waiting lists.
