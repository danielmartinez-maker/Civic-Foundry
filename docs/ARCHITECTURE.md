# Architecture

Civic Foundry is one deterministic simulation of a city, and a page that shows it. This document says which program runs, how a tick goes, and which module owns which state. With it you should be able to say where a rule lives before you open the code.

- [Prism in Rust](PRISM_RUST.md) says how the crates are tested and which rules hold for Rust code.
- [Simulation](SIMULATION.md) tells how the parts of a city work on each other.
- [Save format](SAVE_FORMAT.md) says what is saved.
- [ADRs](adr/README.md) say why it is built this way.

Paths below start in `engine/prism/`. How the old TypeScript game was built is in `git show 446e7270:docs/ARCHITECTURE.md`.

Quicksave backups read persistent browser slots through `web/src/storage.rs` and use the existing file handoff. They never call the simulation or a storage write; see [Saves as files](GAM01_SAVE_FILES.md).

`City::pump` commits water delivery and sewage treatment together. [Water reuse](UTL05_WATER_REUSE.md) moves a bounded share of treated effluent into the same plant’s existing tank, after that pass’s deliveries. The mayor’s switch is a journaled city edit; Budget and Inspector read measurements rather than running the simulation.

## What runs

```text
Electron host for Windows, or a browser
  → page in WebAssembly        web      buttons, keys, storage, WebGL 2, and WebGPU for 3D
    → what players see         game     tools, texts of panels, what the map shows
      → simulation             city     one city: its tick and the edits of players
        → ground and water     world
          → saves, shared types, mathematics  domain
```

Each crate may use those below it, never one above. `view` and `models` draw the 3D view for `web`, and `art` makes models for Blender.

- **`city` decides everything that happens.** `game` and `web` read a `City` and pass on what players do. They have no rules or prices of their own.
- **Electron only hosts the page.** It loads local files, without Node in the page, and refuses to open other sites. No state of a city gets to its main process. See [ADR 0002](adr/0002-desktop-gpu-runtime.md).
- The desktop main process builds the failure dialog from build metadata and known renderer exit categories. It writes the preview to the clipboard only on request. No page bridge, network request or saved state is involved.
- **Ticks run on a second thread** where the browser shares memory, and on the page otherwise. The thread gets a copy of the city, and the page takes over the result unless an edit came first. Edits always run on the page. `game/src/pace.rs` decides when ticks are due, and `web/src/ticks.rs` knows the thread. Up to seven more Web Workers do parts of its ticks (`web/src/crew.rs`), if there are processors for them. See [ADR 0007](adr/0007-background-ticks.md).
- **The C++ in `cpp/` is not a part of the game.**

## How a city changes

There are only two ways, and both are lists that you can read.

1. **A tick.** `City::step` goes through `City::SYSTEMS` in `city/src/city/tick.rs` from top to bottom. A system has a name, a time (every tick, round, month, middle of a month or land market) and one call. Systems read what those above them wrote, so the order is a rule of the game.
2. **An edit.** All that players can change is in `edits!` in `city/src/city/edits.rs`. That list makes the public methods, notes each edit that was not refused in the `Journal`, and can make it again. An edit that is refused changes nothing: it checks everything first, or works on a copy.

The seed, the edits and their ticks are therefore all that is needed to play a city again. See [Recordings](KRN06_RECORDINGS.md) and [ADR 0009](adr/0009-journal-and-systems.md).

## One owner for each piece of state

The First city guide owns its presentation language. Each lesson has one action ID shared by both translations. Changing languages redraws the same lesson without issuing a command to the city or changing which tool is active.

`City` in `city/src/city.rs` has a field for each owner. These rules hold for all of them:

