# Glossary

[← Wiki Home](Home.md)

**Assessment appeal**: a review of one privately taxable building’s recorded condition. An ordinary successful appeal lowers its assessed value for the next bill only. Severe surveyed damage may qualify for a fixed two- or three-bill term; Buildings owns the remaining count.

**Authoritative state** — simulation truth that must be persisted or deterministically reconstructed according to its domain contract.

**College partnership**: an existing college sharing funded research with staffed nearby firms of the promoted trade. It speeds up learning that trade without creating new jobs or a new bill.

**Battery** — stores spare power of wind parks and solar parks for calm and dark times.

**Hospital bed review**: the [estimate for the next intake](../INS02_HOSPITAL_BED_REVIEW.md) at one clinic or hospital, based on its staffed beds, scheduled releases and existing waiting groups.

**Derived state** — caches, indexes, rendering geometry, heatmaps, or other data computed from authoritative state and normally safe to rebuild.

**Compatibility facade** — API/read model that keeps older callers working while a newer system becomes authoritative.

**Progressive replacement** — Civic Foundry 2.0 strategy of replacing one authority domain at a time while preserving a playable baseline.

**SimulationKernel** — deterministic scheduling/orchestration infrastructure; not the normal owner of city-domain state.

**SimulationCore** — current public gameplay facade and compatibility boundary.

**WorldFoundation** — sole authority for physical geography, terrain, hydrology, and administrative geography.

**CadastralGraph** — canonical authority for legal parcels and parcel topology.

**Cadastre** — legal representation of parcels, boundaries, frontage/access, easements, ownership identity, and lineage.

**Parcel** — canonical legal land unit.

**Legacy lot** — compatibility addressing record derived from canonical cadastral state for older cell-based systems.

**Parcel lineage** — historical relationship recording how parcels were created, split, assembled, dedicated, or retired.

**Right-of-way** — land legally dedicated to a transportation/public corridor; dedication alone does not create road-network authority.

**Easement** — legal access/use constraint crossing or affecting parcel land.

**Municipal soil treatment**: a paid, bounded removal of the real sewage-dirt index on one vacant unsurveyed public tile. It is not a measurement of contaminant mass. [Treatment](../ENV04_SOIL_TREATMENT.md).

**Municipal utility corridor** — a whole vacant surveyed parcel reserved exclusively for future utilities, with development and land edits protected until administrative release. The legal reserve can be relocated atomically to another eligible parcel without moving physical infrastructure.

**Dimensional zoning** — zoning expressed through constraints such as allowed use, FAR, height, coverage, setbacks, and frontage.

**FAR** — floor-area ratio: allowable/realized floor area relative to parcel area.

**Buildable envelope** — physical/legal footprint or volume remaining after parcel geometry and zoning constraints are applied.

**BuildingV2** — canonical Urban Fabric building representation.

**Highest and best use (HBU)** — economic evaluation of the most valuable feasible legal development option for a site.

**Site assembly** — combining multiple parcels to enable a larger development opportunity.

**Grandfathered / nonconforming** — existing development preserved by legal/history rules even when it does not match current zoning.

**Generalized travel cost** — combined travel utility/cost including time, money, waiting, reliability, tolls, parking, and other relevant factors.

**OD flow** — origin-destination travel demand.

**Movement group** — intersection movements evaluated/controlled as a compatible group.

**Passenger weight** — weighted representation of multiple travelers while conserving total passenger demand.

**Cohort** — weighted group representing multiple similar agents. Residents are no longer counted like this; see Person.

**Explicit agent** — individually simulated entity used when identity, routing, sequence, or capacity materially changes outcomes.

**Economic ledger** — conservation-aware accounting of material value transfers.

**Causality trace** — structured explanation of how actual model inputs contributed to an outcome.

**Event journal** — ordered record of deterministic simulation events for diagnostics/replay infrastructure.

**Snapshot** — stable read model of simulation state for presentation, inspection, or replay diagnostics.

**Save migration** — versioned transformation preserving historical authoritative facts while initializing newly introduced state.

