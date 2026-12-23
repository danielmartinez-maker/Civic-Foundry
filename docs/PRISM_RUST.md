# Prism in Rust

The game that players run is written in Rust, in `engine/prism/`. The TypeScript game under
`src/` is its reference. `npm run prism:test` compares the two, so a gameplay change goes
into both until TypeScript is removed.

`npm run build` puts the Rust game in `dist/`, and `npm run build:typescript` the reference.
The page keeps cities under the same names in the browser, so players keep theirs.
`node --experimental-strip-types scripts/prism/credit.mjs city.json` prints the municipal
operating credit of a save, after `npm run prism:build`.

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

## Ported

Everything here matches the game exactly where it has been compared. Gaps are
marked in the table or under Evidence.

| System | Rust, in `engine/prism/world/src/` unless shown | TypeScript, in `src/` |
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
| Parcel split, merge, easement and right of way | `domain/src/cadastre/` | `world/cadastre/CadastralMutationSystem.ts` |
| Combining polygons: union, intersection, difference | `domain/src/clipper/` | the `clipper2-ts` package |
| Junctions, carriageways, turns and banned left turns | `city/src/network.rs` | `simulation/transportation/` (adapters and `TurnMovementBuilder.ts`) |
| Finding routes, with and without turns | `city/src/routes.rs` | `simulation/traffic/PathfindingSystem.ts`, `simulation/transportation/MovementAwarePathfindingSystem.ts` |
| Planning ways with the time in mind, and taking another way on the road | `city/src/planner.rs`, `divert` in `traffic.rs`, `economy/trucks.rs` and `responders.rs`, `stroll` in `travel/mod.rs` | `RoutePlanner` in `simulation/traffic/PathfindingSystem.ts`, `divertVehicles` in the systems of cars, trucks and service vehicles, `strollPlanner` in `SimulationCoreBase.ts` |
| Vehicles that wait at junctions, stops and traffic signals | `city/src/junctions.rs`, `city/src/signals.rs` | `IntersectionControlSystem` in `simulation/traffic/IntersectionSystem.ts` |
| Cars on their way, and how full streets are | `city/src/traffic.rs`, `city/src/congestion.rs` | `TrafficSystem.ts` and `TrafficAnalytics.ts` in `simulation/traffic/` |
| Public transport: stops, lines, depots, vehicles and the people who wait and ride | `city/src/transit/`, `city/src/city/transit.rs`, `domain/src/transit.rs` | `simulation/transit/`, `data/transit.ts` |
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
| Power, water and wastewater, and building the plants | `city/src/utilities.rs`, `city/src/power.rs`, `city/src/water.rs`, `city/src/sewage.rs`, `city/src/road_groups.rs` | `simulation/utilities/UtilitySystem.ts`, `data/utilities.ts` |
| Service facilities: opening them, staff, wear and renewal, budgets, patients, waste sites | `city/src/services.rs`, `city/src/upkeep.rs`, `city/src/patients.rs`, `city/src/waste_sites.rs` | `simulation/services/ServiceFacilitySystem.ts`, `data/services.ts` |
| What buildings need from services and how likely they are to burn, how well services and schools reach them, and how good neighborhoods are | `city/src/service_demand.rs`, `city/src/coverage.rs`, `city/src/neighborhoods.rs` | `ServiceDemandSystem.ts`, `ServiceAccessibilitySystem.ts`, `EducationSystem.ts` and `NeighborhoodQualitySystem.ts` in `simulation/services/` |
| Calls for help, the vehicles that answer them, fires, crimes and patients, and collecting waste | `city/src/calls.rs`, `city/src/dispatch.rs`, `city/src/responders.rs`, `city/src/emergencies.rs`, `city/src/collection.rs`, `city/src/field_services.rs` | `ServiceDispatchSystem.ts`, `ServiceVehicleSystem.ts`, `IncidentSystem.ts` and `WasteCollectionSystem.ts` in `simulation/services/` |
| Reports on the services of districts, what to renew first, and closing landfills | `city/src/service_reports.rs` | `ServiceAccessibilitySystem.ts`, and `serviceProcurementQueue` and `decommissionEmptyLandfill` in `SimulationCore.ts` |
| How many people live in the city, which homes they rent or buy, and when they move | `city/src/homes.rs`, `city/src/residents.rs`, `domain/src/households.rs` | `HousingTenureSystem.ts`, `HousingEconomics.ts`, `HousingRelocationSystem.ts` and `HousingChoiceSystem.ts` in `simulation/`, and `PopulationSystem.ts` |
| Households: income, savings, debt, children, age and death | `city/src/households.rs` | `HouseholdRegistry` in `simulation/population/PopulationSystem.ts`, and `settleHouseholds`, `advanceLifeCycle` and `reconcileHouseholds` in `SimulationCoreBase.ts` |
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
| Looks that differ, lanes and turns of vehicles, building sites that grow, and buildings that are finished, torn down, replaced or renovated | `game/src/scene/{look,extras,rides,works}.rs`, `game/src/scene/show/lively.rs` | none; see [below](#what-only-the-rust-map-shows) |
| The models and paint of the map's rendered pictures. Blender renders them, through a short Python file | `art/src/` | none; see [the asset bible](art/ASSET_BIBLE.md#rendered-sheets) |
| New cities: the starter city, the populated city and maps that players import | `city/src/city/founding.rs` | `createStarterCity`, `createLivingCity` and the constructor of `SimulationCore.ts` |
| The page: buttons, keyboard, mouse, menus, lessons, saves in the browser, and WebGL | `web/` | `main.ts`, `app/GameApp.ts`, `ui/`, `rendering/gpu/GpuWorldRenderer.ts` |
| Seeded random streams | `random.rs` | `simulation/core/SeededRandom.ts`, `simulation/kernel/RandomStreamRegistry.ts` |

The world is ported, except for scenario options that only tests use: custom borders,
and set heights, soils, groundwater, pollution and water. No screen in the game offers
them. Port them if one ever does. Heat, green
corridors and paving previews are told which cells have roads and buildings, because
those are still in TypeScript. Terrain editing covers the ground itself. Checking for
roads and buildings in the way, and paying, stay in `SimulationCore.ts` until those
systems move.

Roads, zones, parcels, buildings, utilities, services, calls, junctions, cars, parking,
public transport, residents, businesses, owners, land, loans and money are held in Rust once a city
is loaded, and change together or not at all. Zoning rules of single parcels are kept too, but
Rust cannot change them.

Rust refuses saves with a service off the map, of an unknown kind or in another
department than its kind has. The game loads those. It also refuses saves where a vehicle
is listed twice at junctions or came at part of a tick, and saves where the streets of a
car's or a service vehicle's trip do not follow each other or turn back. The same goes for calls and vehicles
that contradict each other, such as two vehicles for one call. Rust also refuses saves where
the people in homes and without one do not add up to the population. The game finds homes
for the rest. The same goes for trucks that are past the end of their route or do not carry
what they should, transit vehicles without a next stop, places to park that the game would
name otherwise, gateways away from the edge of the
map, firms with more jobs than their building has, and land sold at a tick too large to
count exactly.

### What only the Rust map shows

The game draws more than its reference. `Show::rich()` has more designs of buildings, colors
that differ from house to house, vehicles that keep to their lane and turn in 16 directions,
avenues with two lanes each way, plants and trees between them, and streets that narrow where
a smaller one joins, beaches and water that gets deeper, rock that ends in grass, people with real steps, building sites that grow without steps, scaffolds, and short scenes
when a building is finished, torn down or replaced. None of this changes the city: it only
reads it, and what it shows at a tick depends on that tick and on names, never on chance.

`Show::default()` still draws what the reference draws, and `npm run prism:test` compares
that one. Rust tests check that both have the same objects, vehicles and people, apart from the trees
on avenues. The page
itself always uses `Show::rich()`. Players who ask their system for less motion see
building sites and scaffolds stand still, and no short scenes.

Not ported yet:

- The checks that no water got lost (`validateWaterSupply` and `validateWastewater`).
- Deleting a stop. The game can (`removeStop`), but only takes stops off lines.
- Joining parcels because they are worth more together. The game works out which ones, as
  Rust does, but nothing in the game joins them yet (`executeSiteAssembly`).

## Evidence, 2026-12-22

- 69 worlds, 24 saved cities, 1,500 more district maps, 1,371 storms and
  91,844,524 values were identical, bit for bit. Both versions rejected the same
  12 bad storms and 112 broken saves. The saved cities include reshaped ground, V34
  saves, and drainage that differs from what the ground would give.
- 1,600 random jobs on 40 maps, new, saved and from before generated ground, gave
  the same price, ground and drainage. Both refused the same 760, for the same
  reasons. Not covered: amounts too large to count exactly, which needs cells
  kilometers wide, and running out of revisions.
- 52,043 questions about climate and surveys, over every cell of 40 maps, had the same
  answers. Not covered: watersheds that end inland, because no map has one.
- 305 imported maps, from flat to mountainous and dry to flooded, gave the same world
  or the same refusal. 167 were refused, and every reason came up.
- Random changes of roads and zones in 30 towns and a living city, with money coming in
  and running out and the ground being reshaped, gave the same roads, zones, parcels, land
  history and ledger after every step. 350 roads were built and 652 refused, 450 areas
  zoned, and 248 cells cleared. Every reason to refuse came up. Facilities, stops, depots,
  buildings, split parcels, owners and easements were added along the way. Lots, buildings
  and the buildings that fit on a parcel were the same too, also on turned, mirrored and
  stretched parcels.
- On 60 more streets, with split parcels, land deals and several buildings of one kind to a
  parcel, everything was bulldozed a cell at a time: 1,713 clearings, with the same lots
  and buildings after each.
- 4,320 passes of the utilities in 240 towns had the same power, water and wastewater for
  every building and plant, at all times of the year. In between, plants were built, cut
  off, moved and drained, and roads joined and cut. Every status, source and reason to
  refuse came up, but untreated sewage only 9 times.
- 4,800 rounds of services in 60 towns had the same staff, condition, capacity, patients,
  waste, budgets and renewal prices. In between, facilities opened, wore down and were
  renewed, budgets and the number of residents changed, and patients and waste came in.
  Every reason to refuse came up. So did the same towns saved as V10, V11 and V28.
- 360 random street networks, some with banned turns and changed roads, had the same
  junctions, streets and turns. Of 8,640 trips on empty and busy roads, 3,768 had a
  route, the same one with the same cost, and 4,872 had none on both sides. Not covered:
  streets that cost nothing, because the game never has any.
- 3,600 rounds at the junctions of 60 towns let the same vehicles through and left the same
  queues. In between, streets were built, removed and built again, stops became signals and
  back, signals were timed, and emergency vehicles came. So did the same towns saved as V9
  and V23.
- 12,500 ticks of cars in 50 towns, from quiet to jammed, had the same cars in the same
  places, the same finished trips, and the same speed on every street. In between, streets
  were built and removed under them, pedestrians crossed, and towns were saved and loaded.
- 1,200 times, the services of 80 towns were measured with random needs and traffic. Every
  building had the same needs, fire risk, access, schooling and quality. In between,
  buildings went, budgets changed, streets closed, and towns were saved and loaded.
- 12,000 ticks in 40 towns gave the same calls, vehicles, fires, waste and queues. Between
  ticks, buildings and roads went, crashes closed streets, facilities were built, renewed
  and paid differently, and towns were saved and loaded. The game remembers routes of
  service vehicles for ten ticks and does not save them. The comparison empties that memory
  each tick, because Rust has none.
- In 120 towns with many landfills, the same ones closed and the others were refused for the
  same reasons. The reports on districts and renewals were the same before and after. Not
  compared: districts of old saves that lack the access of a department, until services are
  measured again. The game leaves that department out, and Rust counts it as reached.
- 3,600 rounds of people in 60 towns gave the same homes, moves, rents people can afford,
  savings, debt, births and deaths. In between, people came and left, homes were torn down
  and built, prices changed, and towns were saved and loaded, also as V11. While the game
  loads a save that old, it forms households twice and counts them twice. The comparison
  leaves that out.
- 3,200 rounds of finances in 80 towns gave the same taxes, bills, demand, rents, land prices,
  residents and money. In between, tax rates, rules and what landlords ask changed, cities
  could not pay, and towns were saved and loaded. Rust refused the same ten broken saves.
- 3,600 auctions in 60 towns gave the same plans, bids, winners, homes to replace,
  buildings and people. In between, buildings opened and went, money came back, taxes and
  rules changed, permits and builders ran out, and towns were saved and loaded, also as
  V11, V14 and V21. Every 50 ticks, land sales, rents and loans were settled, and owners,
  listings, permits, mortgages and building loans were the same. Rust refused the same 339
  broken saves.
- 720 years of buildings and land in 60 towns gave the same wear, renovations, new uses,
  owners and land values, and the same best use for every building. In between, buildings
  went, some were empty, floods came, and towns were saved and loaded. Keeping, renovating,
  converting, replacing and joining each came out best somewhere. The game works out prices
  in its city round and uses them until the next one. The comparison works them out just
  before each year instead, because Rust does.
- 120,000 ticks of business in 60 towns gave the same firms, goods, orders, trucks, jobs and
  money. In between, 292 firms opened and 242 closed, buildings and roads went, trucks and
  the ways out of town were lost, and towns were saved and loaded, also as V11.
  Rust refused the same 47 broken saves as the game, and seven that the game loads.
- 30,000 ticks of public transport in 60 towns gave the same lines, vehicles, passengers,
  fares, delays, depots and repairs. In between, stops, depots and lines were added and
  changed, streets were built, cut and jammed, and towns were saved and loaded, also as V11.
  Both refused the same broken saves. The comparison forgets routes each tick, as with calls.
  People were sent on random journeys here, so that all lines are busy.
- 42,000 ticks of parking in 60 towns gave the same places, prices, search times and cars in
  them, while kerb rules, meter rates, streets and buildings changed and towns were saved and
  loaded, also as V24. Both refused the same broken saves. The businesses above now unload at
  the same bays.
- 70,000 ticks of travel in 100 towns gave the same trips, choices, routes, waits, crossings
  and costs, together with the same cars, transit, parking and businesses that follow from
  them. In between, streets were jammed, closed, built and cut, lines were added, and towns
  were saved and loaded. Both refused the same 35 broken saves. There is one difference on
  purpose. When the game takes back an edit, it forgets who walked and cycled lately, which
  it shows on the map. Rust keeps it. Few towns have someone who has to take another way
  than the rest because of a steep path to a stop.
- 28,000 ticks of heavy traffic in 40 towns gave the same crashes, worn streets, road works,
  calls for help and times that streets take. In between, streets were made as new, built and
  cut, other things were in the way, and towns were saved and loaded. Every reason to refuse
  road works or new asphalt came up, and the ways around closed streets were the same. Both
  refused the same 42 broken saves. The traffic, calls, businesses and travel above now have
  real crashes and road works too, which the comparison made up before. There is one
  difference on purpose. When the game takes back an edit, it works out the traffic again at
  once. Rust does that at the next tick, as the game also does.
- 28,000 whole ticks in 40 towns gave the same city, with nothing told to Rust from outside.
  In between, players built, cleared and zoned land, opened facilities and stops, changed
  taxes, budgets and policies, started road works, and saved and loaded. Four towns ran for
  2,500 ticks. Another 180,000 ticks in 300 towns with other random edits were also the
  same. Two things are done before each comparison. The game may use a route for up to ten
  ticks after streets have changed, so its routes are forgotten. And when it takes back an
  edit, it measures congestion again halfway through a tick's work, which slightly changes
  the journeys after it, so that is undone. In Rust a refused edit changes nothing.
- 420 saves of 60 towns, in the current format and six older ones, held the same after Rust
  loaded and saved them as after the game did. The game could load what Rust wrote and saved
  the same again. The save is also compared after each of the 28,000 whole ticks above, and
  in 24 cities on every kind of map. Whenever those towns are saved and loaded, both go on
  from the save that Rust wrote. There are two differences on purpose. Rust also saves that a
  new line of public transport has never run, which the game leaves out until it does. And in
  a save from before V10, Rust notes the current tick for crashes at once.
- After each of those 28,000 ticks, the panels, the Inspector, alerts, and what journeys,
  loans, road works and other choices would bring showed the same text in both. Tools
  answered and cost the same, also when they refused. Three sets of 40 towns were compared,
  84,000 ticks in all. There was one mistake to correct. The game picks between suppliers
  that cost nearly the same by adding up the way again, and Rust did not, so in one town a
  truck went elsewhere. The comparison of businesses now has streets with such tiny
  differences and fails if this mistake comes back.
- 8,400 pictures of the map in each set had the same ground, streets, buildings, vehicles,
  people, lights and data views in the same places, with the camera moved, zoomed and
  turned. The comparison is of what to draw, before the graphics card draws it.
- 20 new cities were the same at first and 60 to 600 ticks later: the starter city, the
  populated city, one on each kind of map and 12 on imported maps.
- The page was compared with the TypeScript one in a browser. On a city after 600 ticks,
  all panels, 24 places in the Inspector and every data view had the same text, as did
  about 80 steps of play with tools, taxes, lines, policies, saves and lessons. Keys, the
  order of the Tab key and imported maps also worked the same. Of the pictures, about 7 of
  1.3 million pixels differed.
- 2,040 random clicks, choices and entries in the Inspector and panels of three cities, with
  time passing, showed the same text and led to the same saves. They include road works,
  turns, signals, curbs, earthworks and new terms for mortgages. Overhauls of service
  buildings did not come up.
- Different on purpose: the operating credit always shows, a tax of 7% is no longer written
  as 7.000000000000001%, a save that cannot be opened gets a plain message, parts of the
  Inspector are filled when they are opened, a district report is brought up to date when its
  choices change, residents show their age of today instead of when they were first looked
  at, and the pathfinding debug row is gone.
- On a busy city, a frame takes about half as much script time as before.
- Eleven deliberate mistakes in terrain editing, 18 in climate and surveys, 10 in imports,
  14 in roads and money, 15 in streets and routes, 26 in changes of the land, 41 in lots
  and buildings, 37 in utilities, 43 in services, 42 in junctions, 49 in cars and 54 in how
  services reach buildings each make the comparison or a Rust test fail. Two more in
  utilities, one in services, one in cars and four in how services reach buildings change
  nothing. Two allowances for
  rounding in services and eleven more in lots and buildings are not noticed. Seven of the
  eleven are allowances for rounding or limits that another limit comes before. The others
  are the storey height, a tie between parcels that do not overlap, zoning that setbacks
  make stricter on a parcel with an older building, and keeping an owner whose building
  still stands, which could only be seen in a save when that was tried.
- Of 107 deliberate mistakes in calls, vehicles, emergencies and waste, 84 make the
  comparison fail, as do 31 of 45 in the reports on districts and renewals. The other 37 are
  not noticed. Many are extra checks and allowances for rounding, but others are cases that
  the random towns never reach, such as a truck that brings waste to a facility which has
  just closed.
- Of 108 in homes, residents and households, 77 make the comparison fail and 31 are not
  noticed. Most of those are allowances for rounding, limits that the towns never reach, and
  numbers about a building that no longer exists.
- Of 168 in businesses, goods and trucks, 144 make the comparison fail and 24 are not
  noticed. Among the 24 are exact ties, checks on broken saves, and cases that the random
  towns never reach, such as an order that is sent again after its truck was lost.
- Of 110 in finances, 100 make the comparison fail and 10 are not noticed: exact ties,
  limits that the towns never reach, and the usual rules for saves without any.
- Of 128 in what developers build and which homes go, 96 make the comparison fail and 32
  are not noticed. Most of those are exact ties, checks on broken saves, and the usual
  developers of a save without any, who never build in the comparison.
- Of 123 in owners, permits and loans, 100 make the comparison fail and 23 are not noticed.
  Most of those are exact ties, limits that the towns never reach, and checks on broken
  saves. One matters: how many of those who have to leave have little money makes no
  difference in the random towns, so that rule is not really tested.
- Of 110 in aging, renovation and land values, 89 make the comparison fail and 21 are not
  noticed. Most of those are exact ties, checks on broken saves, and rules that the game
  never reaches: nobody spends more on upkeep than a building needs, so no upkeep ever
  makes one better.
- Of 19 in saving and junctions that a comparison of freshly loaded saves missed, whole ticks
  notice 10. Of 9 in calls, vehicles and streets that were tried again the same way, they
  notice 2. The rest are still not noticed.
- Of 107 in public transport, 93 make the comparison fail and 14 are not noticed. Most of
  those are exact ties and checks on broken saves. One is a gap in the comparison: it always
  sets how often a new line runs, so what a line does before that is not tested.
- Of 57 in parking, 55 make the comparison fail. The other two are an exact tie and the
  largest number that a save can have.
- Of 118 in travel, 104 make the comparison fail and 14 are not noticed. It was 88 at first,
  because every home had the usual mix of households. Most of the 14 are exact ties and
  allowances for rounding. One is a gap: no journey here ends at a full car park, so that
  nobody drives there then is not tested.
- Of 109 in crashes, worn streets and road works, 83 make the comparison fail and 26 are
  not noticed. Many of those are exact ties and checks on broken saves. Others are cases
  that these towns never reach, such as calls to a facility that is gone. The comparison of
  whole ticks was not part of this count.
- Deliberate mistakes in rounding, neighbour order, channel distance, the random
  stream and shared district borders each make the comparison fail.
- **Not covered:** retrying or rejecting a district split. Rectangular maps never
  need it. Test this when custom scenario borders are ported.

For saves and parcels, [Current save integration](prism/CURRENT_SAVE_INTEGRATION.md)
lists what is compared.

Parcel edits are compared by making random edits to small cities, 60 each. The
default run covers 12 cities. A run over 600 cities was also identical: 36,000
edits, with the same parcels and the same reasons for refusing. To repeat it,
build the inspector and set `PRISM_PARCEL_CITIES=600`.

New blocks and parcels were identical for 3,000 random towns of up to 24 × 24 cells,
with streets, stray roads, water and enclosed holes (`PRISM_TOWN_PLANS`, 400 by
default).

The polygon code is a port of Clipper2, which the game uses, and is compared with
it directly. 160,000 random cases with crossing, touching and nearly flat shapes
were identical (`PRISM_POLYGON_CASES`, 10,000 by default). In 17 of them Clipper2
**never finishes** and would hang the game. Rust refuses those with
`polygons-too-tangled`. It takes an outline that folds back along its own line, and
no tool in the game lets a player draw one. Check for it before adding a tool that
does. Growing and shrinking polygons (`offsetPolygon`) is not ported, and the game
does not call it.

Median of 60 runs, Node 22.24.0, cloud development machine:

| Work | Map | TypeScript | Rust holding the world | Faster |
| --- | --- | ---: | ---: | ---: |
| Storm | Starter, 120 × 72 | 2.84 ms | 0.26 ms | 10.7x |
| Storm | Generated, 400 × 400 | 69.26 ms | 7.39 ms | 9.4x |
| Storm | Mosaic, 400 × 400 | 71.70 ms | 8.61 ms | 8.3x |
| Generate a whole world | 120 × 72 | 42.56 ms | 6.07 ms | 7.0x |
| Generate a whole world | 400 × 400 | 827.90 ms | 117.47 ms | 7.0x |

Storm times include copying the result back to JavaScript. Generation times leave
the world in Rust. The [flood trial](PRISM_FLOOD_TRIAL.md) showed only 1.3 to 1.5
times when the game's objects had to be converted for each storm, so data moves
before calculations do.

## Played cities

`engine/prism/game/tests/played` checks Rust without TypeScript. It opens the same city in all
27 save formats, refuses 785 damaged saves that the comparison made, and plays 19 cities at
random. Every 60 ticks, fingerprints of the save, the panels, the Inspector, the data views and
the picture must equal those in `game/tests/futures.txt`. `played/main.rs` says how to record
them again when a change is meant to alter them.

## Commands

Install Rust with [rustup](https://rustup.rs). The version is pinned in
`engine/prism/rust-toolchain.toml`.

- `npm run prism:test`: formatting, lint, Rust tests and the exact comparison.
- `npm run prism:bench`: the speed table.

## Rules for the Rust code

- Keep the TypeScript order of operations, including the order cells are visited.
- Use `js_math` for min and max, and `js_number` for `toFixed`. Rust's versions
  treat "not a number", negative zero and ties differently.
- Take `sin`, `cos`, `exp`, `log1p`, `atan2`, `hypot` and `pow` from
  `prism_domain::math`. Those of browsers and of Rust's standard library differ in the last
  digit, and cities would drift apart. The comparison gives TypeScript the same ones.
- Keep unsafe code in `abi.rs` and `abi/`, the WebAssembly boundary.
- Put the simulation in `engine/prism/city`. It may use `world` and `domain`, which must
  not use it.