- **Only the owner changes its state.** Others call its methods. Two owners never keep the same fact.
- **`City` connects owners.** An owner does not know the others. The files in `city/src/city/` read from some and tell others. So a rule about parks is in `parks.rs`, and what parks do to prices is in the file of `City` that asks for prices.
- **What can be worked out is not kept.** Stress, public opinion, noise, poverty and the weather have no owner. If working something out takes long, a cache may keep it, which is never saved and never decides anything.
- **Optional factory tooling wears in the existing economy work shift.** Firm state owns the remaining productive shifts; it is separate from reusable base equipment owned by each account. The economy checks purchase terms against the firm and posts firm cash to the regional account through the existing ledger, with no treasury money or new tick stage. SectorBooks records the same purchase once as spent cash without changing base-plant stock. A factory without inputs, services, staff, or output room makes nothing and consumes no equipment life.
- **Municipal rental covenants are rent limits.** The existing RentLimit owns them by stable building identity. Its single effective ceiling feeds Market, existing tenant aid and both property and household books; it expires on the ordinary reappraisal following the last covered bill. Removal of a building retires its covenant; a replacement cannot inherit it.
- **Money moves by posting.** `Treasury` has the money of the city, `accounts.rs` that of firms, the property `Ledger` that of owners and lenders, and `Books` that of households. Whoever pays says who gets it.
- **Buildings have an identity** that is never used again: `BuildingId`, from the `Store` in `city/src/kernel/`. A map cell is a place and not a building. Other things have numbers that their owners never give out twice, with a type for each kind, such as `StopNumber` in `city/src/economy/names.rs`. See [ADR 0008](adr/0008-kernel-authority.md) and [Entity counters](KRN01_ENTITY_COUNTERS.md).
- **Columns of entities** are in `city/src/ecs/` ([ADR 0010](adr/0010-entity-component-system.md)). A `Column` shares blocks between copies of a city and notes what changed, and a `Kept` list reads only what changed. Kinds that already have numbers of their own, which are never used again, are `Numbered`: `Households` and the firms of `Economy` (`economy/directory.rs`) are. Who lives in which building, and what follows from that, is counted by `residences.rs`, again only for buildings where something changed, and never decides anything. Buildings that stand are in a column, in the order of their identifiers, and are found by cell without a search. The other owners of today stay as they are. Service calls, emergencies (`records.rs`) and the payments of the treasury are kept in columns by their owners, so that copies of a city share them.
- **Small systems of one shape are features.** What a player turns on or off, what remembers a little and has a monthly bill is a `Feature` (`city/src/features.rs`): what saves have, what must hold, what it reads and what a month does are declared together. The list in `city/src/city/features.rs` loads, bills and checks all of them, in one order. [How to add a system](NEW_SYSTEMS.md) has the steps for each kind of system.
- **Work on several cores.** `City` has `cores`, the `Workers` of `city/src/ecs/workers.rs`, which are not saved. A system may cut work that only reads the city into parts: `each` for a list, `map` for numbered parts, `both` for two things, and `edit_blocks` for a column of which each entry changes on its own. Results come back in the order of the parts, so a city is the same with any number of workers. A part must not depend on another. Numbers that are added up over parts must be whole; fractions are added in the usual order afterwards. Whoever searches for ways gives each worker a `Board` of its own.
- **What copies cost.** Each tick runs on a copy of the city, so everything that is copied whole costs time in every tick. What stays the same in most ticks is `Shared` (roads, zones, supply, the home market, the property market): copies share it until one asks to change it. Ask only when something changes, because asking copies all of it; `tick_copies_share_the_map_until_a_road_edit` checks this. Large maps of which a few entries change in a tick are a `Lookup` (cars that park, waste, orders, credits of turns, names of calls), which copies only the small part with the entry. A `Lookup` has no order, as a `HashMap` has none.

## Where things are

If a name below is not enough, its file starts with a sentence about what it does.

### Land and buildings