**Save V8** — World Foundation persistence envelope.

**Save V11** — Civic Institutions persistence envelope (`saveVersion: 11`, `gameVersion: 0.11.0-civic-institutions`): Save V10 plus `civicInstitutions` staff and condition per service facility.

**Save V21** — persistence envelope (`saveVersion: 21`, `gameVersion: 0.21.0-life-cycle`): Save V20 plus `householdLifeCycle`, the Phase 8 carried births and deaths and life-event totals.

**Save V22** — construction-ledger persistence envelope (`saveVersion: 22`, `gameVersion: 0.22.0-construction-ledger`): Save V21 plus each development finance project's posted draw and capitalized interest balances in integer cents. Whether it is still the head envelope is whatever `SAVE_FORMAT` in `engine/prism/domain/src/compat/city_save.rs` writes today.

**Save V23** — persistence envelope (`saveVersion: 23`, `gameVersion: 0.23.0-crash-responders`): Save V22 plus the explicit crash roadway target recorded on crash-response incidents and their jobs, so responders travel to the crash segment; older incidents carry no target and keep building-access dispatch.

**Save V24** — persistence envelope (`saveVersion: 24`, `gameVersion: 0.24.0-signal-timing`): Save V23 plus per-junction signal-timing overrides stored inside `transportation3R.intersections.signalTimings` (omitted entirely when no junction carries one); older saves use the default 80-tick timing at every junction and continue unchanged.

**Save V25** — persistence envelope (`saveVersion: 25`, `gameVersion: 0.25.0-curb-regulation`): Save V24 plus per-segment curb-regulation overrides stored inside `transportation3R.parking.curbRegulationOverrides` (omitted entirely when no segment carries one); older saves use each building's derived curb regulation at every segment and continue unchanged.

**Save V26** — persistence envelope (`saveVersion: 26`, `gameVersion: 0.26.0-water-supply`): Save V25 plus the top-level `waterSupply` field with each placed water facility's storage level (always emitted, empty when none is placed); older saves migrate with every water facility full and continue unchanged on a surplus city.

**Water supply** — the Phase 9.1 live-core integer water pass owned by `WaterSupplySystem`: each water facility produces its catalogue capacity per 10-tick pass into bounded storage (150 units), road-component zones deliver pro-rata by largest-remainder integer apportionment conserving exactly (excess over capacity spills), and per-building ratios ride `utilitySnapshot` as derived floats. The frozen V7 oracle keeps the legacy lumped model.

**Save V27** — persistence envelope (`saveVersion: 27`, `gameVersion: 0.27.0-wastewater`): Save V26 plus the top-level `wastewater` field with each placed water facility's pending-queue level (always emitted, empty when none is placed); older saves migrate with every queue empty and continue unchanged on a surplus city.

**Save format 2** — the current persistence envelope (`saveFormat: 2`): format 1 with `residents`, the persons and households, instead of five fields that counted groups.

**Save format 1** — the V34 city data without a V number, plus `savedWith`, the game version that wrote it.

**Save V28 to V34** — each adds one field to the version before it: V28 pavement wear, V29 resident civic staff, V30 crossing reservations, V31 terrain sculpting, V32 private-car left-turn bans, V33 unemployment duration, V34 isolated alternate power feeders.

**Reclaimed water**: treated effluent returned to a water plant’s existing tank for later supply. Reclamation never counts as a fresh withdrawal or adds to this pass’s deliveries. See [Water reuse](../UTL05_WATER_REUSE.md).

**Wastewater** — the Phase 9.2 live-core integer wastewater pass owned by `WastewaterSystem`: 80% of delivered water (`floor(delivered × 4/5)` per building) returns as inflow, is collected treatment-first into each water facility's bounded pending queue (150 units), treated at catalogue capacity and discharged, conserving exactly; inflow no facility can accept discharges untreated. Untreated discharge is a Phase 10 input only and changes no ratio in 9.2.

