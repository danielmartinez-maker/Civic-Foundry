# Help with water bills

The city can ask households with low incomes for less. The panel **Budget → Help with water bills** has one choice for the whole city: they pay the full price, half of it or nothing. It counts for [water](UTL09_WATER_CHARGES.md) and for [sewage](UTL09_SEWAGE_CHARGES.md). New cities and older saves start with the full price, and go on exactly as before until a player changes it.

**Who pays less.** Every household of the lower income group, whether it rents or owns its home. Others and firms pay as much as before. The choice counts from the next reading on. A household whose income rises pays the full price from then on.

**What it costs.** Nobody pays the difference to the city, so water and sewage bring in less. In one run of the living starter town for 5,000 ticks, with the same price for water and sewage, they brought in each month:

| Price | Full price | Half the price | Nothing |
| ----- | ---------- | -------------- | ------- |
| $0.25 | $318       | $264           | $211    |
| $1.00 | $1,212     | $1,000         | $759    |

The households keep that money. They borrow less for their bills, or save it.

**With a board.** A [board for water prices](INS01_UTILITY_BOARD.md) looks at what water and sewage brought in. If that is less because of this help, it can raise the price for everyone, and households with low incomes then pay half of the higher price, or still nothing. The mayor still decides about the help.

**What players can read.** The panel says what households with low incomes pay each month, what they would pay otherwise, and what the city gives up. The Inspector says for each building how much less its bills are. Water that is free for somebody does not count as paid for.

**Who owns it.** `City` has the choice, a `SocialTariff` of `engine/prism/domain/src/social_tariff.rs`. `city/src/city/social_tariff.rs` changes it and asks `Households` to pay. `WaterCharges` and `SewageCharges` still own the prices and the money that the treasury has not got yet.

**Saves.** `socialTariff`, without a new format. See [the save format](SAVE_FORMAT.md#social-tariff).

**Not there yet.** How people see high prices does not depend on this help. Help that follows from the exact income or size of a household, and a country that pays a part, as for [rent](SOC05_RENT_ASSISTANCE.md).
