# Civic Foundry

Civic Foundry is a systems-heavy city, metropolitan, and regional simulation built around deterministic authoritative state and inspectable causal systems. The production presentation target is GPU-rendered Windows desktop play; the browser build remains a development and smoke-test target.

Start with the [Civic Foundry Wiki](docs/wiki/Home.md) for product orientation. Canonical technical authority remains current code plus fresh verification evidence, this README, `docs/ARCHITECTURE.md`, `docs/SAVE_FORMAT.md`, accepted ADRs, and the current-state/domain documentation linked from `docs/README.md`.

## Your first city

Choose **Español** under **Tutorial language** in the city menu to read all six First city lessons in Spanish. The rest of the game stays in English; the tutorial uses the tool names printed on the toolbar. You can switch back without restarting your city.

Choose **Start tutorial** to explore the starter roads with time paused. Each lesson can select the tool for you. Click the map to inspect a site, zone homes, then place a power plant and water works on separate empty sites beside connected roads. Accepted actions advance the guide. Use **Back** or **Next** to review or skip a step. Start the clock at **1x** when ready.

Choose **Play starter city** to explore on your own. **Menu** pauses play and lets you restart the tutorial in your current city. Changes made in the tutorial are real. **Save** replaces the previous local save, and **Load saved city** restores it in place of unsaved work.

Inspect an occupied private building to review its property assessment. Worn buildings can qualify for a one-bill reduction; severely damaged private properties may elect two or three consecutive bills. See [Property assessment appeals](docs/REA04_ASSESSMENT_APPEALS.md).

In **Budget → Sewage charges**, choose **Reclaim for plant tanks** to store part of the treated wastewater for the next delivery. Inspect a water plant to see how much it recovered. See [Water reuse](docs/UTL05_WATER_REUSE.md).

Use **Budget → Road construction budget** to set a monthly cash-spending limit for new roads and bridges. See [Road construction budget](docs/GOV01_ROAD_APPROPRIATION.md). Inspect an existing road to start a finite, complete construction closure when both directions have an alternate, or continue to use partial road works. See [Complete construction closures](docs/BLD02_CONSTRUCTION_CLOSURES.md).

Before opening an older city, go to **Menu → Saved cities → Back up stored quicksave** to keep the original file. See [Saves as files](docs/GAM01_SAVE_FILES.md).

### Settle Mountain Valley

Choose **Play Mountain Valley** at launch for an empty valley below a ridge that rises about 800 m above it. One road leads in from the south and crosses the river on a bridge. Build more with the road tools: where a road crosses water it is a bridge, at ten times the price of a road on easy ground. See [Road bridges](docs/BLD06_ROAD_BRIDGES.md). The flat land lies along both banks. You start paused with the same funds as in the starter city.

### Restore Market Street, 1954

Optional playable scenario: [Market Street, 1954](docs/MOD02_MARKET_STREET.md). Restart a suspended bus and show the council four real passenger completions before its deadline.

### Explore a populated city

Choose **Play populated city** at launch to take over Market Street with homes, shops, industry, utilities, public services and a four-stop bus line. The city is already running and has ongoing costs. Starting it leaves your previous save in place until you choose **Save**.

In any city, open **City** and look under **On the streets**. Choose cars, walking, cycling, surface transit, freight or city services to center the map on a trip. Repeat to visit another. For walkers and cyclists the Inspector also highlights the route. A zero means there is currently no trip to show. Homes need destinations such as shops and workplaces, and travel demand updates every 100 ticks. A journey can represent multiple travelers. Drivers know about queues, signals and the traffic that is on its way, and leave a jammed or closed street if another way is clearly faster.

Inspect a hospital or clinic for its next [bed intake review](docs/INS02_HOSPITAL_BED_REVIEW.md). It shows who can enter on the next tick and how many would reach their waiting deadline without a bed.

### After your first neighborhood

From **Menu** or the **Transit** panel, choose **Plan a bus route**. The guide counts existing surface stops and follows the selected bus line. Place two stops beside roads, connect them, then set a fleet limit and enable service. Metro lines also need tunnels, which **Dig tunnels** in the same panel builds. Stop construction spends city funds. Resume time to see vehicles and ridership.

From **Menu** or **Budget**, choose **Try a tax comparison**. Edit a draft rate and select **Compare rates** to see the effect on currently occupied properties. **Reset draft** discards the proposal. Only **Apply all rates** commits the draft. The separate **Tax rates** fields change policy directly.

Both guides pause time when opened. End the guide or switch to another panel to restore the Inspector. Resume time when ready.

Inspect an operating shop, warehouse or factory to see its input stock outlook. The Inspector distinguishes goods on the shelf, goods already dispatched, and orders still awaiting dispatch. It shows whether current shipments would cover the firm's stock target before further use. Open Input arrival forecast for a current optimistic road-travel bound on dispatched inputs, with unknown shipments identified separately.

Open **Economy** for an **Economy advisor** briefing above the detailed figures. It highlights up to three current priorities, explains the evidence, suggests a next step, and tells you what outcome to watch. It distinguishes first businesses, supply shortages, struggling firms, missing skills and commuting limits. [Economy guidance](docs/UX07_ECONOMY_ADVISOR.md) explains its scope and update timing.