| What                                                        | Owner                                                                                                                                                                                            | More                                                                                                                                                            |
| ----------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | --------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Ground, rivers, drainage, design storms                     | `World` in `world/src/world.rs`                                                                                                                                                                  | [Terrain](WLD01_TERRAIN_SCULPTING.md), [geology](WLD02_GEOLOGY_WATERSHEDS.md), [detention preview](UTL01_STORMWATER_DETENTION.md)                               |
| Parcels, easements and their history                        | `CadastralGraph` in `domain/src/cadastre/graph.rs`                                                                                                                                               | [Surveys](URB01_LINEAR_RESURVEY.md); the read-only [two-lot survey](URB03_SUBDIVISION_SURVEY.md) uses land, district and road records on demand.                |
| Which cell belongs to which parcel                          | `Plots`, worked out from the parcels                                                                                                                                                             |                                                                                                                                                                 |
| What cells are zoned for                                    | `Zones` in `city/src/zones.rs`; what that allows is in `city/src/zoning_rules.rs`                                                                                                                | [Apartments](URB06_APARTMENTS.md)                                                                                                                               |
| Areas that players draw, and their rules                    | `Areas` in `city/src/areas.rs`                                                                                                                                                                   | [Policy areas](GAM02_POLICY_AREAS.md), [school districts](EDU01_SCHOOL_DISTRICTS.md)                                                                            |
| Buildings, their identity, wear and state                   | `Buildings` in `city/src/buildings.rs`; rules in `city/src/wear.rs`                                                                                                                              | [Abandoned](URB06_ABANDONED.md)                                                                                                                                 |
| Construction openings desk                                  | Read-only: `Buildings::on_lots` is authoritative on opening status and date. `City::works_at` supplies a linked financing award, never a replacement opening date.                               | [Construction openings](BLD05_CONSTRUCTION_OPENINGS.md)                                                                                                         |
| Contractor dispatch and crew releases                       | Read-only projection from `ConstructionLoans` reservations. The auction supplies the bid project; finance uses its same crew demand calculation. Crew releases do not change physical occupancy. | [Crew dispatch](BLD01_CREW_DISPATCH.md)                                                                                                                         |
| Which buildings, goods, trades and sectors there are        | `Definitions` in `city/src/definitions.rs`                                                                                                                                                       | [Mods](MOD07_MODS.md)                                                                                                                                           |
| What facilities, streets and vehicles cost and can do       | `Numbers` in `city/src/numbers.rs`                                                                                                                                                               | [Mods](MOD07_MODS.md)                                                                                                                                           |
| Who may build what, and developers' money                   | `Developers` in `city/src/developers.rs`                                                                                                                                                         | [Competition](REA06_DEVELOPMENT_COMPETITION.md)                                                                                                                 |
| Land owners, homes for sale, loans, permits, building sites | `Property` in `city/src/property/mod.rs`                                                                                                                                                         | [Schedules](REA01_CONSTRUCTION_SCHEDULE.md), [mortgages](REA03_MORTGAGE_EQUITY.md)                                                                              |
| How near places are to jobs, people and ways out            | `Nearness` in `city/src/nearness.rs`                                                                                                                                                             | [Nearness](URB06_NEARNESS.md)                                                                                                                                   |
| Prices of land and homes                                    | nobody: `LotConditions` in `city/src/land_prices.rs`, from `City::lot_conditions`                                                                                                                | [By place](URB06_LOCAL_CONDITIONS.md), [surroundings](URB06_SURROUNDINGS.md), [why a place costs what it does](ANA07_INVARIANTS.md#why-land-costs-what-it-does) |
| Protected buildings                                         | `Heritage` in `city/src/heritage.rs`                                                                                                                                                             | [Heritage](LAW04_HERITAGE.md)                                                                                                                                   |
| Inspectors and what they ask of owners                      | `Inspections` in `city/src/inspections.rs`                                                                                                                                                       | [Inspections](LAW04_INSPECTIONS.md)                                                                                                                             |
| Hearings and deadlines for permits                          | `Hearings` and `Deadlines`                                                                                                                                                                       | [Hearings](LAW01_HEARINGS.md), [deadlines](LAW06_DEADLINES.md)                                                                                                  |
| What the city pays to tear down a building                  | nobody: `City::compensation`                                                                                                                                                                     | [Compensation](LAW03_COMPENSATION.md)                                                                                                                           |

### People, homes and work

| What                                                                 | Owner                                                                                                                    | More                                                                                                                                                                         |
| -------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------ | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Who lives in the city, where, with whom, their job, health and money | `Households` in `city/src/households.rs`; a life is in `city/src/life.rs`                                                | [People](PER05_PEOPLE.md)                                                                                                                                                    |
| Where money of households comes from and goes to                     | `Books` in `city/src/household_books.rs`, a part of `Households`                                                         | [Prices](ECO08_PRICES.md)                                                                                                                                                    |
| How households were in the last months                               | `Months` in `city/src/household_months.rs`, a part of `Households`. Nothing reads it but panels                          | [Last months](HOU03_MONTHS.md)                                                                                                                                               |
| What people of an age look for in a home                             | nobody: `Taste` in `city/src/homes.rs` follows from who lives in a household                                             | [Tastes](HOU02_TASTES.md)                                                                                                                                                    |
| Which household moves where                                          | `Residents` in `city/src/residents.rs`, which only counts moves                                                          | [People](PER05_PEOPLE.md)                                                                                                                                                    |
| What homes cost whom                                                 | `Market` in `city/src/homes.rs`, made anew each time                                                                     | [Rent assistance](SOC05_RENT_ASSISTANCE.md)                                                                                                                                  |
| Limits on rents, help with rents, evictions                          | `RentLimit`, `RentAssistance`, `Evictions`                                                                               | [Limit](SOC05_RENT_LIMIT.md), [rental covenants](REA05_RENTAL_COVENANTS.md), [evictions](REA02_EVICTIONS.md)                                                                 |
| Homes of the city, and shelters                                      | `PublicHomes`, `Shelters`                                                                                                | [City homes](SOC05_PUBLIC_HOMES.md), [shelters](SOC02_SHELTERS.md)                                                                                                           |
| Firms, their goods, trucks and accounts, and who works where         | `Economy` in `city/src/economy/mod.rs`                                                                                   | [Offices](ECO08_OFFICES.md), [supplier choice](ECO06_SUPPLIER_PRICE_FORMATION.md), [input stock outlook](LOG05_INPUT_STOCK.md), [factory equipment](ECO02_FIRM_EQUIPMENT.md) |
| Where a firm goes without its building                               | `Economy` in `city/src/economy/moving.rs`                                                                                | [Firms that move](URB05_FIRM_MOVES.md)                                                                                                                                       |
| What everyone has in the bank and owes it, and what loans cost firms | nobody: `City::banks` adds it up from the accounts of others, and `city/src/economy/banks.rs` follows from `SectorBooks` | [Banks](FIN01_BANKS.md)                                                                                                                                                      |
| What the city spends on renewals by itself each month                | `RenewalBudget`; prices and conditions stay with `Services`, and `Treasury` pays                                         | [Budget for renewals](CIV02_RENEWAL_BUDGET.md)                                                                                                                               |
| How worn parks are                                                   | `Parks`; `ParkAccess` counts the visitors, and `Treasury` pays                                                           | [Parks that wear](PUB01_PARK_WEAR.md)                                                                                                                                        |
| What goods and work cost                                             | `Markets` in `city/src/economy/markets.rs`                                                                               | [Prices and wages](ECO08_PRICES.md)                                                                                                                                          |
| What sectors have, and what came and went                            | `SectorBooks` in `city/src/economy/sector_books.rs`, a part of `Economy`; it counts and decides nothing                  | [Sectors](ECO08_SECTORS.md)                                                                                                                                                  |
| Equipment of firms                                                   | `Account` in `city/src/economy/accounts.rs`                                                                              | [Sectors](ECO08_SECTORS.md)                                                                                                                                                  |
| Homes above shops                                                    | `Definition::has_homes`; the zone does not say it                                                                        | [Mixed use](ECO08_MIXED_USE.md)                                                                                                                                              |
| Clusters of firms                                                    | nobody: `city/src/economy/clusters.rs`                                                                                   | [Clusters](IDN01_CLUSTERS.md)                                                                                                                                                |
| What a city is known for                                             | `Specialties` in `city/src/specialties.rs`                                                                               | [Specialties](IDN04_SPECIALTIES.md)                                                                                                                                          |
| Minimum wage, family allowance                                       | `City` and `FamilyAllowance`; `Incomes` in `city/src/homes.rs` applies both                                              | [Minimum wage](SOC01_MINIMUM_WAGE.md), [allowance](SOC01_FAMILY_ALLOWANCE.md)                                                                                                |
| Who rises and falls in income                                        | `Mobility` in `city/src/mobility.rs`                                                                                     | [Mobility](SOC04_MOBILITY.md)                                                                                                                                                |
| Who is poor                                                          | nobody: `City::wealth`; `WealthYears` keeps earlier years                                                                | [Poverty](SOC01_POVERTY.md)                                                                                                                                                  |
| Stress                                                               | nobody: `City::stress`; `Leaving` counts who goes because of it                                                          | [Stress](SOC04_STRESS.md)                                                                                                                                                    |
| Groups of neighbors, ramps and lifts, service reach audit            | `Community`, `StepFree`; read-only audit of `Households` and `City::access_at`                                           | [Neighbors](SOC06_COMMUNITY.md), [ramps](SOC03_STEP_FREE.md)                                                                                                                 |

[Warehouse admission](LOG01_WAREHOUSE_ADMISSION.md) checks projected shelf room in the Economy before dispatch. It derives incoming and return holds from live trucks and makes no new ledger; only the optional freight policy is saved.

### Streets and journeys

| What                                                                                                                   | Owner                                                    | More                                                                   |
| ---------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------- | ---------------------------------------------------------------------- |
| Road cells, also bridges                                                                                               | `Roads` in `city/src/roads.rs`                           | [Bridges](BLD06_ROAD_BRIDGES.md)                                       |
| Streets and turns                                                                                                      | `Network` in `city/src/network.rs`, built from the roads | [Turn bans](TRN02_TURN_RESTRICTIONS.md)                                |
| Stops, signals, roundabouts, and who waits there                                                                       | `Junctions` in `city/src/junctions.rs`                   | [Roundabouts](TRN03_ROUNDABOUTS.md), [full streets](TRN08_STREETS.md)  |
| Cars on their way                                                                                                      | `Traffic` in `city/src/traffic.rs`                       | [Route planning](#route-planning)                                      |
| How exactly traffic is worked out on each street, and why. It follows from people, areas and streets, and is not saved | `Levels` in `city/src/levels.rs`                         | [Policy areas](GAM02_POLICY_AREAS.md)                                  |
| Who travels where and how, and how well that went                                                                      | `Travel` in `city/src/travel/mod.rs`                     | [Journeys](TRN08_JOURNEYS.md), [access](TRN08_ACCESS.md)               |
| Places to park                                                                                                         | `Parking` in `city/src/parking.rs`                       | [Loading](TRN05_LOADING_CURBS.md)                                      |
| Lines, stops, depots, vehicles, passengers, tunnels                                                                    | `Transit` in `city/src/transit/mod.rs`                   | [Fleets](MOB06_FLEET_INDEX.md), [boarding](MOB07_PLATFORM_BOARDING.md) |
| Crashes, road works, trees and water on streets                                                                        | `Obstructions` in `city/src/obstructions.rs`             | [Road works](TRN06_TEMPORARY_ROAD_WORKS.md)                            |
| Worn streets                                                                                                           | `Pavement` in `city/src/pavement.rs`                     | [Pavement](TRN01_PAVEMENT_MAINTENANCE.md)                              |
| Tolls                                                                                                                  | `Tolls` in `city/src/tolls.rs`                           | [Road tolls](#road-tolls), [with traffic](TRN05_BUSY_TOLLS.md)         |
| Trees along streets                                                                                                    | `StreetTrees` in `city/src/street_trees.rs`              | [Street trees](PUB01_STREET_TREES.md)                                  |

### Services

| What                                                                       | Owner                                                                                                | More                                                                                                                                             |
| -------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------ |
| Stations, clinics, schools, waste sites, their staff, condition and fleets | `Services` in `city/src/services.rs`                                                                 | [Staff](CIV01_CIVIC_EMPLOYMENT.md), [renewal](CIV02_CAPITAL_RENEWAL.md)                                                                          |
| How well services reach buildings                                          | nobody: `city/src/coverage.rs` shares out what facilities can do                                     | [Shared capacity](CIV06_SHARED_CAPACITY.md)                                                                                                      |
| Fires, crimes, patients, calls, vehicles and waste on its way              | `FieldServices` in `city/src/field_services.rs`                                                      | [Triage](CIV04_AMBULANCE_TRIAGE.md), [fire aid](CIV03_DISTRICT_FIRE_AID.md)                                                                      |
| Hospital stays, waiting groups and admission deadlines                     | `Services::patients` in `city/src/patients.rs`; the hospital Inspector reads its next-intake review. | [Hospital bed review](INS02_HOSPITAL_BED_REVIEW.md)                                                                                              |
| Graves, and who waits for a funeral                                        | `Funerals` in `city/src/funerals.rs`                                                                 | [Funerals](CIV06_FUNERALS.md)                                                                                                                    |
| The college, graduates, apprentices, skilled newcomers                     | `Training` in `city/src/college.rs`                                                                  | [College](EDU02_COLLEGE.md), [apprentices](ECO05_APPRENTICES.md), [newcomers](EDU04_RECRUITING.md), [who leaves](EDU04_GRADUATES_LEAVE.md)       |
| Who is at school, meals, buses and catch-up lessons                        | `Attendance` in `city/src/attendance.rs`                                                             | [Attendance](EDU01_ATTENDANCE.md), [buses](EDU06_SCHOOL_BUSES.md), [catch-up teaching](EDU06_CATCH_UP.md), [high schools](CIV06_HIGH_SCHOOLS.md) |
| Research                                                                   | `Research` in `city/src/research.rs`                                                                 | [Research](EDU03_RESEARCH.md)                                                                                                                    |
| Flu                                                                        | `Flu` in `city/src/flu.rs`                                                                           | [Flu](HLT03_FLU.md), [early warning](HLT06_EARLY_WARNING.md)                                                                                     |
| Long illness and medicines                                                 | `LongIllness` in `city/src/long_illness.rs`                                                          | [Long illness](HLT02_LONG_ILLNESS.md), [medicines](HLT04_MEDICINES.md)                                                                           |
| Family doctors, specialist referrals, counselors                           | `FamilyDoctors` (coverage and referral policy), `Services` (staffed beds and queues), `Counselors`   | [Doctors](HLT01_FAMILY_DOCTORS.md), [counselors](HLT05_COUNSELORS.md)                                                                            |
| Criminal hearing benches, prison, and work and training instead            | `Justice` in `city/src/justice.rs`                                                                   | [Justice](LAW05_JUSTICE.md)                                                                                                                      |

The landfill inspector and the close command share the assessment in `city/src/service_reports.rs`. Waste, trucks away from home and service references take precedence. Each other operating landfill with room, a truck and a round trip contributes its effective capacity once, even when several roads serve it. The sum must be positive and cover the closing site within the existing tolerance. The inspector reads the assessment on demand. No tick or save field changes.

### Power, water and air

| What                                            | Owner                                                                                                       | More                                                                                                                                       |
| ----------------------------------------------- | ----------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------ |
| Stations, plants, batteries and their condition | `Utilities` in `city/src/utilities.rs`                                                                      | [Breakdowns](UTL05_BREAKDOWNS.md), [wind and sun](ENV06_WIND_SUN.md), [isolation](UTL10_ALTERNATE_FEEDER_ISOLATION.md)                     |
| What each building gets                         | `Supply` of `City`, from `power.rs`, `water.rs` and `sewage.rs` in `city/src/`                              | [Water sources](UTL03_SHARED_WATER_SOURCE_AUDIT.md)                                                                                        |
| What lines and pipes carry                      | nobody: `lines::carry` in `city/src/lines.rs`                                                               | [Power lines](UTL11_POWER_LINES.md), [pipes](UTL11_PIPES.md)                                                                               |
| Heating plants and cold buildings               | `Heating` in `city/src/heating.rs`                                                                          | [Heating](UTL11_HEATING.md)                                                                                                                |
| Prices of water and sewage                      | `WaterCharges`, `SewageCharges`; `UtilityBoard` can set them. `City` has the `SocialTariff` for low incomes | [Water](UTL09_WATER_CHARGES.md), [sewage](UTL09_SEWAGE_CHARGES.md), [board](INS01_UTILITY_BOARD.md), [low incomes](UTL09_SOCIAL_TARIFF.md) |
| Dirty ground, ground water                      | `Soil`, `Groundwater`                                                                                       | [Dirty ground](UTL11_PIPES.md), [ground water](ENV03_GROUNDWATER.md)                                                                       |
| Air                                             | `Air` in `city/src/air.rs`; `EmissionTax` has the tax                                                       | [Air](ENV02_AIR.md), [tax](ENV02_EMISSION_TAX.md)                                                                                          |
| Footprint, clean power, climate agreement       | `Carbon` in `city/src/carbon.rs`                                                                            | [Carbon](ENV06_CARBON_POLICIES.md), [emissions](#emissions)                                                                                |

### Weather and disasters

Whether and when they come is worked out by `Fate` in `city/src/weather.rs` from the seed, the year and the difficulty. Nothing of it is saved. `HeatWave`, `Drought`, `Storm`, `Flood` and `Earthquake` have their own files. See [A warmer climate](ENV07_WARMING.md), [heat waves](RSK01_HEAT_WAVES.md), [droughts](RSK01_DROUGHTS.md), [storms](RSK01_STORMS.md), [floods](RSK01_FLOODS.md) and [earthquakes](RSK01_EARTHQUAKES.md).

| What                                          | Owner                                             | More                                                                                                                              |
| --------------------------------------------- | ------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------- |
| Which emergencies belong to a disaster        | `Casualties` in `city/src/casualties.rs`          | [People hurt](RSK01_PEOPLE_HURT.md)                                                                                               |
| Crews in storms, barriers, cooling centers    | `StormCrews`, `FloodBarriers`, `CoolingCenters`   | [Cooling centers](RSK02_COOLING_CENTERS.md)                                                                                       |
| What insurers repair                          | `FloodInsurance` in `city/src/flood_insurance.rs` | [Insurance](RSK03_FLOOD_INSURANCE.md)                                                                                             |
| What the city repairs, and stronger buildings | `Reconstruction` in `city/src/reconstruction.rs`  | [Rebuilding](RSK04_RECONSTRUCTION.md), [site change orders](BLD04_SITE_CHANGE_ORDERS.md), [building code](RSK03_BUILDING_CODE.md) |

### Money of the city

| What                                 | Owner                                                                                                                                                                                                  | More                                                                                                    |
| ------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------- |
| The city's money                     | `Treasury` in `city/src/treasury.rs`                                                                                                                                                                   | [Cash statement](GOV01_MUNICIPAL_CASH_STATEMENT.md)                                                     |
| Road construction spending authority | Optional integer-cent allowance follows the 50-tick accounting month in the existing Treasury. Only a paid road or bridge build counts; land-edit rollback restores it together with the cash journal. | [Road construction budget](GOV01_ROAD_APPROPRIATION.md)                                                 |
| A month of income and bills          | nobody: `budget::settle` in `city/src/budget.rs`                                                                                                                                                       | [Audit](GOV05_RECENT_CASH_AUDIT.md)                                                                     |
| Property assessment corrections      | Buildings keeps pending one-bill reductions on the taxable lot. The tax projection and monthly settlement read that assessment; no household, lender, title or treasury is edited on approval.         | [Assessment appeals](REA04_ASSESSMENT_APPEALS.md)                                                       |
| Tax rates                            | `Taxes` in `city/src/taxes.rs`; `Neighbors` compares them                                                                                                                                              | [Other towns](REG04_NEIGHBORS.md)                                                                       |
| Tax on profits, subsidies            | `ProfitTax`, `Subsidies`                                                                                                                                                                               | [Profit tax](ECO04_PROFIT_TAX.md), [subsidies](ECO04_SUBSIDIES.md)                                      |
| Bonds, and what lenders remember     | `Bonds`, `CreditHistory`                                                                                                                                                                               | [Bonds](GOV02_BONDS.md), [refinancing](GOV02_REFINANCING.md), [credit history](GOV05_CREDIT_HISTORY.md) |
| Cities without money                 | `Rescue` in `city/src/rescue.rs`                                                                                                                                                                       | [Rescue](GOV06_RESCUE.md)                                                                               |
| Money set aside, pensions            | `ReserveFund`, `Pensions`                                                                                                                                                                              | [Reserve](FIN02_RESERVE_FUND.md), [pensions](GOV04_PENSIONS.md)                                         |
| Grants from the region               | `Grants` in `city/src/grants.rs`                                                                                                                                                                       | [Offers and mayor-initiated applications](GOV03_GRANTS.md), [bargaining](POL07_BARGAINING.md)           |
| Good and bad years in the region     | nobody: `city/src/slumps.rs` and `city/src/shortages.rs`                                                                                                                                               | [Slumps](REG05_SLUMPS.md), [shortages](ECO07_SHORTAGES.md)                                              |

Whether the city is a good borrower is worked out in the Budget panel from the last settlement. It moves no money and is not saved.

### Politics

| What                                         | Owner                                                                                                                                                                          | More                                                                                                                                   |
| -------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | -------------------------------------------------------------------------------------------------------------------------------------- |
| What people think of the mayor               | nobody: `City::public_opinion`                                                                                                                                                 | [Public opinion](POL01_PUBLIC_OPINION.md)                                                                                              |
| Mayoral eligibility                          | The same `Elections` authority as the ballots below                                                                                                                            | [Two-term charter](POL07_TERM_LIMITS.md). No parallel office clock or counter.                                                         |
| Elections, campaigns, opponents, referendums | `Elections` in `city/src/elections.rs`                                                                                                                                         | [Elections](POL02_ELECTIONS.md), [opponents](POL02_OPPONENTS.md), [campaigns](POL03_CAMPAIGNS.md), [referendums](POL05_REFERENDUMS.md) |
| Binding bond motion                          | Elections stores a single optional poll record in a defeated term; seats and result derive from actual election/poll counts. Loan approval remains in the ordinary bond offer. | [Council bond votes](POL03_COUNCIL_BOND_VOTES.md)                                                                                      |
| Petitions of residents and of firms          | `Petitions`, `Appeals`                                                                                                                                                         | [Residents](POL04_PETITIONS.md), [firms](POL04_FIRMS.md)                                                                               |
| Written firm appeal continuance              | Appeals owns the existing due date; the City checks a quote, pays a single $250 administrative posting through the Treasury, then updates the pending appeal.                  | [Continuance](LAW06_APPEAL_CONTINUANCE.md)                                                                                             |
| Protests                                     | `Protests` in `city/src/protests.rs`                                                                                                                                           | [Protests](POL05_PROTESTS.md)                                                                                                          |
| Promises, and rules that changed             | `Promise`, `Reversals`                                                                                                                                                         | [Promises](POL08_PROMISES.md), [reversals](POL08_REVERSALS.md)                                                                         |
| Fraud, and newspapers                        | `Oversight`, `Press`                                                                                                                                                           | [Oversight](POL06_OVERSIGHT.md), [newspapers](MED01_NEWSPAPERS.md)                                                                     |
| Goals, and which tools a city has            | `Goals` in `city/src/goals.rs`                                                                                                                                                 | [Goals](GAM01_GOALS.md)                                                                                                                |
| Market Street 1954 charter                   | World origin selects start; city goals record the first qualifying month end from actual transit line ledgers.                                                                 | [Market Street](MOD02_MARKET_STREET.md)                                                                                                |

### Free time and visitors

| What                                     | Owner                                                                                 | More                                                                                                                                                   |
| ---------------------------------------- | ------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------ |
| Parks, libraries, the stadium, festivals | `Parks`, `Libraries`, `Stadium`, `Festivals`                                          | [Parks](PUB01_PARKS.md), [lights](PUB01_PARK_LIGHTS.md), [libraries](LIF01_LIBRARIES.md), [stadium](TOU02_STADIUM.md), [festivals](TOU03_FESTIVALS.md) |
| Hotels and their guests                  | `Hotels` in `city/src/hotels.rs`; who wants to come is in `city/src/city/visitors.rs` | [Hotels](TOU01_HOTELS.md), [seasons](TOU04_SEASONS.md), [crowds](TOU05_CROWDS.md)                                                                      |
| Names of districts, culture, advertising | `Reputations`, `Culture`, `Advertising`                                               | [Names](IDN02_REPUTATION.md), [culture](LIF02_CULTURE.md), [advertising](IDN03_ADVERTISING.md)                                                         |
| Until when shops are open                | `OpeningHours`; effects in `city/src/nightlife.rs`                                    | [Opening hours](LIF01_OPENING_HOURS.md)                                                                                                                |
| What happened in the city                | `Chronicle` in `city/src/chronicle.rs`, which nothing reads                           | [Chronicle](HIS04_CHRONICLE.md)                                                                                                                        |

### What players see

| What                              | Where                                                                                                                                                                                             | More                                                                                                          |
| --------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------- |
| Tools and what they answer        | `game/src/tools.rs`                                                                                                                                                                               | [Previews](UX02_PREVIEWS.md)                                                                                  |
| The Inspector, panels, map layers | `game/src/inspect/`, `game/src/panels/`, `game/src/overlays/`                                                                                                                                     | [Colors](UX05_CLEAR_COLORS.md)                                                                                |
| The picture                       | `game/src/scene/`, drawn by `web/src/gl.rs`, or in 3D by `view/src/painter.rs`                                                                                                                    | [ADR 0006](adr/0006-real-3d-view.md)                                                                          |
| Keyboard shortcuts                | `game/src/keys.rs` defines default actions; `game/src/keys/bindings.rs` validates profile overrides. The web app owns the live profile, restored by `web/src/storage.rs`; no city or save fields. | [Keyboard shortcuts](UX03_KEYBOARD.md)                                                                        |
| News, search, keys, sounds        | `news.rs`, `search.rs`, `keys.rs` and `sound/` in `game/src/`                                                                                                                                     | [News](UX04_CITY_NEWS.md), [search](UX04_SEARCH.md), [keys](UX03_KEYBOARD.md), [sounds](AUD01_CITY_SOUNDS.md) |
| Undo                              | `Undo` in `game/src/undo.rs`, which keeps earlier saves                                                                                                                                           | [Undo](UX02_UNDO.md)                                                                                          |
| Saves in the browser and as files | `storage.rs`, `slots.rs` and `save_files.rs` in `web/src/`                                                                                                                                        | [Slots](GAM01_SAVE_SLOTS.md), [files](GAM01_SAVE_FILES.md)                                                    |
| How hard a city is                | `Difficulty`, set when a city begins                                                                                                                                                              | [Difficulty](GAM01_DIFFICULTY.md)                                                                             |

None of this is a part of the city, except how hard it is. Nothing here may be needed to know what happens next.

## What must always hold

`violations` in `city/src/invariants.rs` lists what is true of every city between two ticks: people live in one place, homes are not too full, money and goods come from somewhere, and firms have no more workers than there are. Tests check it after each tick of all played cities and of cities in which a random player does all that players can do. See [Invariants](ANA07_INVARIANTS.md).

**Determinism.** The same city with the same edits has the same future on every machine.

- Never let the order of a `HashMap` or `HashSet`, the time of day or a thread reach a result.
- Chance comes from the seed, a number, the tick and what it is about, so it does not matter who is asked first. A few older streams are saved.
- `sin`, `exp`, `pow` and the like come from `domain/src/math.rs`.
- `game/tests/futures.txt` has fingerprints of cities. They change only when a change is meant to do that.

**Saves.** State that is not derived is saved, mostly in an optional field that is left out at its default. A save that contradicts itself is refused as a whole. A city that is saved and opened goes on like one that was not.

## Where a new rule goes

1. Find the owner of the state above. If there is none and the state can be worked out, add a function and no state. If it cannot, add a module with an owner and a field in `City`.
2. If it happens over time, add a line to `City::SYSTEMS`. If a player does it, add one to `edits!`.
3. If it changes money, goods or people, post both sides, and look at `invariants.rs`.
4. If it is saved, follow [the rules for saves](SAVE_FORMAT.md#when-the-save-format-may-go-up).
5. If players should see it, read it in `game`.
6. Add the owner to a table above, and write a document for players if the rule is one that they notice.

`npm run policy:check` fails if this document names a type or a file that does not exist.

## Route planning

`Planner` in `city/src/planner.rs` finds ways with the time in mind. It owns nothing: plans follow from what is on the streets, so a city that was opened comes to the same plans. What drivers know of each other is the `Level` of a street, which `Levels` decides: in cities under 30,000 people where each car will be (`Cars`), and in larger ones how full streets and how long queues are now (`Flows`), except in areas that a player watches closely. Cars drive one by one at every level, so nobody is lost when it changes.

- **Cars** know where other cars will be, in slots of ten ticks up to 200 ticks ahead, how long queues will be when they arrive, and when lights turn green. Trips that start together take each other into account, so they spread over streets before these are full.
- **On the way**, some drivers look around now and then, and trucks and service vehicles too. They leave their way only if another one saves at least a fifth of the time that is left, and more than ten ticks. Whoever is in a queue stays there.
- **After road changes**, a car whose way is gone looks for another one from where it is.
- **Sirens** let emergency vehicles skip queues and most of the delay on full streets.
- **People on foot and bicycles** prefer calm, flat streets and crossings where they do not wait long. They reserve the junctions that they cross, and private cars wait there for them.

Planned times decide which streets people take. Whether and how they travel depends on the time on those streets without queues.

## Road tolls

`Tolls` owns the toll points, one rate for all of them, and the money that the treasury has not got yet. Players put points on road cells with the Toll point tool, for $1,500 each, and set the rate in the City panel.

- **Who pays:** every traveler in a private car, each time the car leaves a cell with a point. Trucks, transit and service vehicles pass free.
- **What it does:** a toll counts as money when people choose between driving and other ways, so those who earn less avoid it more. Cars look for the best way with the toll in mind.
- **With traffic:** players can let points ask half on quiet streets and twice as much on busy ones. See [Tolls that follow traffic](TRN05_BUSY_TOLLS.md).
- **Where the money goes:** `budget::settle` credits it as "Road toll revenue" with the next month.
- A point goes with its road. Saves have tolls as [an optional field](SAVE_FORMAT.md#road-tolls).

## Emissions

`Carbon` owns the count of traffic since the last settlement, the footprint of the last month, the share of clean power and the climate agreement. It has no power or traffic of its own: `city/src/city/carbon.rs` reads how full `Traffic` says that streets are, and what `Supply` served when a month ends. `Utilities` owns what each station runs on, and `Skies` in `city/src/renewables.rs` says what wind and sun give in the weather of a tick.

### Freight receiving windows (LOG-03)

The freight fleet owns the citywide receiving rule. A journaled city edit changes it; orders, stocks, settlement and the loading bays keep their existing owners. At a firm's door a closed window makes the truck spend one tick waiting, without allocating a bay, booking income, delivering inventory, or acquiring another truck. On reopening, normal bay competition and settlement resume. Earlier road legs and export gateways are unaffected. Closing a road or a firm continues through the normal cancellation/return path. Waiting runs on the city's integer tick and uses a constant-time phase check; it does not advance a second clock.

## Street directory

The game crate derives east–west street names and north–south avenue names from the existing road grid. Search groups contiguous runs and targets a real midpoint or intersection. The Inspector uses the same naming function, including at transit stops on roads. No directory is stored or rebuilt during city ticks.

### Metro station interior access

Transit owns each metro stop's optional access condition. City edits validate the
station, enforce a fixed transition and charge capital work through Treasury before
changing that condition. The same graph used by new weekday travel demand and the
Inspector puts interior access on Board and Alight edges, separate from steep
street-to-stop edges. Ride edges and already admitted queues and onboard itineraries
are unchanged. There is no new tick phase. See [Station interior access](MOB09_STATION_INTERIOR.md).

### Terminal boarding capacity

The stop Inspector asks the Rust transit owner for a read-only snapshot of open doors,
directional queues and the per-stop boarding budget. It uses the same vehicle order,
free-seat calculation and stop definitions as boarding. Previewing a stop cannot split
a rider cohort, pay a fare, advance a vehicle or reserve capacity. See
[Terminal boarding capacity](MOB08_TERMINAL_CAPACITY.md).

### Residential mortgage collateral

Housing can request an on-demand collateral report from `Property.mortgages` against the current residential `Market`. Each active loan uses its building's per-home appraisal, the same source as the building inspector. The optional 10% and 20% declines are scenarios, not changes to prices or underwriting. Round the base appraisal to cents, then round the stressed price to the nearest cent. Sum positive shortfalls for individual loans; never offset a borrower's shortfall with another borrower's equity. Missing or invalid appraisals contribute to outstanding and unpriced principal but never to a measured shortfall. The report uses fixed-size citywide and origination-band accumulators, without copying or sorting the loan book. No simulation tick, cash posting, save field, or migration depends on the report.

### Integrated transit fares

Transit owns both the optional fare policy and each cohort's prior completed-ride
timestamp; it uses the existing City journal, queue split and vehicle boarding/
refund pipeline, and Treasury's existing settlement cursor. The planner prices
estimated eligible connections via its existing boarding-count search, with an
extra monotonic-ride phase only while the policy is enabled, so no phantom
Board/Alight loop can reduce a fare. Actual boarding evaluates elapsed ticks and
stores the amount actually paid, independently of the route estimate. Normal
ride completion renews a connection right; forced removal/retry does not.
No extra simulation phase or fiscal ledger is introduced.