**Curb regulation** — the rule governing a street segment's curb spaces (free, metered, permit, no parking, time-limited or loading), owned by `ParkingAuthoritySystem`. By default it is derived per building (retail and non-low commercial metered, high residential permit-priced, industrial time-limited, other residential/commercial free); a player override replaces it for the spaces on that one segment only, priced through the existing metered/permit table, and clearing the override restores the derived regulation.

**Signal timing** — a junction's cycle length, its four phase durations (horizontal/vertical through and left) and its phase offset, all in integer ticks and owned by `IntersectionControlSystem`. The default timing (80 ticks, splits 30/10/30/10, offset 0) reproduces the original fixed cycle; the current phase is derived from the tick and the effective timing, never stored.

**Roadway target** — the crash id, segment id, anchor node and lane ids recorded on a crash-response incident and its job when the response is created. Dispatch reads it directly instead of inferring which crash an incident belongs to, so it survives save/load and the crash record being pruned after the call.

**Save V20** — Save V19 plus `households`, the Phase 8 weighted household cohorts with their savings and debt.

**Household cohort** — in saves up to format 1, a weight of identical households sharing a home building, income band, tenure and household type. Opening such a save makes persons of them.

**Household** — one to six people who live together, with one home or none, their own savings and debts, and an income group. They come, move and leave as a whole.

**Personhood** — that every resident is one persistent person with a number that is never used again. See [People and households](../PER05_PEOPLE.md).

**Person** — one resident: tick of birth, education, health, and what they do, in one household. `Households` owns them; names follow from the number.

**Save V19** — Save V18 plus `redevelopmentSafeguards`, the 7R displacement checks, relocation aid and buyouts.

**Save V18** — Save V17 plus `planning`, the 7R planning applications, permits and approvals.

**Save V17** — Save V16 plus `developmentFinance`, the 7R project pro formas, construction lenders and contractor crews.

**Save V16** — Save V15 plus `mortgages`, the 7R household mortgage book.

**Save V15** — Save V14 plus `propertyMarkets`, the 7R listings, comparable sales and price index.

**Save V14** — Save V13 plus `realEstate`, the 7R owner registry and property ledger.

**Municipal rental covenant**: A building-specific time-limited municipal gross rent ceiling; it expires after the selected number of bills and does not survive demolition. It creates no private agreement or new subsidy. [Rental covenants](../REA05_RENTAL_COVENANTS.md).

**Factory equipment**: Temporary production tooling paid from a manufacturer’s cash, with one base-payroll settlement left in reserve. It does not replace the reusable equipment stock. Starts at +25% rated output and wears over 20 productive shifts. [Factory equipment](../ECO02_FIRM_EQUIPMENT.md).

**Save V13** — Economy 2.0 envelope (`saveVersion: 13`, `gameVersion: 0.13.0-economy`): Save V12 plus `firmAccounts`, the 6R firm accounts and economic ledger.

**Save V12** — Mobility & Transit envelope (`saveVersion: 12`, `gameVersion: 0.12.0-mobility-transit`): Save V11 plus `transitFleet` depots, vehicle units and timetabled runs.

**Traveler segment** — a weighted slice of a trip's travelers (5R) with its own income band, car access and mobility needs; each segment picks its own mode, and their weights always add back to the trip.

**Terminal boarding capacity**: How many people in a stop’s current directional queues could board with doors already open and the physical stop’s one-tick boarding budget. See [Terminal boarding capacity](../MOB08_TERMINAL_CAPACITY.md).

**Transit depot** — a bus depot or rail yard (5R) that stores a line's owned vehicle units and maintains them in bays; without one, a contract operator lends a few units at a cost premium.

**Civic institution** — a service facility run as an operating institution (4R): its output depends on hired staff, building condition and fleet condition, not just funding.

**Save V10** — Transportation 3R persistence envelope (`saveVersion: 10`, `gameVersion: 0.10.0-transportation-3r`): Save V9 plus `transportation3R` intersection, routing, incident and parking state.

**Save V9** — Urban Fabric persistence envelope (`saveVersion: 9`, `gameVersion: 0.9.0-urban-fabric`).