Place a college beside a staffed cluster, fund research in its Inspector, and promote the nearby firms’ trade in **Economy**. The existing promotion can build trade know-how faster with a [college partnership](docs/IDN01_CLUSTERS.md#college-partnerships).

In **Inspect**, select a vacant zoned parcel and open **Subdivision survey**. It compares two centerline cuts against the district’s lot area and current street frontage requirements. It shows the proposed cut and both lots without changing the city.

At a transit stop, select **Check boarding capacity** to see whether waiting riders lack an open vehicle, seats in their direction, or platform throughput. [Reading the stop report](docs/MOB08_TERMINAL_CAPACITY.md).

### Closing an empty landfill

Inspect the site and look for **Decommission empty landfill**. If the other landfills cannot take over, the inspector compares their combined usable capacity with what this site provides. Check for room, working trucks and a road route there and back. Use **Waste depot** under **Services** for replacement capacity. The legacy **Landfill** tool provides utility capacity only. A site with waste or outstanding service obligations must stay open.

## Geological materials and watersheds

Terrain inspection reports the actual upper soil material, in-place volume, groundwater/bedrock limits on dry excavation, upstream contributing area, basin size and downstream outlet/channel lengths. Surveys follow edits and reloads without adding saved state or inventing mining reserves. See [WLD-02 surveys](docs/WLD02_GEOLOGY_WATERSHEDS.md).

## Terrain earthworks

Inspect empty terrain to raise, lower or level a bounded brush. Quotes show cut, fill and the price before committing. Existing infrastructure, legal parcels and permanent water are protected. Terrain edits rebuild drainage and save in V31; rerun a design storm to assess the changed flood exposure. See [terrain sculpting](docs/WLD01_TERRAIN_SCULPTING.md).

## Municipal soil remediation

Inspect a dirty vacant public tile to commission one $100 cleanup. It removes up to 25 percentage points of actual sewage dirt, not terrain chemistry; occupied, surveyed, zoned or wet land remains protected. See [soil treatment](docs/ENV04_SOIL_TREATMENT.md).

## Municipal utility corridors

Inspect a vacant, unowned zoned parcel to reserve its whole surveyed area for future utilities. The Inspector identifies the right and its restraints; private and public construction, conflicting roads and zone changes remain blocked until you release it. No pipes are laid or titles transferred. See [Utility corridors](docs/UTL07_MUNICIPAL_CORRIDORS.md). For a construction conflict on a reserved site, use the nearby replacement list to [relocate the legal reserve atomically](docs/BLD03_CORRIDOR_RELOCATION.md); no physical utility is moved.

## Road tolls

Place toll points on roads with the Toll point tool and set the rate in the City panel. Drivers pay each time they pass. Some choose another way or another mode, and the city gets the money each month. Tolls can also follow traffic: half on quiet streets, and twice as much on busy ones. See [Tolls that follow traffic](docs/TRN05_BUSY_TOLLS.md).

## Roundabouts

Click an intersection with the Roundabout tool (U) to build one for $2,500. All streets enter at once, and crashes are rarer. See [Roundabouts](docs/TRN03_ROUNDABOUTS.md).

## Water charges

Set a price for water in the Budget panel. Residents and businesses pay for what their meter shows, and the city gets the money each month. A base fee asks the same of everyone with running water. See [Water charges](docs/UTL09_WATER_CHARGES.md). The same panel can charge for the sewage that plants collect; see [Sewage charges](docs/UTL09_SEWAGE_CHARGES.md). For both, firms can pay half or twice the price of homes.

## Breakdowns

Power stations and water plants wear down and can break down. Click one to see its condition, hire a crew or overhaul it. See [Breakdowns](docs/UTL05_BREAKDOWNS.md). The [primary feeder switch](docs/UTL10_PRIMARY_FEEDER_ISOLATION.md) can deliberately isolate a power station's first frontage independently of its existing alternate-export switch.

## Public opinion

The City panel shows how many residents approve of the city, in each district and overall, and what bothers them most. Select Sample drawn areas for a separate resident opinion snapshot of player-drawn Policy Areas, without changing elections. The map has a layer for it under Housing. See [Public opinion](docs/POL01_PUBLIC_OPINION.md).

Every 24 months, adults vote for or against the mayor. After a defeat, the council allows no higher taxes and no new bonds until the next election. See [Elections](docs/POL02_ELECTIONS.md). You can ask voters to allow one or the other. See [Referendums](docs/POL05_REFERENDUMS.md). In the six months before, you can pay for a campaign about one topic, which then counts twice when people vote. See [Election campaigns](docs/POL03_CAMPAIGNS.md). Somebody stands against you with what residents find worst, and leads the council if you lose. See [Opponents](docs/POL02_OPPONENTS.md).

In the City panel, you can adopt a permanent [two-term mayoral charter](docs/POL07_TERM_LIMITS.md). A second-term mayor cannot spend city funds on a personal campaign. Residents choose a successor, and the city remains playable.

In the City panel, after a lost election, the [council bond motion](docs/POL03_COUNCIL_BOND_VOTES.md) can authorize borrowing subject to existing lenders and financial rules.

## Heat waves

Some summers have a heat wave. The game warns before it starts. Cooling then takes more power, and more people need healthcare. Schools, fire stations and police stations can open as [cooling centers](docs/RSK02_COOLING_CENTERS.md). See [Heat waves](docs/RSK01_HEAT_WAVES.md).

## Droughts

In some years it hardly rains for months, and water plants make less: at small streams the least, at lakes the most. Players hear of it before, and can build plants at better water or make everyone save water. See [Droughts](docs/RSK01_DROUGHTS.md). City → Water and droughts also offers an optional [drought source reserve](docs/UTL03_DROUGHT_SOURCE_RESERVE.md) leaving one fifth of modeled mapped surface yield unextracted, without reducing wells or stored water.

## Storms

In some autumns and winters, a storm breaks worn power stations and water plants and throws trees onto streets. Players hear of it before, and can overhaul what is worn or pay for crews that stand by. See [Storms](docs/RSK01_STORMS.md).

## Stormwater detention preview

Inspect a dry tile and open City → Stormwater detention. Compare the same storm with no basin and with your proposed storage. The report shows how much runoff the basin can hold and what still reaches the outlet. It does not build anything or change the save. See [Stormwater detention](docs/UTL01_STORMWATER_DETENTION.md).

## Floods

In some springs, rivers and lakes rise and low ground beside them goes under water. That closes streets, stops power stations and water plants, and wears down buildings. Players hear of it before, see on the map what is at risk, and can build higher up, raise the ground or pay for barriers. See [Floods](docs/RSK01_FLOODS.md).

While the city repairs disaster damage, inspect one building to approve or withdraw a [site change order](docs/BLD04_SITE_CHANGE_ORDERS.md) without strengthening the whole city.

## Flu

In some winters, the flu spreads between homes, workplaces and schools. The sick need care and cannot work. Clinics and hospitals can vaccinate people, and the city can close schools, limit who may be in shops and parks, or have people work at home. See [Flu](docs/HLT03_FLU.md).

## City news

The News panel lists all problems there are now, since when, and takes players to where they can do something about them. It also keeps what an edit or a save just did. Kinds of news can be muted. See [City news](docs/UX04_CITY_NEWS.md).

## Goals

The City panel has ten goals, from a village of 250 residents to a popular mayor. They measure what the city really does. For goals that take a year you can choose a reward, and you can get your tools step by step instead of all at once. See [Goals](docs/GAM01_GOALS.md) and [Policy areas, and tools step by step](docs/GAM02_POLICY_AREAS.md).

## Mods

A mod is a file with new buildings, goods, trades and rules for policy areas. Add one in the City panel, where you can also download an example. Saves contain their mods. See [Mods](docs/MOD07_MODS.md).

## Crossing priority

Private cars now yield at junctions reserved by walking and cycling trips. Inspect an intersection to see when priority is active. Saves keep them.

## Current runtime

The game is written in Rust, in `engine/prism/`, and runs as WebAssembly in a browser or in the Electron app for Windows:

```text
Browser or Electron
  → web      the page, its panels, WebGL 2, and WebGPU for the 3D view
    → game   tools, texts and what the map shows
      → city     the simulation: ticks, and the edits of players
        → world      ground, water and climate
          → domain   saves, parcels and mathematics
```

What is there now, besides land, zones, streets, transit, services, utilities and freight:

- Municipal finance: **bonds** — the city borrows for 2, 5 or 10 years at a rate that follows its finances, and pays back each month or early. See [Municipal bonds](docs/GOV02_BONDS.md).
- Municipal finance: **lower rates and more time for old bonds** — a city that lenders trust more can lower the rate of a bond for a fee, or pay it back over more years. See [Lower rates and more time](docs/GOV02_REFINANCING.md).
- Municipal finance: **cities without money** — a city that cannot pay its bills for months gets help from the region, which then sets the lowest taxes, or refuses to pay its bonds. See [Cities without money](docs/GOV06_RESCUE.md).
- Regional money: **grants** — the region offers money for what the city lacks, or the mayor can apply for a specific project. Half comes at once and half when it is done, or the city pays the first half back. See [Grants](docs/GOV03_GRANTS.md).
- Public space: **first parks** — pocket parks, playgrounds and sports courts with upkeep, a walking distance and limited room, which make homes nearby worth more. See [Parks](docs/PUB01_PARKS.md).
- Tourism: **first hotels** — visitors drive in from outside the city if there is enough to see and streets and utilities work, stay in hotels, spend money in shops and pay a room tax that players set. See [Hotels and visitors](docs/TOU01_HOTELS.md).
- Events: **festivals** — hold a festival in a park for a date and a ticket price that you choose. Residents and guests of hotels travel there and buy tickets, and hotels fill up before it. See [Festivals in parks](docs/TOU03_FESTIVALS.md).
- Sports: **a stadium** — build one, set the ticket price and see its club play every four months. More fans come if it wins, they fill the streets on their way, and a crowd helps the club. See [The stadium](docs/TOU02_STADIUM.md).
- Education: **a college** — build one and choose what it teaches and for how many. Workers travel there every two months, graduates can do better jobs, and firms that lack staff get more done with them. See [The college](docs/EDU02_COLLEGE.md).
- Politics: **petitions** — residents of a district ask for what they miss, such as parks or safety. Promise it in time or decline: they remember it in the next election. See [Petitions](docs/POL04_PETITIONS.md).
- Reading: **text size and contrast** — make texts and panels up to 150% as large, or make them stand out more. See [Text size and contrast](docs/UX05_READABLE_PANELS.md).
- Leisure: **public libraries** — build them near homes and choose how long each is open. Residents travel to the nearest one, and homes are better to live in the more of them find a way and a place. See [Public libraries](docs/LIF01_LIBRARIES.md).
- Politics: **protests** — a district that is against you for months, or to which you broke a promise, marches and closes a street. Talk, wait or send the police: they remember it in the next election. See [Protests](docs/POL05_PROTESTS.md).
- Politics: **city hall** — officials can take money of the city. Auditors or newspapers find out, and the mayor admits or denies it. See [Fraud, scandals and oversight](docs/POL06_OVERSIGHT.md).
- Health: **long-term illness** — dirty air, stress and age make people ill for long. Doctors nearby and check-ups help. See [Long-term illness](docs/HLT02_LONG_ILLNESS.md).
- Law: **justice** — choose between a warning, prison, and work and training for those whom the police catch. See [Justice](docs/LAW05_JUSTICE.md).
- Schools: **attendance** — poverty, stress and flu keep pupils at home, and free meals bring them back. See [Going to school](docs/EDU01_ATTENDANCE.md).
- Politics: **referendums** — after a lost election, ask voters to allow higher taxes or new bonds. They look at the city, at the services they miss and at how much you ask for.
- Politics: **newspapers** — two papers write about the city each month. Voters care more about what they read, and reporters look for what you kept secret. See [Newspapers](docs/MED01_NEWSPAPERS.md).
- People: **stress** — expensive homes, debts, missing work and loud streets weigh on households; parks and libraries help. See [Household stress](docs/SOC04_STRESS.md).
- Land: **compensation** — tearing down a private building costs what it is worth, and help with moving. See [Compensation](docs/LAW03_COMPENSATION.md).
- Saves: **cities as files** — download a city or a save slot, and open the file in this browser or on another computer.
- Environment: **carbon footprint** — see what power stations and driving emit, buy clean power, and join a climate agreement that pays or charges the city. See [Carbon policies](docs/ENV06_CARBON_POLICIES.md).
- Environment: **wind and solar parks** — rebuild power stations for wind or sun, which emit nothing but depend on the weather, and add batteries for calm and dark times. See [Wind and solar parks](docs/ENV06_WIND_SUN.md).
- Controls: **playing with the keyboard** — every tool works without a mouse. Press `?` to see or change shortcuts; your choices stay with this browser. See [Playing with the keyboard](docs/UX03_KEYBOARD.md). The Inspector planning ruler measures horizontal distance and an inclusive grid footprint between any two inspected cells using the actual world scale.
- Risks: **floods** — rivers and lakes rise in some springs, a map layer shows what goes under water, and barriers hold some of it back. See [Floods](docs/RSK01_FLOODS.md).
- Environment: **air pollution** — factories, gas stations, traffic and waste make the air dirty, the wind carries it, and trees clean it. Dirty air makes people ill and land cheaper, and factories can be made to use filters. See [Air pollution](docs/ENV02_AIR.md).
- Risks: **earthquakes** — now and then the ground shakes without a warning, damages buildings, breaks stations and leaves rubble on streets. Crews can make old buildings safer before. See [Earthquakes](docs/RSK01_EARTHQUAKES.md).
- Risks: **people who are hurt** — earthquakes, storms and floods hurt people, and earthquakes start fires, all at once and while streets are blocked. Safer buildings protect the people in them. See [People hurt by disasters](docs/RSK01_PEOPLE_HURT.md).
- Risks: **flood insurance** — pay a monthly premium, and insurers repair what floods damage. Barriers make it cheaper. See [Flood insurance](docs/RSK03_FLOOD_INSURANCE.md).
- Risks: **building code** — new buildings can be required to withstand floods and earthquakes better, but they cost more to build. See [Building code](docs/RSK03_BUILDING_CODE.md).
- Risks: **rebuilding** — crews of the city repair what a flood or an earthquake damaged and nobody insured, homes or firms first, and can make it stronger. The region helps after a bad disaster. See [Rebuilding after disasters](docs/RSK04_RECONSTRUCTION.md).
- Economy: **shops that can live from their sales** — shops ask more than they pay for goods, and goods in stock no longer count as a loss, so more firms last. See [Profits of firms](docs/SIMULATION.md#profits-of-firms).
- Economy: **profit tax** — take a share of what firms earn, and spare new ones or let losses lower later tax if you like. Firms that pay are weaker, and fewer start. See [Profit tax](docs/ECO04_PROFIT_TAX.md).
- Economy: **subsidies for firms** — pay a part of the wages of shops, warehouses, factories or all firms, so that fewer close and more open. See [Subsidies](docs/ECO04_SUBSIDIES.md).
- Environment: **a tax on emissions** — factories pay for dirty air, or buy filters by themselves if that is cheaper. See [A tax on emissions](docs/ENV02_EMISSION_TAX.md).
- Politics: **mayors who change their mind** — who brings in a rule and takes it back within a year loses votes, and after a lost election the new council takes back the newest rule. See [Mayors who change their mind](docs/POL08_REVERSALS.md).
- Budget: **pensions of city staff** — a promise makes running the city cheaper now, and it costs money for many years. Lenders count part of what is missing in the fund as debt. See [Pensions of city staff](docs/GOV04_PENSIONS.md).
- Districts: **their names** — good schools, parks and safe streets give a district a good name over the years, and homes there cost more. See [The name of a district](docs/IDN02_REPUTATION.md).
- Economy: **clusters** — factories and warehouses of one trade that are near each other make more, and draw others of their trade. See [Clusters of firms](docs/IDN01_CLUSTERS.md).
- Economy: **what a city is known for** — trades with many workers get better over the years, and players can promote one. Buyers come to cities that are famous for a trade. See [What a city is known for](docs/IDN04_SPECIALTIES.md).
- Politics: **petitions of firms** — firms ask for lower taxes or enough power, and founders remember the answer. See [Petitions of firms](docs/POL04_FIRMS.md).
- Procedure: [written firm appeal continuance](docs/LAW06_APPEAL_CONTINUANCE.md) buys one extra month for a $250 administrative fee before an unanswered appeal expires.
- People: **leaving because of stress** — where most households are under stress for long, some leave the city. See [Household stress](docs/SOC04_STRESS.md).
- Health: **counselors** — the city can pay counselors in clinics, or opt into a finite staffed single-site desk for stressed households. See [Counselors](docs/HLT05_COUNSELORS.md).
- History: **a chronicle** — the city writes down its sizes, elections, disasters and first public buildings, and how each year ended. Players add notes of their own. See [Chronicle](docs/HIS04_CHRONICLE.md).
- Law: **public hearings** — the city can ask neighbors before others build, which takes longer but keeps people calm. The City panel can also schedule a single hearing for an eligible actual pending permit near an occupied home. See [Public hearings](docs/LAW01_HEARINGS.md).
- Education: **research at the college** — the city can pay researchers, and over the years factories make more. Three earned public patent milestones preserve published knowledge through college closure and legal expiry. See [Research](docs/EDU03_RESEARCH.md). Paid [clinical case reviews](docs/EDU05_CLINICAL_RESEARCH.md) use actual staffed, occupied hospital beds to advance the same research target.
- Visitors: **seasons and a winter market** — more visitors come in summer, and a market draws some in winter. See [Seasons](docs/TOU04_SEASONS.md).
- Culture: **traditions of districts** — with money for clubs and choirs, districts build traditions that help people under stress and draw visitors. See [Culture](docs/LIF02_CULTURE.md).
- Budget: **credit history** — lenders remember for years whether the city paid its bills. A good rating makes new bonds cheaper. See [Credit history](docs/GOV05_CREDIT_HISTORY.md).
- Health: **early warning of the flu** — a laboratory finds the flu earlier, so that schools close and clinics vaccinate in time. See [Early warning](docs/HLT06_EARLY_WARNING.md).
- Land: **near jobs and people** — lots in the middle of things are worth more and can be built up more densely. See [Nearness](docs/URB06_NEARNESS.md).
- Zones: **apartments** — a zone for homes of up to eight stories, which can also go over houses. See [Apartments](docs/URB06_APARTMENTS.md).
- Land: **services and supplies by place** — homes, shops and factories depend on the services, power and water that they get themselves, and not on an average of the city. See [Services and supplies by place](docs/URB06_LOCAL_CONDITIONS.md).
- Land: **abandoned buildings** — owners give up what nobody used for years, and somebody takes it over once it is cheap and in demand. See [Abandoned buildings](docs/URB06_ABANDONED.md).
- Power: **lines along the streets** — lines carry only so much, services and homes come before shops and factories, and the game says why a building is dark. See [Power lines](docs/UTL11_POWER_LINES.md).
- Heat: **heating plants** — buildings need heat in winter, old walls let more out, and blackouts make people cold. See [Heating](docs/UTL11_HEATING.md).
- Transport: **journeys to real places** — people travel to their own workplace, school and nearby shops, choose among ways that suit them, and each car needs a parking place. See [Journeys to real places](docs/TRN08_JOURNEYS.md).
- Transport: **full streets and tunnels** — full streets hold others back, trucks queue like cars, metro lines need tunnels, and lines and stops can be removed. See [Full streets, tunnels and lines that end](docs/TRN08_STREETS.md).
- Transport: **access by place** — journeys count where they begin and end, people walk to stops, and nobody waits for a bus forever. See [How good journeys are, place by place](docs/TRN08_ACCESS.md).
- Services: **capacity that runs out** — a clinic, station or school helps only as many as it can, and players choose how many vehicles it has. See [Services that run out](docs/CIV06_SHARED_CAPACITY.md).
- Education: **school districts** — reserve elementary and high-school seats for the residents of a drawn area. [School districts](docs/EDU01_SCHOOL_DISTRICTS.md).
- Education: **high schools** — children from 14 to 17 need a seat of their own, and finish school more often with one nearby. See [High schools](docs/CIV06_HIGH_SCHOOLS.md).
- Services: **cemeteries and crematoriums** — hearses fetch those who died. Who waits too long makes the people of that building ill. See [Cemeteries and hearses](docs/CIV06_FUNERALS.md).
- Economy: **prices and wages that move** — what is scarce gets dearer, wages rise where workers lack, and every cent that households pay is a cent that someone gets. See [Prices, wages and the money of households](docs/ECO08_PRICES.md).
- Economy: **sectors and equipment** — firms wear out their machines and need cash for new ones, and the Economy panel says for each line of business what it has, what came and went, and what holds it back. See [Sectors](docs/ECO08_SECTORS.md).
- Economy: **offices and shared customers** — offices need people with good schooling, shops share the customers there are, and demand follows the jobs that are missing. See [Offices, customers and jobs that are missing](docs/ECO08_OFFICES.md).
- Zones: **homes above shops** — a mixed-use zone for buildings where people live above a shop or an office. See [Homes above shops](docs/ECO08_MIXED_USE.md).
- Zones: **policy areas** — draw areas with taxes, budgets for services, building sizes and traffic rules of their own, or watch their traffic closely in a large city. See [Policy areas](docs/GAM02_POLICY_AREAS.md).
- Water: **pipes, sewers and dirty ground** — pipes carry only so much, and sewage that overflows makes the ground dirty and runs into rivers. See [Pipes, sewers and dirty ground](docs/UTL11_PIPES.md).
- Land: **noise, neighbors and sales nearby** — loud streets and abandoned buildings make land cheaper, and it follows what people paid for homes. See [Noise, neighbors and sales nearby](docs/URB06_SURROUNDINGS.md).
- Visitors: **advertising for the city** — people outside hear what the city is known for, and more of them come, to visit or to live here. See [Advertising](docs/IDN03_ADVERTISING.md).
- Region: **bargaining over grants** — ask for more money and do more for it, or take more time and get less. See [Bargaining](docs/POL07_BARGAINING.md).
- Visitors: **crowds** — too many guests for the size of the city bother those who live near hotels, and the city can limit the rooms. See [Crowds](docs/TOU05_CROWDS.md).
- Building: **deadlines for permits** — the city decides about private projects in half of the time and pays extra staff. See [Deadlines](docs/LAW06_DEADLINES.md).
- Work: **graduates who leave** — where no jobs need what they know, graduates move to other cities. The city can pay them to stay. See [Graduates who leave](docs/EDU04_GRADUATES_LEAVE.md).
- Work: **skilled newcomers** — if jobs stay open for want of skills, the city can help people who have them to move in. See [Skilled newcomers](docs/EDU04_RECRUITING.md).
- Work: **apprentices** — the city can pay firms that teach a trade to people without skills. See [Apprentices](docs/ECO05_APPRENTICES.md).
- Water: **ground water** — deep wells give water plants more water, also in droughts, until the ground is empty. See [Ground water](docs/ENV03_GROUNDWATER.md).
- Residents: **ramps and lifts** — the city builds them for years, so that more people get to work. Sample actual resident age groups and service reach in the City panel. See [Ramps and lifts](docs/SOC03_STEP_FREE.md).
- Residents: **groups of neighbors** — the city helps them with rooms and staff, and money and debts weigh less on their members. Support can be citywide or localized to a painted policy area. See [Groups of neighbors](docs/SOC06_COMMUNITY.md).
- Schools: [catch-up lessons](docs/EDU06_CATCH_UP.md) let pupils make up missed instruction. The city pays for the lessons actually taught.

- Schools: **school buses** — they halve the way to school, so that schools far from home teach better. See [School buses](docs/EDU06_SCHOOL_BUSES.md).
- Health: **family doctors** leave more room in clinics and can refer some walk-ins to free staffed hospital beds. See [Family doctors](docs/HLT01_FAMILY_DOCTORS.md).
- Elections: **promises** — the mayor promises to improve something, which wins votes now and costs more later if it is not kept. See [Promises](docs/POL08_PROMISES.md).
- Streets: **trees along streets** — they grow for years, clean the air and give shade. See [Trees along streets](docs/PUB01_STREET_TREES.md).
- Region: **bad times** — in some years shops, hotels and exporters sell less, and players know it before. See [Bad times in the region](docs/REG05_SLUMPS.md).
- Money: a **budget for renewals** — each month, the city overhauls worn buildings and replaces worn vehicles of its services by itself, as far as this money goes. See [Budget for renewals](docs/CIV02_RENEWAL_BUDGET.md).
- Parks: **wear** — weather and visitors wear parks down, and floods and storms damage them. A worn park is worth less to the homes near it, and the city can renew it in the Inspector or from the budget for renewals. See [Parks that wear](docs/PUB01_PARK_WEAR.md).
- Money: a **reserve fund** — the city sets money aside, which pays bills in bad months. See [Reserve fund](docs/FIN02_RESERVE_FUND.md).
- Health: **medicines** — the city pays for them, so that more of the ill can work. See [Medicines](docs/HLT04_MEDICINES.md).
- Leisure: **opening hours** — shops and bars can stay open late, with more visitors, noise and crime. See [Opening hours](docs/LIF01_OPENING_HOURS.md).
- Region: **scarce goods** — in some years one kind of goods from the region costs more for some months. See [Scarce goods](docs/ECO07_SHORTAGES.md).
- Climate: **a warmer climate** — each year the region gets a little warmer, and extreme weather comes more often. See [A warmer climate](docs/ENV07_WARMING.md).
- Region: **taxes of other towns** — people and firms compare your taxes with those of towns nearby. See [Taxes of other towns](docs/REG04_NEIGHBORS.md).
- Institutions: **a board for water prices** — experts set the prices of water and sewage, so that they cover the costs and no more. See [A board for water prices](docs/INS01_UTILITY_BOARD.md).
- Money: **help with water bills** — households with low incomes pay half or nothing for water and sewage, and the city earns less. See [Help with water bills](docs/UTL09_SOCIAL_TARIFF.md).
- Education: **tuition fees** — students pay for a part of the college, and fewer of them come. See [Tuition fees](docs/EDU02_TUITION.md).
- Residents: **family allowance** — all families, or only those with low incomes, get money for each child, which lifts some of them out of poverty. See [Family allowance](docs/SOC01_FAMILY_ALLOWANCE.md).
- Parks: **lights in parks** — they cost money each month and make homes near parks safer. See [Lights in parks](docs/PUB01_PARK_LIGHTS.md).
- Housing: **rent assistance** — help renters with low incomes, who then keep more money and can choose better homes. The country pays most of it. See [Rent assistance](docs/SOC05_RENT_ASSISTANCE.md).
- Housing: **municipal rental covenant** — inspect a private rented building and set a 3-, 6-, or 12-bill fixed ceiling at 90% of the current gross rent. The existing rent and aid rules take the lower price, without a new subsidy. See [Rental covenants](docs/REA05_RENTAL_COVENANTS.md).
- Housing: **rent limit** — choose how much private owners may raise rents in a year. They repair and build less for it. See [Limits on rents](docs/SOC05_RENT_LIMIT.md).
- Housing: **minimum wage** — make firms pay people with low incomes more. Fewer are poor, but weak firms close sooner. See [Minimum wages](docs/SOC01_MINIMUM_WAGE.md).
- Buildings: **heritage** — protect old buildings from being replaced. The city pays for a part of their repairs. See [Heritage](docs/LAW04_HERITAGE.md).
- Buildings: **construction openings**. See which sites open next, how many residents and jobs they can hold and whether their loan has a different milestone. Open City → Inspections → Inspect construction openings. See [Construction openings](docs/BLD05_CONSTRUCTION_OPENINGS.md).
- Buildings: **contractor dispatch calendar**. See when one contractor can supply a whole crew booking and why free crews can still be unavailable for a particular bid. Open Housing → Contractor dispatch calendar, or the parcel Inspector → Construction crew fit. See [Crew dispatch](docs/BLD01_CREW_DISPATCH.md).
- Law: **inspections** — inspectors look at private buildings and make owners repair those that are run down, or pay a fine. See [Inspections of buildings](docs/LAW04_INSPECTIONS.md).
- Housing: **evictions** — see who is behind with the rent, and choose when owners can evict them. See [Rent arrears and evictions](docs/REA02_EVICTIONS.md).
- People: **social mobility** — work, good schools and a college let households rise to higher incomes; missing work and debts let them fall. See [Social mobility](docs/SOC04_MOBILITY.md).
- Housing: **incomes and poverty** — see who is poor and where, how unequal incomes and savings are, and what would help. See [Incomes, savings and poverty](docs/SOC01_POVERTY.md).
- Housing: **last months of households** — see how people, work, income, savings and debt changed from month to month. See [Last months of households](docs/HOU03_MONTHS.md).
- Housing: optionally record actual month-end household types, with counts, work status, savings and debt. Older unobserved months are not backfilled.
- Housing: **how the city would age** — see how many children, workers and seniors would live here in 5, 10 and 20 years if nobody moved. See [How the city would age](docs/HOU05_POPULATION_OUTLOOK.md).
- Housing: **homes for every age** — families look for schools, old people for medical help, and young singles for jobs nearby. The Inspector says whom a building suits. See [What people of an age look for in a home](docs/HOU02_TASTES.md).
- Business: **banks** — see what people, firms and owners have saved and owe, and in which sectors loans cost more because firms did not repay them. What banks lose in one sector makes loans dearer for all, and the panel warns of loans at risk. See [Banks](docs/FIN01_BANKS.md).
- Business: **firms that move** — a firm that loses its building moves to an empty one nearby with its workers, if there is one and it can pay, with or without help from the city. See [Firms that lose their building](docs/URB05_FIRM_MOVES.md).
- Housing: **shelters** — people who lost their home stay in the city while they have a bed, and move into the next home that they can have. See [Shelters](docs/SOC02_SHELTERS.md).
- People: **households** — everyone is a person with an age, schooling, health and a job at one firm, in a household with its own money and home. See [People and households](docs/PER05_PEOPLE.md).
- Insight: **why** — the Inspector says step by step what makes land worth what it is, and where the money of each household goes. See [Invariants and explanations](docs/ANA07_INVARIANTS.md).
- Housing: **city homes** — the city builds homes on free lots for people with low incomes, at a rent that they can afford and that you choose. Those without a home come first. See [City homes](docs/SOC05_PUBLIC_HOMES.md).

New cities are saved in format 2 (`SAVE_FORMAT` in `engine/prism/domain/src/compat/city_save.rs`). Format 1 and V9 to V34 saves still load; V1 to V8 do not. The number rises only under [these rules](docs/SAVE_FORMAT.md#when-the-save-format-may-go-up).

Civic facility inspectors distinguish resident employees from regional recruits. Resident civic employees share the workforce with private firms, so the employment summary counts them once; facility staffing adjusts when the resident workforce contracts. The household dashboard's aggregate graduation flow responds to school enrollment, access and quality. See [Civic employment](docs/CIV01_CIVIC_EMPLOYMENT.md).

Inspect a parcel to estimate a walking and transit journey to another parcel's road frontage. The estimate shows travel time, fare and transfers and states its accessibility limits. See [Parcel journey estimates](docs/TRN07_PARCEL_JOURNEYS.md).

Inspect a transit stop to check street slopes and estimate a journey that avoids known step-free barriers. At a metro station, record stairs-only access, buy a lift, or update its service status. Reduced-mobility travelers use those same limits when planning new trips. See [Station interior access](docs/MOB09_STATION_INTERIOR.md) and [low-gradient approaches](docs/MOB05_ACCESSIBLE_APPROACHES.md).

A design or a plan says what is intended. Only the code and its tests say what is there.

## Architecture

Each piece of state has one owner, and only two things change a city: the systems of a tick, in a fixed order, and the edits of players. The same city with the same edits has the same future on every machine. [Architecture](docs/ARCHITECTURE.md) has the owner and the document of everything in the game, and [Simulation](docs/SIMULATION.md) tells how the parts work on each other. The C++ in `cpp/` is not a part of the game.

## Playing

### Zoning a block

Choose Residential (1), Commercial (2) or Industrial (3). Click a tile or drag a rectangle in either direction. The highlighted tiles are candidates for change. Release to apply or press Escape to cancel. Roads, water, occupied lots and tiles already assigned to that use are skipped. A protected parcel can still reject the entire transaction.

For keyboard zoning, select a starting tile with Inspect or use the map center. Choose a zone with its number key, hold Shift and press the arrow keys to extend the selection, then press Enter. All other tools [work with the keyboard](docs/UX03_KEYBOARD.md), too. The preview follows camera rotation. The city rechecks availability at commit and reports how many cells changed.

### Search

Press `/` to find tools, panels, map layers, problems, what is on the map, homes, streets, districts, transit lines and people. See [Search](docs/UX04_SEARCH.md).

### Difficulty

A new city can be easy, normal or hard, or a sandbox in which money does not run out and nothing goes wrong by itself. Players can change easy, normal and hard later. See [Difficulty and sandbox](docs/GAM01_DIFFICULTY.md).

### Undo and redo

Undo, or Ctrl+Z, takes the city back to just before the last edit on the map or choice in a panel, such as a tax or a bond, one after another. Time that has passed since goes back too. Redo, or Ctrl+Y, does an edit again that was undone. Open History to compare the available checkpoints and restore one directly. See [Undo](docs/UX02_UNDO.md).

### Save slots

The menu of a running city can also start a new one. See [A new city from the menu](docs/UX07_NEW_CITY.md).

The menu keeps up to five cities and an autosave that is made every five minutes of play. An opt-in history keeps the two previous automatic snapshots for recovery or download. See [Save slots](docs/GAM01_SAVE_SLOTS.md). There you can also download a city as a file and open it later, on this computer or another. See [Saves as files](docs/GAM01_SAVE_FILES.md).

### Clear map colors

Map layers can go from orange to blue instead of from red to green, with stripes where it is worst, for players with color blindness. Choose this under Colors in Map layers. See [Clear map colors](docs/UX05_CLEAR_COLORS.md).

### City sounds

Choose a volume under Sound in Map layers to hear traffic, trams, building sites, people, rain and storms on the part of the map that you look at. Sound is off at first. Under Kinds of sound, traffic, building sites, people and weather each have a volume of their own. Sound captions say in words what can be heard, also without sound. See [City sounds](docs/AUD01_CITY_SOUNDS.md).

### Previews of edits

Let the pointer rest on the map with a tool, also in the middle of a drag, and a note says what it would do and cost there, or why it cannot be done. See [Previews of edits](docs/UX02_PREVIEWS.md).

## Toolchain

The repository baseline uses:

- Node.js 22;
- Rust, in the version that `engine/prism/rust-toolchain.toml` names, for the game;
- Node's built-in test runner, ESLint 10 and Prettier 3 for the scripts;
- deterministic Markdown whitespace/final-newline formatting without audit-table reflow;
- Electron 44 (patched 44.x) and electron-builder 26 for Windows x64 packaging;
- Python Playwright 1.55.0 + Chromium for browser smoke testing;
- Pillow 11.3.0 for deterministic visual/asset tooling.

Install JavaScript dependencies from the committed lockfile:

```bash
npm ci
```

Install Rust with [rustup](https://rustup.rs). The first build fetches the right version.

## Canonical verification

```bash
npm run verify
```

Checks format, lint, repository rules, all Rust and Node tests, the drawn pictures and the build. `npm run verify:fast` leaves out Rust, the pictures and the build. `npm run verify:full` adds the browser smokes.

Install the browser runtime when needed:

```bash
python -m pip install playwright==1.55.0 Pillow==11.3.0
python -m playwright install chromium
```

CI runs the same commands and installs Linux browser dependencies with Playwright's `--with-deps` option.

### Supply-chain audit

```bash
npm run security:audit
```

This network-backed npm audit is separate from the fast offline-capable tier and runs in canonical CI before expensive browser setup.

### Common focused commands

```bash
npm test
npm run prism:check
npm run lint
npm run policy:check
npm run format:check
npm run assets:policy
npm run assets:check
npm run build
npm run test:smoke
npm run test:smoke:portable
npm run dev
npm run desktop
npm run test:desktop:smoke
npm run desktop:dist
```

The permanent suite/command/platform ownership map is `docs/TEST_MATRIX.md`.

## Build and run

`npm run build` compiles the Rust game to WebAssembly in `dist/` and generates deterministic atlases. `npm run dev` serves the compiled browser build on port 5173, with the two headers that let ticks run on a thread of their own. Other servers must send them too, or big cities hold up the picture: see [ADR 0007](docs/adr/0007-background-ticks.md). `npm run desktop` performs a production build and launches the local build inside the hardened Electron desktop host.

### Windows x64 app

If game files fail to load or the game window crashes, the error dialog shows the game and Electron versions, platform, processor architecture and failure category. Choose **Copy report and close** to paste those details into a support request. Close or Escape leaves your clipboard alone. Nothing is sent automatically.

`npm run desktop:dist` (after `npm run build`) packages the game as a 64-bit Windows installer and a portable executable in `release/`; `npm run desktop:dir` produces the unpacked app only. `npm run test:desktop:smoke` launches the desktop host in smoke mode and fails unless the game loads without renderer errors; pass a packaged `CivicFoundry.exe` path to smoke-test a build. The `Desktop Windows x64` workflow builds, smoke-tests and uploads both executables on every pull request and push to `main`. See ADR 0003.

Generated output belongs outside version control. Repository policy and `.gitignore` cover `dist/`, Rust `target/`, coverage, Playwright reports, test artifacts, common caches, and temporary outputs. The existing asset policy remains stricter for source/runtime asset binaries.

## Repository engineering policy

- `main` is the canonical integration branch.
- New work uses purpose-first branch names such as `feature/...`, `fix/...`, `design/...`, `docs/...`, `chore/...`, or `archive/...`.
- Do not reuse a historical phase number when it conflicts with the canonical roadmap.
- Draft PRs are never merged without explicit authorization.
- Branches and compatibility paths are not deleted merely because they look old; dependency/integration/history evidence is required first.
- Generated output and oversized tracked binaries are rejected by repository policy.
- Dependency upgrades are isolated when they could alter runtime behavior.
- Formatting is incremental to avoid whitespace-only conflict storms across active stacked branches.
- Tests and repository/tooling contracts use observed RED → minimal GREEN → broader verification.

The target `main` protection settings are documented in `docs/repository/MAIN_BRANCH_PROTECTION.md`. GitHub administrative protection is separate from repository source and must be verified live before it is described as enabled.

## Documentation map

- `CONTRIBUTING.md` — contributor workflow and merge safety
- `docs/ENGINEERING_STANDARDS.md` — repository-wide engineering rules
- `docs/TEST_MATRIX.md` — canonical suite/command/platform matrix
- `docs/TESTING.md` — test architecture and current acceptance details
- `docs/ARCHITECTURE.md` — runtime ownership and dependency architecture
- `docs/SAVE_FORMAT.md` — persistence authority and migrations
- `docs/repository/STACK_7_HEALTH_BASELINE.md` — repository-health baseline
- `docs/repository/BRANCH_PR_CLASSIFICATION.md` — branch/PR classification and cleanup boundary
- `docs/repository/MAIN_BRANCH_PROTECTION.md` — required GitHub protection settings
- `docs/adr/` — accepted architecture decisions

## Roadmap

The [canonical product specification and delivery roadmap](docs/MASTER_SPEC_AND_ROADMAP.md) defines scope, work packages, dependencies, acceptance gates and the mandatory five-digit agent claim register. Use the [agent implementation prompt](docs/AGENT_IMPLEMENTATION_PROMPT.md) to select and deliver a bounded slice. Current runtime claims must be verified against source and fresh evidence; design targets are not implementation claims.

**Factory equipment:** Open an operating manufacturer's Inspector to buy firm-funded equipment. It adds up to 25% rated output, wears over 20 productive shifts, and respects the firm's base payroll reserve and existing stock limits. [Factory equipment](docs/ECO02_FIRM_EQUIPMENT.md).

**Freight receiving windows:** In **Economy**, choose when firms accept deliveries. A truck arriving outside the selected half of a 50-tick cycle holds its load and fleet slot; the firm only receives and pays for the shipment after it opens. Gateway exports keep moving.

**Last-mile loading overflow:** In **Economy**, choose whether trucks may unload on the street after the existing full-loading-bay wait, or return the real cargo and retry the same order. Free or absent designated bays and receiving hours remain as before. See [loading overflow](docs/LOG04_LOADING_OVERFLOW.md).

**Warehouse receiving capacity:** In **Economy**, optionally require room before a warehouse-bound truck can leave. Inspect an operating warehouse to see the stock, incoming trucks, and space kept for freight that might return. See [Warehouse admission](docs/LOG01_WAREHOUSE_ADMISSION.md).

**Freight dispatch:** Select supply-first, oldest-first or largest-first ordering and see occupied truck slots and actual waiting requests. Buy five additional concurrent freight slots for $2,500 through the municipal freight contract (purchase ceiling 200). See [Freight dispatch priorities](docs/LOG02_FREIGHT_DISPATCH.md).

**Domestic freight pricing:** Choose between the live local index at delivery or locking the local index when new firm-to-firm freight leaves. See [Domestic price lock](docs/ECO06_DOMESTIC_PRICE_LOCK.md).

## Street directory

Open **Search** (/) and type a street or two cross streets to locate actual roads. The [street directory](docs/UX04_SEARCH.md#street-directory) also appears in the Inspector.

In City → Justice, hire criminal judges, follow the waiting lists for prison and training, or wind down hearings. [Court staffing](docs/LAW05_JUSTICE.md).


In Transit, toggle **Integrated transfer fares** to offer half-price onward
boarding within 30 ticks of a completed ride. The estimate reflects expected
waits; actual boarding determines eligibility and payment. [Integrated fare
policy](docs/MOB10_INTEGRATED_FARES.md).

In Transit, choose a receiving metro line and apply a **Timed metro connection**
limit to keep its doors open for a real in-flight transfer when spare seats and
the limited extra wait allow. See [Timed metro connections](docs/MOB06_TIMED_METRO_CONNECTIONS.md).

Commissioning: an explicit per-site hold and due-date clearance are available through the construction Inspector. See [Construction openings](docs/BLD05_CONSTRUCTION_OPENINGS.md).

Inspect a road to restrict directional straight private-car movements as well as left turns. Restrictions affect new routes only; [turn policy](docs/TRN02_TURN_RESTRICTIONS.md).

### Regional commuting access

The City road-access audit can sample a live gateway's potential local commuting shed, using both legal directions and the present network. See [Gateway commuting shed](docs/REG01_COMMUTING_SHED.md).

Bridge span upkeep: inspect an actual bridge to repair the connected deck and ramp pavement links. See [Road bridges](docs/BLD06_ROAD_BRIDGES.md).

### Regional gateway import quotas

Select an existing outside road connection to set a new import booking quota or restore legacy operation. See [Regional import quotas](docs/REG02_GATEWAY_IMPORT_QUOTA.md).

Inspect any road and open **Network incident report** for an on-demand snapshot of live incident counts and affected links, actual combined capacity, lane loss and delay. [Road works and incident report](docs/TRN06_TEMPORARY_ROAD_WORKS.md).
