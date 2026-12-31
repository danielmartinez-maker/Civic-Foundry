# Carbon policies

The panel **City → Carbon footprint** shows what the city emits, and what the mayor can do about it.

**What is measured.** Once a month, with the settlement:

- **Power stations** emit 0.5 tonnes for each unit of power that homes, shops and industry get in a month. Hot weather needs more power, so it adds emissions.
- **Driving** emits 0.02 tonnes for each vehicle and tick on the road. Cars count by the travelers they stand for, and buses, trucks and vehicles of services by the room they take. Those who stand in a jam count too, so jams add emissions. Trams, the metro, bicycles and people on foot emit nothing.

The panel says how much comes from each, and how much that is for each resident.

**Clean power.** The city can buy a quarter, half, three quarters or all of its power as clean power, which emits nothing. All of it costs $5 more for each unit. A part costs less than its share, as the cheapest sources come first: half costs a quarter of that. It counts as an operating cost of utilities.

The city can also make clean power itself, with [wind and solar parks](ENV06_WIND_SUN.md).

**Climate agreement.** A city with 100 residents or more can join, and stays for 12 months at least. The region allows 1.5 tonnes for each resident in a month. It pays $5 for each tonne below, and the city pays $5 for each tonne above. Before joining, the panel says what the last month would have brought. A lot of clean power costs more than the agreement pays for it, so better streets and transit matter too.

**Who owns it.** `Carbon` in `engine/prism/city/src/carbon.rs` owns the count, the policies and the rules. It reads power from the last supply and traffic from the streets, and changes neither.

**Existing cities.** Both policies are off at first. Then a city develops as it did before.

**Saves.** An optional field, without a new format. See [the save format](SAVE_FORMAT.md#carbon).

**Not there yet.** Emissions of heating, factories and waste, the power that trams use, air quality, effects on the climate, and taxes on emissions of firms. Lenders do not count what the region pays as income.

The clean-power policy percentage applies only to the supplied power not already provided by municipal wind or solar. The carbon panel distinguishes that purchase from the total clean fraction and reports no supply or no necessary supplement separately.