**GpuWorldRenderer** — the renderer of the retired TypeScript game. `game/src/scene` and `web` draw the map now.

**IsometricCamera** — projection/input contract for world/canvas conversion, pan, zoom, rotation, and picking.

**Prism Engine** — the game in Rust, in `engine/prism/`. The C++ mirror only re-encodes and hashes snapshots.

**Implemented** — accepted current behavior backed by code and verification.

**Transitional** — current playable/compatibility behavior awaiting an accepted replacement.

**Target** — approved future direction, not current runtime capability.

**Determinism** — identical authoritative inputs, seed, and ordered commands produce identical authoritative outcomes.

**Parity gate** — acceptance check demonstrating that a replacement preserves required behavior before old authority is retired.

**Invariant** — condition that must always remain true, such as valid parcel references, conserved money, or occupancy within capacity.

**Spatial index** — derived structure accelerating location-based queries.

**Tiered fidelity** — mixing explicit agents, weighted cohorts, and aggregates at different scales to preserve causality while maintaining performance.

**Scenario** — authored starting condition and objective set executed within deterministic simulation rules.

**Replay** — reconstruction of simulation evolution using deterministic initial state and ordered inputs.

**Roundabout** — an intersection where vehicles from all streets enter at once and let those who go around pass. See [Roundabouts](../TRN03_ROUNDABOUTS.md).

**Earthworks** - paid terrain cut or fill, measured in cubic meters. Leveling uses the selected tile height; imported fill and hauled spoil are included in the quote.

**Buildability permission** - authored permission retained separately from derived slope and permanent-water exclusions. Earthworks can recover a slope exclusion but cannot grant an authored prohibition.

**In-place upper stratum** - material volume above the lesser soil/bedrock depth in a physical tile. It is not a proven recoverable reserve or extraction permission.

**Contributing area** - physical area whose D8 drainage passes through a selected tile. Basin area includes every tile draining to the common outlet.

## Municipal operating credit

**Breakdown** — the failure of a worn power station or water plant, which gives nothing until a crew has repaired it.

**Municipal operating credit** measures whether the city paid its latest operating bill and its lenders, covered both with recurring income and retained cash for another round.

**Overhaul** — making a power station or water plant as good as new for money, before it breaks down or between two breakdowns.

**Approval** — the share of adults who are satisfied enough with what they care about to approve of how the city is run.

**Cooling center** — a school, fire station or police station that takes in people who live nearby during a heat wave.

**Council limit** — what the council imposes when the mayor loses an election: no tax rates above those of that day and no new bonds, until the next election.

**Council bond motion** — one binding vote by nine elected delegates after a lost election; a yes majority may lift the borrowing prohibition for that term, without issuing a bond.

**Election campaign** — what the mayor can pay for in the six months before an election: one topic counts twice when people vote.

**Referendum** — a vote that the mayor calls after a lost election. A yes allows higher taxes or new bonds until the next election, although the council forbids them.

**Written continuance** — a single paid administrative extension of the response deadline for an existing unanswered firm appeal. It never extends a promise.

**City news** — the list of all problems a city has now, and of those that are over.

**Difficulty** — how much money a new city has and how often trouble comes to it: easy, normal or hard. In the sandbox, money does not run out and there is no such trouble.

**Drought** — months in which it hardly rains, so that lakes, rivers, streams and wells yield less water.

**Flu** — an illness of some winters that spreads between homes, workplaces and schools.

**Goal** — something for the city to reach, such as a year with a balanced budget. It stays reached.

**Heat risk** — how much those who live in a building suffer in a heat wave, from 0% to 100%. It is higher for people of 65 or older, without power for cooling, and where little is green.

**Heat wave** — a spell in summer that is 5 to 9 °C hotter than usual.

**Main concern** — what costs a group of residents the most satisfaction, by how much they care about it and how poor it is.

**Storm** — strong wind for 20 to 30 ticks in some autumns and winters, which breaks what is worn and throws trees onto streets.

**Social mobility** — households that move to a higher or lower income group.

