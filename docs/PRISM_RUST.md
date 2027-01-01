# Prism in Rust

The game is written in Rust, in `engine/prism/`. It was ported from a TypeScript game that is
no longer in the repository ([ADR 0005](adr/0005-retire-typescript.md)). `npm run build` puts
it in `dist/`.

## Crates

Each may use those below it, and never the other way.

| Crate | What it holds |
| --- | --- |
| `web` | The page: buttons, keyboard, mouse, menus, lessons, saves in the browser, and WebGL |
| `game` | What tools do and answer, texts of panels, and what the map shows, without a browser |
| `city` | The simulation. `city/src/city/tick.rs` is one tick of a whole city |
| `world` | Ground, water, climate and geography |
| `domain` | Saves and their old formats, parcels, polygons, mathematics, and types that the others share |

Ticks run on a thread of their own where the browser can share memory with it
([ADR 0007](adr/0007-background-ticks.md)). `game/src/pace.rs` decides when, `web/src/ticks.rs`
knows the thread, and `web/src/crew.rs` those who help it with parts of a tick.

`art` makes the models for Blender, and `bundle` prepares the page's program.

## The 3D view

The button "3D" in the game shows the city in real 3D ([ADR 0006](adr/0006-real-3d-view.md)). It needs
WebGPU. All tools, the Inspector, panels and saves work as on the flat map, which stays the default.
A tracked journey shows as its cells, without the ring around the traveler. Layers show in
3D, too: `game/src/scene/charts.rs` draws them for both maps, and `view/src/overlay.rs` lays them on
the ground. `view/src/traffic.rs` moves vehicles between ticks, `view/src/grass.rs`
picks where grass is drawn, and `view/src/beyond.rs` makes the land around the map, where nobody can
build.

| In 3D | What it does |
| --- | --- |
| Right drag | Moves the map |
| Middle drag, or Shift and right drag | Turns and tilts |
| Wheel | Zooms to the pointer |
| Q and E, Home, arrows | Turn by a quarter, go to the middle, move |
| Page Up and Page Down | Tilt |
| Plus and minus | Zoom to the middle |

`web/src/solid.rs` connects the game with `view`. There is also a page with only the view:

```bash
npm run build && npm run build:view
```

This makes `dist/view/`. Serve `dist` from `localhost` and open `/view/`. It shows the starting city,
Mountain Valley, the city saved in the same browser, or a file with a save.

| Crate | What it holds |
| --- | --- |
| `models` | Turns the models of `art` into triangles, in four versions from fine to coarse |
| `view` | Land, camera, what stands where, what is in view, light and the painter. Uses `models` and `game` |

`view/src/painter.rs` and `shader.wgsl` are the only parts that need a graphics card, and `screen.rs`
and `page.rs` the only ones that need a browser. In the view, 1 is a cell of 30 m, `x` runs east, `y` north and
`z` up. Hills are 1.5 times as high as they would be true to scale.

## Municipal operating credit

The assessment and adjacent bill use the economy snapshot published by the
simulation tick and saved as `cached.economy`. An unpaid bill gives
Distressed. No bill gives Unrated. A paid bill with a recurring deficit gives
Watch, even if a grant replenished cash. Otherwise the grade is Stable below
one bill in cash reserves and Strong at or above that threshold. The save
report also shows the housing rate implied by that settlement. This is a
single-round measure and does not model bond defaults or issue debt.
Both readouts withhold the grade if the bill, payments and recurring balance
do not reconcile or if a money input is negative or nonfinite. A recurring
deficit is a valid negative balance.

## Tests

Rules have tests next to them. `engine/prism/game/tests/played` looks at whole cities:

- `saves.rs`: the same city in all 28 save formats, from V9 to format 2, opens as the same city, with all its people and money.
  Hundreds of saves with one thing broken are refused.
- `futures.rs`: a random player builds, zones, clears, taxes and digs in new, saved and generated
  cities. Every 60 ticks, fingerprints of the save, the panels, the Inspector, the data views and
  the picture must equal those in `game/tests/futures.txt`.

The fingerprints were recorded while this game and the TypeScript one still agreed, so they also
stand for that agreement. When a change is meant to alter how cities develop or what is shown,
record them again and say why in the pull request:

```bash
cd engine/prism && PRISM_RECORD=1 cargo test -p prism-game --test played
```

`PRISM_TEXTS=<folder>` writes the texts themselves. Compare the folders of two versions to see what
a fingerprint is about.

`cargo run --release -p prism-game --example pace` times ticks, pictures, saving and loading in
three sizes of city. [Performance](PERFORMANCE_BENCHMARKS.md) has results.

## Rules for the Rust code

- Take `sin`, `cos`, `exp`, `log1p`, `atan2`, `hypot` and `pow` from `prism_domain::math`. Those of
  the standard library and of browsers differ in the last digit, and cities would drift apart.
- Never let the order of a `HashMap` or `HashSet` reach a result.
- Use `js_math` for min and max, and `js_number` for `toFixed`, where saves or shown texts depend
  on them. Rust's versions treat "not a number", negative zero and ties differently.
- The order in which sums are added up decides their last digit. Keep it, or record the futures
  again.
- An edit that is refused changes nothing.

## Saves that are refused

The old game opened some damaged saves that Rust refuses. These are saves with:

- a service off the map, of an unknown kind or in another department than its kind has;
- a vehicle listed twice at junctions, or that came at part of a tick;
- a trip of a car or service vehicle whose streets do not follow each other or turn back;
- calls and vehicles that contradict each other, such as two vehicles for one call;
- people in homes and without one that do not add up to the population;
- trucks past the end of their route or without what they should carry;
- transit vehicles without a next stop, and places to park under a wrong name;
- gateways away from the edge of the map, firms with more jobs than their building has, and land
  sold at a tick too large to count exactly;
- a parcel history tick of 2^53 or more.

## Known gaps

- The game works out which parcels are worth more together, but nothing joins them yet.
- Zoning rules of single parcels are kept from old saves, but no tool changes them.
- Polygons that fold back along their own outline can be too tangled to combine
  (`polygons-too-tangled`). No tool lets a player draw one. Check for it before adding a tool that
  does.
- Retrying or rejecting a district split is not tested, because rectangular maps never need it.

## Where the systems of the old game are

Paths on the right were under `src/` until commit `0926cf72`. Older documents use them.

| System | Rust, in `engine/prism/world/src/` unless shown | The old game, in `src/` |
| --- | --- | --- |
| Terrain generation, soils, plants | `terrain.rs`, `terrain_generator.rs`, `soil.rs` | `world/terrain/`, `world/generation/WorldGenerator.ts` |
| Drainage, watersheds, channels, flood risk | `drainage.rs`, `hydrology.rs` | `world/hydrology/` |
| Elevation maps that players import | `terrain_generator.rs`, `domain/src/world/raster.rs` | `world/generation/ScenarioWorldDefinition.ts` |
| Raising, lowering and leveling the ground | `earthworks.rs` | `world/foundation/WorldFoundation.ts` |
| Seasons, local heat, warming scenarios | `climate.rs` | `world/foundation/WorldFoundation.ts` |
| Green corridors | `green.rs` | `world/foundation/WorldFoundation.ts` |
| Ground and watershed surveys, building suitability, paving preview | `survey.rs` | `world/foundation/WorldFoundation.ts`, `world/terrain/SoilModel.ts`, `world/hydrology/HydrologyModel.ts` |
| Districts, neighborhoods, blocks | `geography.rs`, `geometry.rs` | `world/geography/`, part of `world/geometry/` |
| Saved world and parcels: reading and checking | `domain/src/compat/`, `domain/src/world/`, `domain/src/cadastre/` | `save/save.ts`, `world/cadastre/` |
| Making blocks and parcels from roads and zones | `domain/src/cadastre/generation.rs` | `world/cadastre/ParcelGenerationSystem.ts` |
| Fitting new parcels to the ones a city has | `domain/src/cadastre/resurvey.rs` | `simulation/land/LegacyCadastreRebuildService.ts` |
| Parcel split, merge and easement | `domain/src/cadastre/` | `world/cadastre/CadastralMutationSystem.ts` |
| Combining polygons: union, intersection, difference | `domain/src/clipper/` | the `clipper2-ts` package |
| Junctions, carriageways, turns and banned left turns | `city/src/network.rs` | `simulation/transportation/` (adapters and `TurnMovementBuilder.ts`) |
| Finding routes, with and without turns | `city/src/routes.rs` | `simulation/traffic/PathfindingSystem.ts`, `simulation/transportation/MovementAwarePathfindingSystem.ts` |
| Planning ways with the time in mind, and taking another way on the road | `city/src/planner.rs`, `divert` in `traffic.rs`, `economy/trucks.rs` and `responders.rs`, `stroll` in `travel/mod.rs` | `RoutePlanner` in `simulation/traffic/PathfindingSystem.ts`, `divertVehicles` in the systems of cars, trucks and service vehicles, `strollPlanner` in `SimulationCoreBase.ts` |
| Who travels where, and how they choose | `city/src/city/travel.rs`, `city/src/travel/mod.rs`, `city/src/travel/demand.rs` | Trips to assigned places are only in this game; see [Journeys to real places](TRN08_JOURNEYS.md) |
| Vehicles that wait at junctions, stops, traffic signals and roundabouts (only this game has those) | `city/src/junctions.rs`, `city/src/signals.rs` | `IntersectionControlSystem` in `simulation/traffic/IntersectionSystem.ts` |
| Cars on their way, and how full streets are | `city/src/traffic.rs`, `city/src/congestion.rs` | `TrafficSystem.ts` and `TrafficAnalytics.ts` in `simulation/traffic/` |
| Public transport: stops, lines, depots, vehicles and the people who wait and ride | `city/src/transit/`, `city/src/city/transit.rs`, `domain/src/transit.rs` | `simulation/transit/`, `data/transit.ts` |
| Road tolls (only this game has them) | `city/src/tolls.rs`, `domain/src/tolls.rs` | none |
| What people and firms pay for water (only this game has that) | `city/src/tariffs.rs`, `city/src/water_charges.rs`, `city/src/city/water_charges.rs`, `domain/src/water_charges.rs` | none |
| What people and firms pay for sewage (only this game has that) | `city/src/sewage_charges.rs`, `city/src/city/sewage_charges.rs`, `domain/src/sewage_charges.rs` | none |
| Breakdowns of power stations and water plants (only this game has that) | `city/src/breakdowns.rs`, `city/src/city/breakdowns.rs`, `domain/src/utility_condition.rs` | none |
| Public opinion (only this game has that) | `city/src/opinion.rs`, `city/src/city/opinion.rs`, `game/src/panels/opinion.rs` | none |
| Referendums (only this game has that) | `city/src/referendums.rs`, `city/src/city/elections.rs`, `domain/src/referendums.rs`, `game/src/panels/referendum.rs` | none |
| Elections and campaigns (only this game has that) | `city/src/elections.rs`, `city/src/city/elections.rs`, `domain/src/elections.rs`, `game/src/panels/elections.rs`, `game/src/panels/campaign.rs` | none |
| Opponents in elections (only this game has that) | `city/src/opponents.rs`, `city/src/elections.rs`, `city/src/city/elections.rs`, `domain/src/elections.rs`, `game/src/panels/elections.rs` | none |
| Heat waves (only this game has that) | `city/src/heat_waves.rs`, `city/src/city/heat_waves.rs`, `game/src/panels/weather.rs` | none |
| Droughts (only this game has that) | `city/src/droughts.rs`, `city/src/city/droughts.rs`, `game/src/panels/drought.rs` | none |
| Storms (only this game has that) | `city/src/storms.rs`, `city/src/city/storms.rs`, `game/src/panels/storms.rs` | none |
| Flood insurance (only this game has that) | `city/src/flood_insurance.rs`, `city/src/city/flood_insurance.rs`, `domain/src/flood_insurance.rs`, `game/src/panels/flood_insurance.rs` | none |
| Rebuilding after disasters (only this game has that) | `city/src/reconstruction.rs`, `city/src/city/reconstruction.rs`, `domain/src/reconstruction.rs`, `game/src/panels/reconstruction.rs` | none |
| Profit tax (only this game has that) | `city/src/profit_tax.rs`, `city/src/city/profit_tax.rs`, `city/src/economy/accounts.rs`, `domain/src/profit_tax.rs`, `game/src/panels/profit_tax.rs` | none |
| Subsidies for firms | `city/src/subsidies.rs`, `city/src/city/subsidies.rs`, `city/src/economy/accounts.rs`, `domain/src/subsidies.rs`, `game/src/panels/subsidies.rs` | None. Only this game has it; see [Subsidies for firms](ECO04_SUBSIDIES.md) |
| Tax on emissions | `city/src/emission_tax.rs`, `city/src/city/emission_tax.rs`, `city/src/economy/accounts.rs`, `domain/src/emission_tax.rs`, `game/src/panels/emission_tax.rs` | None. Only this game has it; see [A tax on emissions](ENV02_EMISSION_TAX.md) |
| Rules that changed | `city/src/reversals.rs`, `city/src/city/reversals.rs`, `domain/src/reversals.rs`, `game/src/panels/reversals.rs` | None. Only this game has it; see [Mayors who change their mind](POL08_REVERSALS.md) |
| Pensions of city staff | `city/src/pensions.rs`, `city/src/city/pensions.rs`, `domain/src/pensions.rs`, `game/src/panels/pensions.rs` | None. Only this game has it; see [Pensions of city staff](GOV04_PENSIONS.md) |
| Names of districts | `city/src/reputation.rs`, `city/src/city/reputation.rs`, `domain/src/reputation.rs`, `game/src/panels/reputation.rs` | None. Only this game has it; see [The name of a district](IDN02_REPUTATION.md) |
| Clusters of firms | `city/src/economy/clusters.rs`, `game/src/panels/clusters.rs` | None. Only this game has it; see [Clusters of firms](IDN01_CLUSTERS.md) |
| What a city is known for | `city/src/specialties.rs`, `city/src/city/specialties.rs`, `domain/src/specialties.rs`, `game/src/panels/specialties.rs` | None. Only this game has it; see [What a city is known for](IDN04_SPECIALTIES.md) |
| Petitions of firms | `city/src/appeals.rs`, `city/src/city/appeals.rs`, `domain/src/appeals.rs`, `game/src/panels/appeals.rs` | None. Only this game has it; see [Petitions of firms](POL04_FIRMS.md) |
| People who leave because of stress | `city/src/leaving.rs`, `city/src/city/leaving.rs`, `domain/src/leaving.rs`, `game/src/panels/stress.rs` | None. Only this game has it; see [Household stress](SOC04_STRESS.md) |
| Counselors | `city/src/counselors.rs`, `city/src/city/counselors.rs`, `domain/src/counselors.rs`, `game/src/panels/counselors.rs` | None. Only this game has it; see [Counselors](HLT05_COUNSELORS.md) |
| Chronicle | `city/src/chronicle.rs`, `city/src/city/chronicle.rs`, `domain/src/chronicle.rs`, `game/src/panels/chronicle.rs` | None. Only this game has it; see [Chronicle](HIS04_CHRONICLE.md) |
| Public hearings | `city/src/hearings.rs`, `city/src/city/hearings.rs`, `domain/src/hearings.rs`, `game/src/panels/hearings.rs` | None. Only this game has it; see [Public hearings](LAW01_HEARINGS.md) |
| Research at the college | `city/src/research.rs`, `city/src/city/research.rs`, `domain/src/research.rs`, `game/src/inspect/college.rs` | None. Only this game has it; see [Research](EDU03_RESEARCH.md) |
| Seasons for visitors | `city/src/seasons.rs`, `city/src/city/seasons.rs`, `game/src/panels/seasons.rs` | None. Only this game has it; see [Seasons](TOU04_SEASONS.md) |
| Culture and traditions | `city/src/culture.rs`, `city/src/city/culture.rs`, `domain/src/culture.rs`, `game/src/panels/culture.rs` | None. Only this game has it; see [Culture](LIF02_CULTURE.md) |
| Credit history | `city/src/credit_history.rs`, `city/src/city/credit_history.rs`, `domain/src/credit_history.rs`, `game/src/panels/credit_history.rs` | None. Only this game has it; see [Credit history](GOV05_CREDIT_HISTORY.md) |
| Early warning of the flu | `city/src/flu.rs`, `city/src/city/flu.rs`, `game/src/panels/flu.rs` | None. Only this game has it; see [Early warning](HLT06_EARLY_WARNING.md) |
| Advertising for the city | `city/src/advertising.rs`, `city/src/city/advertising.rs`, `domain/src/advertising.rs`, `game/src/panels/advertising.rs` | None. Only this game has it; see [Advertising](IDN03_ADVERTISING.md) |
| Bargaining with the region | `city/src/grants.rs`, `city/src/city/grants.rs`, `game/src/panels/grants.rs` | None. Only this game has it; see [Bargaining](POL07_BARGAINING.md) |
| Crowds of visitors | `city/src/crowds.rs`, `city/src/city/crowds.rs`, `city/src/hotels.rs`, `game/src/panels/crowds.rs` | None. Only this game has it; see [Crowds](TOU05_CROWDS.md) |
| Deadlines for permits | `city/src/deadlines.rs`, `city/src/city/deadlines.rs`, `domain/src/deadlines.rs`, `game/src/panels/deadlines.rs` | None. Only this game has it; see [Deadlines](LAW06_DEADLINES.md) |
| Skilled newcomers | `city/src/city/recruiting.rs`, `city/src/college.rs`, `game/src/panels/recruiting.rs` | None. Only this game has it; see [Skilled newcomers](EDU04_RECRUITING.md) |
| Apprentices | `city/src/city/apprentices.rs`, `city/src/college.rs`, `game/src/panels/apprentices.rs` | None. Only this game has it; see [Apprentices](ECO05_APPRENTICES.md) |
| Ground water and deep wells | `city/src/groundwater.rs`, `city/src/city/groundwater.rs`, `domain/src/groundwater.rs`, `game/src/panels/groundwater.rs` | None. Only this game has it; see [Ground water](ENV03_GROUNDWATER.md) |
| Ramps and lifts | `city/src/step_free.rs`, `city/src/city/step_free.rs`, `domain/src/step_free.rs`, `game/src/panels/step_free.rs` | None. Only this game has it; see [Ramps and lifts](SOC03_STEP_FREE.md) |
| Building code | `city/src/city/building_code.rs`, `city/src/reconstruction.rs`, `game/src/panels/earthquakes.rs` | None. Only this game has it; see [Building code](RSK03_BUILDING_CODE.md) |
| Groups of neighbors | `city/src/community.rs`, `city/src/city/community.rs`, `domain/src/community.rs`, `game/src/panels/community.rs` | None. Only this game has it; see [Groups of neighbors](SOC06_COMMUNITY.md) |
| School buses | `city/src/attendance.rs`, `city/src/coverage.rs`, `game/src/panels/attendance.rs` | None. Only this game has it; see [School buses](EDU06_SCHOOL_BUSES.md) |
| Family doctors | `city/src/city/family_doctors.rs`, `domain/src/family_doctors.rs`, `game/src/panels/family_doctors.rs` | None. Only this game has it; see [Family doctors](HLT01_FAMILY_DOCTORS.md) |
| Fast internet | `city/src/city/internet.rs`, `domain/src/internet.rs`, `game/src/panels/internet.rs` | None. Only this game has it; see [Fast internet](UTL02_INTERNET.md) |
| Taxis | `city/src/city/taxis.rs`, `city/src/travel/mod.rs`, `domain/src/taxis.rs`, `game/src/panels/taxis.rs` | None. Only this game has it; see [Taxis](MOB01_TAXIS.md) |
| Cleaning dirty ground | `city/src/city/ground_cleaning.rs`, `domain/src/ground_cleaning.rs`, `game/src/panels/ground_cleaning.rs` | None. Only this game has it; see [Cleaning dirty ground](RES06_CLEAN_GROUND.md) |
| Research licences | `city/src/city/research_licences.rs`, `domain/src/research_licences.rs`, `game/src/panels/research_licences.rs` | None. Only this game has it; see [Licences for research](EDU04_RESEARCH_LICENCES.md) |
| Service tunnels | `city/src/city/service_tunnels.rs`, `domain/src/service_tunnels.rs`, `game/src/panels/service_tunnels.rs` | None. Only this game has it; see [Service tunnels](SUB05_SERVICE_TUNNELS.md) |
| Credits | `assets/register.json`, `game/src/panels/credits.rs` | None. Only this game has it; see [The register of pictures and libraries](ART05_ASSET_REGISTER.md) |
| Leased fields, timber | `city/src/fields.rs`, `city/src/woods.rs`, `city/src/city/land_use.rs`, `domain/src/fields.rs`, `domain/src/woods.rs`, `game/src/panels/fields.rs`, `game/src/panels/woods.rs` | None. Only this game has it; see [Leased fields and timber](RES01_FIELDS.md) |
| Plans for debts | `city/src/city/debt_advice.rs`, `domain/src/debt_advice.rs`, `game/src/panels/debt_advice.rs` | None. Only this game has it; see [Plans to pay debts back](REA02_DEBT_PLANS.md) |
| Rule on debt | `city/src/city/debt_rule.rs`, `domain/src/debt_rule.rs`, `game/src/panels/debt_rule.rs` | None. Only this game has it; see [A rule on debt](GOV04_DEBT_RULE.md) |
| Ground of tunnels | `city/src/digging.rs`, `game/src/panels/lines.rs` | None. Only this game has it; see [Tunnels and stations](SUB02_TUNNELS.md) |
| Numbers as tables | `game/src/tables.rs`, `web/src/save_files.rs` | None. Only this game has it; see [Numbers as tables](ANA06_TABLES.md) |
| Campaign for districts | `city/src/city/image_campaign.rs`, `domain/src/image_campaign.rs`, `game/src/panels/image_campaign.rs` | None. Only this game has it; see [A campaign for districts](IDN02_IMAGE_CAMPAIGN.md) |
| Wages for apprentices | `city/src/city/apprentice_wages.rs`, `domain/src/apprentice_wages.rs`, `game/src/panels/apprentice_wages.rs` | None. Only this game has it; see [Wages for apprentices](ECO05_APPRENTICE_WAGES.md) |
| Tax on wages | `city/src/city/wage_tax.rs`, `domain/src/wage_tax.rs`, `game/src/panels/wage_tax.rs` | None. Only this game has it; see [Tax on wages](ECO04_WAGE_TAX.md) |
| Loans of new firms | `city/src/city/loan_guarantees.rs`, `domain/src/loan_guarantees.rs`, `game/src/panels/loan_guarantees.rs` | None. Only this game has it; see [Loans of new firms](FIN04_LOAN_GUARANTEES.md) |
| Fire crews from other towns | `city/src/city/fire_aid.rs`, `domain/src/fire_aid.rs`, `game/src/panels/fire_aid.rs` | None. Only this game has it; see [Fire crews from other towns](CIV03_OUTSIDE_FIRE_AID.md) |
| Tax on cars | `city/src/city/car_tax.rs`, `domain/src/car_tax.rs`, `game/src/panels/car_tax.rs` | None. Only this game has it; see [Tax on cars](ENV02_CAR_TAX.md) |
| City radio | `city/src/city/city_radio.rs`, `domain/src/city_radio.rs`, `game/src/panels/city_radio.rs` | None. Only this game has it; see [City radio](MED01_CITY_RADIO.md) |
| Programs in parks | `city/src/city/park_programs.rs`, `domain/src/park_programs.rs`, `game/src/panels/park_programs.rs` | None. Only this game has it; see [Programs in parks](PUB01_PARK_PROGRAMS.md) |
| Warnings of disasters | `city/src/city/warnings.rs`, `domain/src/warnings.rs`, `game/src/panels/warnings.rs` | None. Only this game has it; see [Warnings](RSK01_WARNINGS.md) |
| Electric cars | `city/src/city/electric_cars.rs`, `domain/src/electric_cars.rs`, `game/src/panels/electric_cars.rs` | None. Only this game has it; see [Electric cars](HIS03_ELECTRIC_CARS.md) |
| Promises before elections | `city/src/promises.rs`, `city/src/city/promises.rs`, `domain/src/promises.rs`, `game/src/panels/promises.rs` | None. Only this game has it; see [Promises before elections](POL08_PROMISES.md) |
| Pipes, sewers and dirty ground | `city/src/lines.rs`, `city/src/soil.rs`, `domain/src/soil.rs`, `city/src/water.rs`, `city/src/sewage.rs` | None. Only this game has it; see [Pipes, sewers and dirty ground](UTL11_PIPES.md) |
| Heating | `city/src/heating.rs`, `city/src/city/heating.rs`, `domain/src/heating.rs`, `game/src/inspect/heating.rs` | None. Only this game has it; see [Heating](UTL11_HEATING.md) |
| Trees along streets | `city/src/street_trees.rs`, `city/src/city/street_trees.rs`, `domain/src/street_trees.rs`, `game/src/panels/street_trees.rs` | None. Only this game has it; see [Trees along streets](PUB01_STREET_TREES.md) |
| Bad times in the region | `city/src/slumps.rs`, `city/src/city/slumps.rs`, `game/src/panels/slumps.rs` | None. Only this game has it; see [Bad times in the region](REG05_SLUMPS.md) |
| Reserve fund | `city/src/reserve_fund.rs`, `city/src/city/reserve_fund.rs`, `domain/src/reserve_fund.rs`, `game/src/panels/reserve_fund.rs` | None. Only this game has it; see [Reserve fund](FIN02_RESERVE_FUND.md) |
| Medicines | `city/src/long_illness.rs`, `game/src/panels/medicines.rs` | None. Only this game has it; see [Medicines](HLT04_MEDICINES.md) |
| Opening hours | `city/src/nightlife.rs`, `city/src/city/nightlife.rs`, `domain/src/nightlife.rs`, `game/src/panels/nightlife.rs` | None. Only this game has it; see [Opening hours](LIF01_OPENING_HOURS.md) |
| Scarce goods in the region | `city/src/shortages.rs`, `city/src/city/shortages.rs`, `game/src/panels/shortages.rs` | None. Only this game has it; see [Scarce goods](ECO07_SHORTAGES.md) |
| A warmer climate | `city/src/weather.rs`, `city/src/city/difficulty.rs`, `game/src/panels/weather.rs` | None. Only this game has it; see [A warmer climate](ENV07_WARMING.md) |
| Taxes of other towns | `city/src/neighbors.rs`, `city/src/city/neighbors.rs`, `game/src/panels/neighbors.rs` | None. Only this game has it; see [Taxes of other towns](REG04_NEIGHBORS.md) |
| A board for water prices | `city/src/utility_board.rs`, `city/src/city/utility_board.rs`, `game/src/panels/utility_board.rs` | None. Only this game has it; see [A board for water prices](INS01_UTILITY_BOARD.md) |
| Help with water bills | `city/src/city/social_tariff.rs`, `domain/src/social_tariff.rs`, `game/src/panels/tariffs.rs` | None. Only this game has it; see [Help with water bills](UTL09_SOCIAL_TARIFF.md) |
| Tuition fees | `city/src/college.rs`, `city/src/city/college.rs`, `game/src/inspect/college.rs` | None. Only this game has it; see [Tuition fees](EDU02_TUITION.md) |
| Scholarships | `city/src/college.rs`, `city/src/city/college.rs`, `game/src/inspect/college.rs` | None. Only this game has it; see [Scholarships](EDU02_SCHOLARSHIPS.md) |
| Family allowance | `city/src/family_allowance.rs`, `city/src/city/family_allowance.rs`, `domain/src/family_allowance.rs`, `game/src/panels/family_allowance.rs` | None. Only this game has it; see [Family allowance](SOC01_FAMILY_ALLOWANCE.md) |
| Lights in parks | `city/src/city/park_lights.rs`, `game/src/panels/park_lights.rs` | None. Only this game has it; see [Lights in parks](PUB01_PARK_LIGHTS.md) |
| Rent assistance (only this game has that) | `city/src/rent_assistance.rs`, `city/src/city/rent_assistance.rs`, `city/src/homes.rs`, `domain/src/rent_assistance.rs`, `game/src/panels/rent_assistance.rs` | none |
| Rent limit (only this game has that) | `city/src/rent_limit.rs`, `city/src/city/rent_limit.rs`, `city/src/homes.rs`, `city/src/projects.rs`, `domain/src/rent_limit.rs`, `game/src/panels/rent_limit.rs` | none |
| Minimum wage | `city/src/city/minimum_wage.rs`, `city/src/homes.rs`, `domain/src/minimum_wage.rs`, `game/src/panels/minimum_wage.rs` | None. Only this game has it; see [Minimum wages](SOC01_MINIMUM_WAGE.md) |
| Long-term illness | `city/src/long_illness.rs`, `city/src/city/long_illness.rs`, `domain/src/long_illness.rs`, `game/src/panels/long_illness.rs` | None. Only this game has it; see [Long-term illness](HLT02_LONG_ILLNESS.md) |
| Justice | `city/src/justice.rs`, `city/src/city/justice.rs`, `domain/src/justice.rs`, `game/src/panels/justice.rs` | None. Only this game has it; see [Justice](LAW05_JUSTICE.md) |
| Going to school | `city/src/attendance.rs`, `city/src/city/attendance.rs`, `domain/src/attendance.rs`, `game/src/panels/attendance.rs` | None. Only this game has it; see [Going to school](EDU01_ATTENDANCE.md) |
| Heritage (only this game has that) | `city/src/heritage.rs`, `city/src/city/heritage.rs`, `city/src/redevelopment.rs`, `city/src/city/renewal.rs`, `domain/src/heritage.rs`, `game/src/inspect/heritage.rs` | none |
| Cities without money (only this game has that) | `city/src/rescue.rs`, `city/src/city/rescue.rs`, `city/src/bonds.rs`, `domain/src/rescue.rs`, `game/src/panels/rescue.rs` | none |
| Newspapers (only this game has that) | `city/src/press.rs`, `city/src/city/press.rs`, `city/src/opinion.rs`, `domain/src/press.rs`, `game/src/panels/press.rs` | none |
| What must be so in every city (only this game has that) | `city/src/invariants.rs`, `game/tests/played/properties.rs` | none |
| Why land is worth what it is, and the month of a household (only this game has that) | `city/src/city/renewal.rs`, `city/src/households.rs`, `game/src/inspect/land.rs`, `game/src/inspect/household.rs` | none |
| Household stress (only this game has that) | `city/src/stress.rs`, `city/src/city/stress.rs`, `game/src/panels/stress.rs` | none |
| Compensation for private buildings (only this game has that) | `city/src/compensation.rs`, `city/src/city/compensation.rs`, `game/src/preview.rs` | none |
| Evictions (only this game has that) | `city/src/evictions.rs`, `city/src/city/evictions.rs`, `city/src/households.rs`, `city/src/residents.rs`, `domain/src/evictions.rs`, `game/src/panels/evictions.rs` | none |
| Social mobility (only this game has that) | `city/src/mobility.rs`, `city/src/city/mobility.rs`, `city/src/households.rs`, `city/src/residents.rs`, `domain/src/mobility.rs`, `game/src/panels/mobility.rs` | none |
| Incomes, savings and poverty (only this game has that) | `city/src/wealth.rs`, `city/src/city/wealth.rs`, `city/src/households.rs`, `domain/src/wealth.rs`, `game/src/panels/wealth.rs`, `game/src/overlays/housing.rs` | none |
| Last months of households (only this game has that) | `city/src/household_months.rs`, `domain/src/people.rs`, `game/src/panels/household_months.rs` |
| Floods (only this game has that) | `city/src/floods.rs`, `city/src/city/floods.rs`, `domain/src/flood_barriers.rs`, `game/src/panels/floods.rs` | none |
| Air pollution and noise (only this game has that) | `city/src/spreading.rs`, `city/src/noise.rs`, `city/src/air.rs`, `city/src/city/air.rs`, `game/src/panels/air.rs`, `game/src/overlays/services.rs` | none |
| Sectors and equipment of firms (only this game has that) | `city/src/economy/sector_books.rs`, `city/src/economy/accounts.rs`, `domain/src/sectors.rs`, `game/src/panels/sectors.rs` | none |
| People hurt by disasters, and fires after earthquakes | `city/src/casualties.rs`, `city/src/city/casualties.rs`, `domain/src/casualties.rs`, `game/src/panels/casualties.rs` | None. Only this game has them; see [People hurt by disasters](RSK01_PEOPLE_HURT.md) |
| Inspections of buildings | `city/src/inspections.rs`, `city/src/city/inspections.rs`, `domain/src/inspections.rs`, `game/src/panels/inspections.rs` | None. Only this game has them; see [Inspections of buildings](LAW04_INSPECTIONS.md) |
| Fraud and oversight | `city/src/oversight.rs`, `city/src/city/oversight.rs`, `domain/src/oversight.rs`, `game/src/panels/oversight.rs` | None. Only this game has them; see [Fraud, scandals and oversight](POL06_OVERSIGHT.md) |
| Earthquakes (only this game has that) | `city/src/earthquakes.rs`, `city/src/city/earthquakes.rs`, `game/src/panels/earthquakes.rs`, `game/src/overlays/services.rs` | none |
| Cooling centers (only this game has that) | `city/src/cooling_centers.rs`, `city/src/city/heat_waves.rs`, `game/src/panels/weather.rs` | none |
| Flu (only this game has that) | `city/src/flu.rs`, `city/src/city/flu.rs`, `game/src/panels/flu.rs` | none |
| City news (only this game has that) | `game/src/news.rs`, `game/src/alerts.rs`, `web/src/hud.rs` | none |
| Goals (only this game has that) | `city/src/goals.rs`, `city/src/city/goals.rs`, `game/src/panels/goals.rs` | none |
| Undo and redo (only this game has that) | `game/src/undo.rs`, `web/src/city.rs`, `web/src/choices.rs` | none |
| Clear map colors (only this game has that) | `game/src/scene/palette.rs`, `game/src/scene/charts.rs`, `web/src/layers.rs` | none |
| City sounds (only this game has that) | `game/src/sound/`, `web/src/sound.rs` | none |
| Emissions, clean power and the climate agreement (only this game has that) | `domain/src/carbon.rs`, `city/src/carbon.rs`, `city/src/city/carbon.rs`, `game/src/panels/carbon.rs` | none |
| Wind and solar parks (only this game has that) | `city/src/renewables.rs`, `city/src/city/renewables.rs`, `city/src/batteries.rs`, `city/src/city/batteries.rs`, `game/src/inspect/source.rs`, `art/src/power_parks.rs` | none |
| Saves as files (only this game has that) | `game/src/save_files.rs`, `web/src/save_files.rs` | none |
| Save slots and autosave (only this game has that) | `game/src/slots.rs`, `web/src/slots.rs` | none |
| Difficulty and sandbox (only this game has that) | `domain/src/difficulty.rs`, `city/src/difficulty.rs`, `city/src/city/difficulty.rs`, `game/src/panels/difficulty.rs` | none |
| Search (only this game has that) | `game/src/search.rs`, `web/src/search.rs` | none |
| Keys and their list (only this game has that) | `game/src/keys.rs`, `web/src/map.rs`, `web/src/menu.rs` | none |
| Previews of edits (only this game has that) | `game/src/preview.rs`, `web/src/preview.rs` | none |
| Places to park, who has them, what they cost, and rules for kerbs | `city/src/parking.rs`, `city/src/city/parking.rs`, `domain/src/parking.rs` | `ParkingAuthoritySystem` and `deriveParkingFacilities` in `simulation/transportation/`, `advanceParking` in `SimulationCoreBase.ts` |
| Who goes to work and to shops, whether they walk, cycle, take transit or drive, and where they cross streets | `city/src/travel/`, `city/src/city/travel.rs`, `domain/src/travel.rs` | `simulation/mobility/`, `TripGenerationSystem.ts`, `MultimodalRoutingGraph.ts`, `JourneyPlanner.ts`, and `generalizedTravelCost` in `SimulationCoreBase.ts` |
| Crashes, road works and whatever else is in the way on streets, how streets wear down, and how long they take | `city/src/obstructions.rs`, `city/src/pavement.rs`, `city/src/city/streets.rs`, `domain/src/obstructions.rs` | `TransportationIncidentSystem` and `Transportation3RRuntime` in `TransportNetworkStore.ts`, `prepareTransportationRouting` and road works in `SimulationCoreBase.ts` |
| The whole tick: every system above and below in the order of the game | `city/src/city/tick.rs` | `runLegacyV7Tick` in `LegacySimulationCoreBase.ts` and the systems that `SimulationCore.ts` adds |
| Saving a city in the current format | `city/src/city/saving.rs`, `city/src/routing.rs`, `domain/src/compat/city_save.rs` | `serializeCore` in `save.ts` and the snapshots it takes |
| Design storms, on new worlds and saved cities | `flood.rs`, `city/src/city.rs` | `world/hydrology/FloodModel.ts` |
| Building and removing roads | `city/src/roads.rs` | `world/roads/RoadSystem.ts`, `data/roads.ts` |
| Zoning cells, and what a change of roads or zones does to the land | `city/src/zones.rs`, `city/src/city.rs` | `simulation/zoning/ZoningSystem.ts`, `buildRoad`, `paintZone` and `bulldozeAt` in `simulation/core/` |
| Zoning rules, and which buildings fit on a parcel | `city/src/zoning_rules.rs`, `city/src/massing.rs`, `city/src/building_types.rs` | `simulation/zoning/`, `BuildingMassingSystem.ts`, `data/buildings.ts`, `data/buildingTypologies.ts` |
| Lots, buildings on lots and parcels, bulldozing them | `city/src/lots.rs`, `city/src/buildings.rs` | `world/lots/LotSystem.ts`, `simulation/buildings/`, `reconcileCanonicalBuildingProjection` in `simulation/core/` |
| Power, water and wastewater, and building the plants | `city/src/utilities.rs`, `city/src/power.rs`, `city/src/lines.rs`, `city/src/flow.rs`, `city/src/water.rs`, `city/src/sewage.rs`, `city/src/road_groups.rs` | `simulation/utilities/UtilitySystem.ts`, `data/utilities.ts` |
| Service facilities: opening them, staff, wear and renewal, budgets, patients, waste sites | `city/src/services.rs`, `city/src/upkeep.rs`, `city/src/patients.rs`, `city/src/waste_sites.rs` | `simulation/services/ServiceFacilitySystem.ts`, `data/services.ts` |
| What buildings need from services and how likely they are to burn, how well services and schools reach them, and how good neighborhoods are | `city/src/service_demand.rs`, `city/src/coverage.rs`, `city/src/neighborhoods.rs` | `ServiceDemandSystem.ts`, `ServiceAccessibilitySystem.ts`, `EducationSystem.ts` and `NeighborhoodQualitySystem.ts` in `simulation/services/` |
| Bonds: what the city owes, the rate and the limit, and monthly payments | `city/src/bonds.rs`, `city/src/budget.rs` | None. Only this game has them; see [Municipal bonds](GOV02_BONDS.md) |
| Lower rates for old bonds | `city/src/city/refinancing.rs`, `city/src/bonds.rs` | None. Only this game has them; see [Lower rates for old bonds](GOV02_REFINANCING.md) |
| Grants from the region: offers, what the city has to reach, and paying back | `city/src/grants.rs`, `city/src/city/grants.rs`, `domain/src/grants.rs` | None. Only this game has them; see [Grants](GOV03_GRANTS.md) |
| Parks: building them, who walks to them, and what they are worth to homes | `city/src/parks.rs`, `city/src/land_prices.rs` | None. Only this game has them; see [Parks](PUB01_PARKS.md) |
| Hotels, the visitors who stay in them, their cars and what they spend | `city/src/hotels.rs`, `city/src/city/visitors.rs`, `domain/src/hotels.rs` | None. Only this game has them; see [Hotels and visitors](TOU01_HOTELS.md) |
| Festivals in parks, who comes and what they pay | `city/src/festivals.rs`, `city/src/city/festivals.rs`, `domain/src/festivals.rs` | None. Only this game has them; see [Festivals in parks](TOU03_FESTIVALS.md) |
| The stadium, its club, its matches and who watches them | `city/src/stadium.rs`, `city/src/city/stadium.rs`, `domain/src/stadium.rs` | None. Only this game has it; see [The stadium](TOU02_STADIUM.md) |
| The college, its courses and what graduates change | `city/src/college.rs`, `city/src/city/college.rs`, `domain/src/training.rs` | None. Only this game has it; see [The college](EDU02_COLLEGE.md) |
| Public libraries, their hours, who uses them and what they are worth | `city/src/libraries.rs`, `city/src/city/libraries.rs`, `domain/src/libraries.rs` | None. Only this game has them; see [Public libraries](LIF01_LIBRARIES.md) |
| Shelters, their beds and who can stay without a home | `city/src/shelters.rs`, `city/src/city/shelters.rs`, `domain/src/shelters.rs` | None. Only this game has them; see [Shelters](SOC02_SHELTERS.md) |
| Homes that the city owns, their rents and their upkeep | `city/src/public_homes.rs`, `city/src/city/public_homes.rs`, `domain/src/public_homes.rs` | None. Only this game has them; see [City homes](SOC05_PUBLIC_HOMES.md) |
| Petitions of residents and what they remember | `city/src/petitions.rs`, `city/src/city/petitions.rs`, `domain/src/petitions.rs` | None. Only this game has them; see [Petitions](POL04_PETITIONS.md) |
| Protests, the streets they close and talks | `city/src/protests.rs`, `city/src/city/protests.rs`, `domain/src/protests.rs`, `game/src/panels/protests.rs` | None. Only this game has them; see [Protests](POL05_PROTESTS.md) |
| Size and contrast of texts and panels | `game/src/reading.rs`, `web/src/reading.rs`, `web/workspace.css` | None. Only this game has them; see [Text size and contrast](UX05_READABLE_PANELS.md) |
| Calls for help, the vehicles that answer them, fires, crimes and patients, and collecting waste | `city/src/calls.rs`, `city/src/dispatch.rs`, `city/src/responders.rs`, `city/src/emergencies.rs`, `city/src/collection.rs`, `city/src/field_services.rs` | `ServiceDispatchSystem.ts`, `ServiceVehicleSystem.ts`, `IncidentSystem.ts` and `WasteCollectionSystem.ts` in `simulation/services/` |
| Reports on the services of districts, what to renew first, and closing landfills | `city/src/service_reports.rs` | `ServiceAccessibilitySystem.ts`, and `serviceProcurementQueue` and `decommissionEmptyLandfill` in `SimulationCore.ts` |
| Which homes people rent or buy, and when they move | `city/src/homes.rs`, `city/src/residents.rs` | `HousingTenureSystem.ts`, `HousingEconomics.ts`, `HousingRelocationSystem.ts` and `HousingChoiceSystem.ts` in `simulation/`, and `PopulationSystem.ts` |
| People and households: age, school, work, health, income, savings, debt, birth and death | `city/src/households.rs`, `city/src/people.rs`, `city/src/life.rs`, `domain/src/people.rs`; from older saves `city/src/old_people.rs`, `domain/src/households.rs` | `HouseholdRegistry` in `simulation/population/PopulationSystem.ts`, and `settleHouseholds`, `advanceLifeCycle` and `reconcileHouseholds` in `SimulationCoreBase.ts` |
| Businesses: opening, hiring, making goods, trading, failing and paying for it all | `city/src/economy/`, `domain/src/economy.rs` | `simulation/economy/`, `data/economy.ts` |
| Trucks that carry goods, and how full they make streets | `city/src/economy/trucks.rs`, `city/src/economy/orders.rs` | `FreightDemandSystem.ts` and `FreightVehicleSystem.ts` in `simulation/economy/` |
| Taxes, bills, demand, what people think of the city, rents, land prices and rules for builders | `city/src/taxes.rs`, `city/src/budget.rs`, `city/src/demand.rs`, `city/src/land_prices.rs`, `city/src/policy.rs`, `city/src/old_waste.rs` | `simulation/tax/`, `EconomySystem.ts`, `simulation/demand/`, `LandHousingMarketSystem.ts`, `DevelopmentPolicySystem.ts`, `simulation/garbage/`, and `evaluateCoreCityLoop` in `LegacySimulationCoreBase.ts` |
| What developers want to build, who wins a place, and which homes make way for larger ones | `city/src/projects.rs`, `city/src/developers.rs`, `city/src/redevelopment.rs`, `city/src/city/building.rs` | `DevelopmentFeasibilitySystem.ts`, `DeveloperMarketSystem.ts`, `RedevelopmentPressureSystem.ts` and `RedevelopmentExecutionSystem.ts` in `simulation/development/`, and `evaluateDevelopmentMarket` in `simulation/core/` |
| Who owns buildings and what they earn, permits, loans to build and to buy homes, rents and prices of single buildings, and what people get who have to leave | `city/src/property/`, `city/src/city/property.rs`, `domain/src/property.rs` | `PropertyMarketSystem.ts` in `simulation/development/`, `advanceRealEstate` and the building part of `SimulationCoreBase.ts` in `simulation/core/` |
| How buildings age and are renovated or used for something else, what land is worth and who owns it, and which parcels are worth more together | `city/src/wear.rs`, `city/src/renovation.rs`, `city/src/best_use.rs`, `city/src/property/land.rs`, `city/src/city/renewal.rs` | `BuildingLifecycleSystem.ts`, `RenovationSystem.ts`, `HighestBestUseSystem.ts`, `SiteAssemblySystem.ts`, `PropertyMarketSystem.ts`, and `UrbanFabricLiveLoop` in `SimulationCore.ts` |
| The city's money and its ledger | `city/src/treasury.rs` | `simulation/treasury/TreasurySystem.ts` |
| Budget, transit, economy, homes, finance, climate and policy panels, the top bar and alerts | `game/src/panels/`, `game/src/alerts.rs` | `ui/`, and the panels in `app/GameApp.ts` and `main.ts` |
| The Inspector and its forms, and what journeys would take | `game/src/inspect/` | `ui/Inspector.ts`, `ui/ParcelInspector.ts`, parts of `app/GameApp.ts` |
| What tools do, cost and answer | `game/src/tools.rs` | `ui/ToolController.ts`, `app/GameApp.ts` |
| Data views of the map and their legends | `game/src/overlays/`, `game/src/scene/charts.rs` | the overlay layers in `rendering/` |
| The map: ground, streets, buildings, vehicles, people, lights, cranes and the camera | `game/src/scene/` | `rendering/gpu/`, `rendering/isometric/`, `rendering/assets/` and the vehicle renderers |
| Looks that differ, lanes and turns of vehicles, building sites that grow, and buildings that are finished, torn down, replaced or renovated | `game/src/scene/{look,extras,rides,works}.rs`, `game/src/scene/show/lively.rs` | none |
| Day and night: the time of day, how light it is, and what shines after dark. It follows the ticks of a city and is not saved. The page keeps the choice to always have day, and layers are always shown by day | `game/src/scene/daylight.rs`, `web/src/gl.rs` | none |
| The models and paint of the map's rendered pictures. Blender renders them, through a short Python file | `art/src/` | none; see [the asset bible](art/ASSET_BIBLE.md#rendered-sheets) |
| New cities: the starter city, the populated city, Mountain Valley and maps that players import | `city/src/city/founding.rs` | `createStarterCity`, `createLivingCity` and the constructor of `SimulationCore.ts` |
| Maps that ship with the game | `city/src/maps.rs` | none |
| The page: buttons, keyboard, mouse, menus, lessons, saves in the browser, and WebGL | `web/` | `main.ts`, `app/GameApp.ts`, `ui/`, `rendering/gpu/GpuWorldRenderer.ts` |
| Seeded random streams | `random.rs` | `simulation/core/SeededRandom.ts`, `simulation/kernel/RandomStreamRegistry.ts` |

## Comparison with the old game, 2026-12-22

Until TypeScript was removed, `npm run prism:test` played both games side by side. Whole cities
were the same after every one of 28,000 ticks in 40 towns, with all systems, tools, texts, saves
and 8,400 pictures. Another 180,000 ticks in 300 towns with other edits were also the same. Each
system was compared on its own as well, on thousands of random towns, maps, polygons and damaged
saves. Of about 1,700 mistakes that were planted in Rust, the comparison noticed most. The rest
were mainly exact ties, allowances for rounding, and cases that no town reached.
`git show 0926cf72:docs/PRISM_RUST.md` has every figure and what was not covered.