**Stress** — what weighs on a household, such as little money, debts and noise. From some level on, all households with it count as under stress.

**Storm crews** — crews that stand by in storms for money, so that streets are cleared and repairs are done sooner.

**Profit tax** — a share of the profits of firms that the city takes every five months.

**Subsidy** — a part of the wages of firms that the city pays.

**Tax on emissions** — money that factories pay for the dirt they put into the air.

**Change of course** — a rule of the city that is again what it was less than a year before. It costs the mayor votes.

**Pension claim** — money that the city owes to those who worked for it. A pension fund is money that it set aside for that.

**Name of a district** — what people say about it, from bad to excellent. It follows slowly how life there is.

**Cluster** — factories or warehouses of one trade that are near each other. They make more than they would alone.

**Specialty** — a trade that a city knows well, as many people have worked in it for years.

**Trust of firms** — what founders think of the mayor, from the answers to petitions of firms in the last year.

**Counselors** — people in clinics whom the city pays to help households under stress.

**Chronicle** — what the city wrote down about its past: sizes, votes, disasters, first buildings and the end of each year.

**Hearing** — a meeting at which the city asks neighbors before others build. Projects wait longer for it, and people march later.

**Knowledge** — what researchers at the college found out, from 0 to 1. It grows and fades slowly, and factories make more with it.

**Clinical research review** — one paid, anonymous review of occupied staffed hospital beds per municipal month that earns a small share of the existing academic research target gap. No clinical outcome or capacity change.

**Research patent** — a paid public disclosure of an earned milestone. Its legal term lasts twenty simulated years; its published knowledge floor endures.

**Winter market** — a market that the city holds each winter, so that more visitors want to come in the quiet months.

**Traditions** — what clubs, choirs and theater groups build in a district over the years if the city gives them money.

**Credit rating** — how far lenders trust the city to pay its bills, from AAA to C. It changes the rate of new bonds and how much the city can owe.

**Laboratory** — looks for the flu in sewage and clinics, so that people know of it earlier.

**Advertising** — tells people outside what the city is known for, so that more of them visit it.

**Bargaining** — asking the region once to change the offer of a grant: more money for more, or more time for less.

**Crowds** — more guests than 10 for 100 residents, which those who live near hotels mind.

**Deadline** — the promise of the city to decide about a permit in half of the time.

**Skilled newcomers** — people with a trade or a degree who move to the city because it helps them.

**Apprentice** — somebody without skills who learns a trade in a firm, which the city pays for that.

**Ground water** — water below the city that deep wells pump and rain brings back.

**Toll that follows traffic** — a toll that is lower on quiet streets and higher on busy ones.

**Help with water bills** — a lower price of water and sewage for households with low incomes.

**Step-free** — a way that people can use without steps, because of ramps, lifts and low curbs.

**Building code** — what the city asks of new buildings, for example that they withstand floods and earthquakes better.

**Group of neighbors** — a club or other group whose members help each other, so that money and debts weigh less on them.

**Catch-up lessons**: extra teaching for enrolled pupils who missed school. It can improve graduation without changing recorded attendance.

**School bus** — a bus of the city that halves the time pupils need to get to school.

**Family doctor** — a doctor who treats many patients of a neighborhood, so that these do not need a clinic.

**Promise** — what the mayor says before an election will become better by the next one.

**Trees along streets** — trees that the city plants, which clean the air and give shade once they are big.

**Slump** — some months in which people in the region buy less from the city.

**Reserve fund** — money that the city sets aside, which pays bills that it could not pay otherwise.

**Medicines** — what people with a long-term illness need for years, and what the city can pay for.

**Opening hours** — until when shops and bars may be open, which brings visitors, noise and crime.

**Shortage** — some months in which one kind of goods from the region costs more.

**Warming** — how much warmer the region is than in the first year of the city.

**Neighbors** — towns nearby whose taxes people and firms compare with those of the city.

**Utility board** — experts who set the prices of water and sewage instead of the mayor.

**Tuition fee** — what a student at the college pays each month.

**Family allowance** — money that families get each month for each child.

**Park lights** — lamps in all parks, which make homes nearby safer at night.

**Flood insurance** — a monthly premium of the city, for which insurers repair buildings after floods.

**Rebuilding** — repairs by the city of what a flood or an earthquake damaged and nobody insured. Rebuilt buildings can be stronger, so that the next disaster takes less from them.

**Shelter** — a building with beds for people who lost their home. They stay in the city while they have a bed, and move into the next home that they can have.

**City homes** — homes that the city builds, owns and lets to people with low incomes. Those without a home come first.

**Rent assistance** — money for renters with low incomes, for a part of what their rent is above a fair share of their income.

**Rent limit** — how much private owners may raise the rent of a home in a year.

**Minimum wage** — how much more firms have to pay people with low incomes than they would by themselves.

**Long-term illness** — an illness that stays, such as asthma or diabetes. A doctor nearby keeps it under control.

**Sentence** — what follows for somebody whom the police caught: a warning, prison, or work and training.

**Attendance** — the share of all pupils who are at school on a usual day.

**Heritage** — old buildings that the city protects, so that nobody replaces them.

**Opponent** — somebody who stands against the mayor in the next election and calls for what the city is worst at.

**Financial emergency** — a city that could not pay all its bills for 3 months in a row.

**Compensation** — what the city pays the owner and those inside when it tears down a private building.

**Public books** — papers of the city that everyone can read, so that reporters find fewer secrets.

**Poor household** — one that has too little left for its other needs after it paid for its home.

**Gap** — how unequal incomes or savings are, from 0 if all households have the same to 1 if one has everything. Also called the Gini coefficient.

**Behind with the rent** — said of households that rent and owe money. Owners can evict them if the city allows it.

**Flood** — weeks in some springs in which rivers and lakes rise and low ground beside them goes under water.

**Flood barriers** — barriers that crews put up in floods for money. They hold back a meter of water.

**Dirty air** — what factories, gas stations, traffic and waste put into the air, as a number from 0 to 100. From 40 on the air is bad. It stays until it falls, rain washes it out, trees take it or the wind carries it off the map.

**Earthquake** — shaking of the ground that nobody knows of before. It damages buildings, the more the softer the ground is.

**People hurt** — those who need an ambulance because of an earthquake, a storm or a flood. Fires after an earthquake count apart.

**Order** — what an owner gets from inspectors whose building is run down: repair it in two months, or pay a fine.

**Distrust** — the share of voters who are against the mayor because of scandals in city hall. It fades with time, and sooner if the city pays auditors.

**Safer building** — a building that crews made stronger. Floods and earthquakes take half as much from it.

**Energy source** — what a power station runs on: gas, wind or sun.

**Carbon footprint** — the tonnes of carbon dioxide that power stations and vehicles emitted last month.

**Clean power** — power without emissions. The city pays more for it, and the more the larger its share is.

**Climate agreement** — a deal with the region. It pays the city for emissions below 1.5 tonnes for each resident in a month, and the city pays for those above.

**Water charges** — what residents and firms pay for the water that their meter shows: a price that the player sets for the whole city, times each reading, times the share of the building that is in use.

**Sewage charges** — what residents and firms pay for the sewage that plants collect from their building: a price that the player sets for the whole city, times each collected reading, times the share of the building that is in use.

**Price for firms** — what firms pay for water or sewage compared to homes: half, the same or twice as much.

**Worth of a park** — how much a park adds for each resident who can walk to it along streets: less when it is crowded or the city does not pay its bills.

**Debt service** — what the city pays its lenders in a month: interest and a part of the debt.

**Save slot** — one of five places in the menu that keep a city. The autosave has a sixth, which only the game itself writes to.

**City file** — a city that a player downloaded. It holds a usual save, packed, and opens in any browser with the game.

**Preview of an edit** — the note beside the pointer that says what a tool would do and cost, found by trying it on a copy of the city.

**Kind of sound** — traffic, building sites, people or weather. Each has a volume of its own, below that of the game.

**City sounds** — what the part of the city on the screen sounds like, with six voices: traffic, trams, building sites, people, rain and wind.

**Clear map colors** — colors of map layers from orange to blue, with stripes where it is worst, for people who cannot tell red from green.

**Undo** — taking the whole city back to just before the last edit on the map or choice in a panel, with the time that has passed since.

**Redo** — bringing the city back to how it was when the last edit or choice was undone.

**Visitor** — someone from outside the city who stays in a hotel for some time and leaves again. Not a resident.

**Sight** — a reason to visit the city. An open shop is one, a park is three, and every 100 residents are one.

**Room tax** — what the city gets for each guest of a hotel, with the monthly settlement.

**Festival** — an event in a park on a date and for a ticket price that the mayor chooses. Residents and guests of hotels travel there.

**Match** — a game that the club of the city plays in its stadium every four months. Those who watch buy a ticket.

**Form** — how well the club did in its last five matches. The better it is, the more people come to the next one.

**College** — a place where workers learn what better jobs need, a trade or a degree. They travel there every two months.

**Graduate** — a worker who learned at the college. Graduates count as workers with the next higher skill, and firms that lack staff get more done with them.

**Library** — a place where residents read. Those who live nearby go to the nearest one every two months, and homes are better to live in the more of them find a way and a place.

**Petition** — what residents of a service district ask of the mayor, with their signatures. They remember until the next election whether a promise was kept.

**Protest** — residents of a service district who march against the mayor and close a street. They remember until the next election how the mayor answered.

**Grant application** — a request for a named project. If eligible, the region offers terms. Applying does not pay an advance.

**Grant** — money from the region for something the city lacks. Half comes when the mayor accepts, half when the city has done it. If it is late, it pays the first half back.

**Marked cell** — the cell that players without a mouse chose with Shift and the arrow keys. Enter uses the tool there.

**Market Street charter:** A fictional bus restoration challenge. A qualifying line must finish passenger trips, not simply board people. See [Market Street, 1954](../MOD02_MARKET_STREET.md).

**Open mayoral seat:** under the optional two-term charter the incumbent sits out. Residents choose a continuity candidate or a challenger; either result starts a new first term.

**Site change order:** local approval to strengthen one damaged building as its municipal repairs finish. The city pays for the completed addition up to the approved ceiling. [Rules](../BLD04_SITE_CHANGE_ORDERS.md).

**Receiving window:** The part of a 50-tick cycle when firms accept freight. Early is ticks 0–24, late is 25–49, and unrestricted is the default. This controls unloading at firms, not dispatch or gateway exports.

**Domestic price lock:** An optional freight policy that locks the current existing local commodity price index on new firm-to-firm loads at departure, rather than using the index at delivery. Returned loads quote anew; gateway freight and old loads keep their existing terms.

**Criminal hearing bench:** One judge hears four weighted people per month. Waiting referrals keep their original prison or training disposition.

**Station interior access**: A metro station's modeled connection between the street entrance and the platform. Assessed stations need an operating lift for new step-free trip plans to board or get off; street slopes are checked separately. See [Station interior access](../MOB09_STATION_INTERIOR.md).


**Integrated transfer fare**: An optional citywide discount on the next leg's posted fare when boarding within 30 ticks of a successfully completed ride. See [Integrated fare policy](../MOB10_INTEGRATED_FARES.md).

**Timed metro connection**: An optional receiving-line limit that allows a metro train to extend its ordinary open-door wait for actual transferring riders already in a compatible inbound metro tunnel. The limit is extra ticks per arrival, not a guaranteed connection. See [Timed metro connections](../MOB06_TIMED_METRO_CONNECTIONS.md).
**Loading overflow**: The existing freight last-edge patience boundary when designated loading bays remain full. The optional return-and-retry policy releases the freight slot, returns real cargo through the existing cancellation path and keeps the original order waiting instead of unloading on the street. See [Last-mile loading overflow](../LOG04_LOADING_OVERFLOW.md).
