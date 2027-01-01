# Save format 2

Property assessments: optional integer `buildings.items[].assessmentDiscount` records the approved percentage. Missing means full ordinary assessment; with a discount, absent `assessmentBillsRemaining` means one pending bill. The latter field is present only for 2 or 3 pending bills, requires a 25–50% discount on an occupied private taxable property, and must fit the safe monthly calendar. A lone count, an explicit 0/1/out-of-range count, or a count attached to construction/public housing is refused. After the penultimate bill the optional count disappears; after the final bill both fields are absent. Format 2 is unchanged. See [Property assessment appeals](REA04_ASSESSMENT_APPEALS.md).

New saves carry two markers:

- `saveFormat: 2` tells the game how to read the file.
- `savedWith` records the game version, for example `"0.35.0"`. It is for support only; loading ignores it.

The rest is the city data that Save V34 held, with new optional fields, and with `residents` instead of five older fields. Players never see the format number.

**Council bond vote.** Format 2 may include top-level `councilBondVote` containing integer `tick`, `eligible`, `yes`, and `no`. Absence means no motion this term. The vote must belong to the current defeated election, no later than the save tick; eligible is at least 100 and within the safe integer range, and the nonzero sum of ballots cannot exceed eligible. Null, unknown fields, and records outside that term are rejected. No derived seats are stored and no version bump is necessary.

**Road construction budget.** In format 2 only, optional `treasury.roadAppropriation` contains `limitCents` (0 to 10,000,000,000 inclusive), `spentCents` (0 to the limit) and a zero-based accounting `period` (no later than `clock.tick / 50`, rounded down). All three are integers; null is invalid. A previous period's spending is ignored for the current allowance. Absent means no cap; the ordinary cash journal and starting balance are unchanged. See [Road construction budget](GOV01_ROAD_APPROPRIATION.md).

| File                                                      | Result                                                                                                                                          |
| --------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------- |
| `saveFormat: 2`                                           | Loads.                                                                                                                                          |
| `saveFormat: 1`                                           | Loads. Its groups of residents become [people](#people). The next save writes format 2.                                                         |
| No `saveFormat`                                           | Loads through the V9 to V34 readers. V1 to V8 are refused. The readers are in `engine/prism/domain/src/compat/`. The next save writes format 2. |
| A `saveFormat` above 2                                    | Refused: "This city was saved by a newer version of Civic Foundry."                                                                             |
| `saveFormat` that is not a positive integer               | Refused.                                                                                                                                        |
| `saveFormat` together with `saveVersion` or `gameVersion` | Refused.                                                                                                                                        |

A refused file changes neither the running city nor the stored save. V1 to V34 are frozen: keep the readers of V9 to V34 working and never add another V number. The game version in `package.json` and `GAME_VERSION` is separate and rises only when the owner makes a release.

The subdivision survey reads current parcels, occupancy, titles and streets. Its temporary cut and measurements are never saved and never allocate parcel identifiers.

<a id="when-the-save-version-may-go-up"></a>

A pre-upgrade [quicksave backup](GAM01_SAVE_FILES.md) preserves the stored bytes without loading or migrating them. It introduces no save fields or format change.

The [hospital bed review](INS02_HOSPITAL_BED_REVIEW.md) is derived from staffed capacity and the existing `civicInstitutions.healthcare` stays and queues; no predictions are stored.

[Warehouse admission](LOG01_WAREHOUSE_ADMISSION.md) optionally saves `economyDomain.freightVehicles.warehouseAdmission` as `shelfSpace`. A missing field means unrestricted dispatch, and an unknown value is invalid. Holds are recalculated from active freight vehicles rather than saved again.

[Freight dispatch ordering](LOG02_FREIGHT_DISPATCH.md) optionally saves `economyDomain.freightVehicles.dispatchOrdering` as `oldestFirst` or `largestFirst`. Missing means supply-first; unknown choices are invalid. No other distinct dispatch state is saved.

## When the save format may go up

The First city tutorial language is a browser preference (`civic-foundry-tutorial-language`), not a city field. Only `es` opts into Spanish; missing or unknown values display English. Loading an older or another player’s city does not replace this preference.

The save format tells the game how to read a file. It is not a feature counter or a release number. **Leave it alone unless at least one of these is true:**

1. A field that is already saved is removed or renamed, or its type, unit or meaning changes.
2. New saved state has no truthful default. Loading an older city needs a calculation or conversion, not just "missing means none, off or default".

**These never raise it:**

- a new optional setting, list or history whose absence has a truthful meaning;
- anything derived or recalculated after loading;
- UI, tuning, performance, refactoring, tests or documentation;
- finishing a roadmap item, or making a release.

**Adding a field without raising the format.** Leave the field out of the save when it holds its default, as `parking.meterRateMultiplier` does. Document what a missing field means. Validate the field when present, before any state is restored. Test the round trip, corrupt input, a save without the field, and continued play. Only add fields: rule 1 covers everything else. An older build may ignore a field it does not know, so use this route only for state the player could set again or the game could rebuild.

**When a bump is justified:**

- Name the rule in the reservation's `rule` field (`1` or `2`) and in the pull request. `policy:check` rejects a reservation without one.
- Go up by exactly one. Only one bump may be in progress; other changes that also need one join it before it lands.
- Never skip, reuse or redefine a number. Every older format and V-numbered save must still load.

Against these rules, V32, V33 and V34 would not have needed a new number, because a missing field simply means no bans, no history and no isolated feeders. V31 would have, because older cities need their building permissions worked out. That growth is why the [count restarted at format 1](superpowers/specs/2026-12-22-save-version-reset-design.md).

**Format 2** (PER-05) falls under both rules. `housingState`, `households`, `householdLifeCycle`, `unemploymentDuration` and `population` counted fractions of people and are gone. The people who replace them have ages, schooling and jobs that no default can stand for.

<a id="people"></a>

**People.** `residents` has everyone in the city:

| Field                              | Meaning                                                                                            |
| ---------------------------------- | -------------------------------------------------------------------------------------------------- |
| `households`                       | By `id`, which rises. See below.                                                                   |
| `nextHousehold`, `nextPerson`      | The numbers that the next ones get. No number is used twice.                                       |
| `flow`                             | People who are still to come, or to leave if it is below 0. Absent if it is 0.                     |
| `formedHouseholds`                 | Households that ever moved to the city.                                                            |
| `relocations`                      | How many people ever moved, lost their home and found another.                                     |
| `events`                           | `births`, `deaths`, `graduations`, `cameOfAge`, `retirements` and `leftHome` since the city began. |
| `lastMonthTick`, `lastSettledTick` | When people last lived a month, and when money was last settled. -1 before the first time.         |

A household has a `band` (`lower`, `middle` or `upper`), a `tenure` (`renter` or `owner`), a `buildingId` if it has a home, `savings` and `debt` in whole cents if they are not 0, and one to six `people`. Without a home, `lost` can have the `buildingId` of the one it lost, and `evicted` if it owed too much rent. A person is a list, because there are many: number, tick of birth, `basic`, `secondary` or `tertiary` education, health from 0 to 100, what they do, and the tick since when. What they do is `none`, `studies`, `city`, or the number of a firm.

A save is invalid if numbers are used twice, do not rise or are not below the next one, if a household has nobody or more than six people, if someone lives where no home is or a building holds more than it has room for, if someone was born in the future or is too old, if a child or pensioner works, if a firm never was, if money is negative or not whole, or if it has any of the five older fields. Format 1 with `residents` is invalid too. See [People and households](PER05_PEOPLE.md).

<a id="parks"></a>

**Parks.** `parks` lists the parks that players built: `x`, `y` and `kind` (`pocket-park`, `playground` or `sports-court`), by cell. A save without it has no parks, and a city without parks leaves it out. A park off the map, on a road, on ground where nothing can be built, on a zone, on something else that stands there or in the same cell as another park makes the save invalid. A settlement has `parkOperatingCost` if parks cost anything; without it they cost nothing. See [Parks](PUB01_PARKS.md). A worn park has `wear`, above 0 and at most 1; without it, the park is like new. See [Parks that wear](PUB01_PARK_WEAR.md).

<a id="bonds"></a>

**Bonds.** `bonds` lists what the city owes, oldest first: `number`, `principal`, `balance`, `rate` for a year, `months` and `monthsLeft`. A save without it has no debt, and a city without debt leaves it out. A settlement has `debtServiceCost` and `unpaidDebtService` if they are not 0. A save is invalid if numbers do not rise, if there are more than 12 bonds, if `principal` is below 10,000, if `balance` is not above 0, if `rate` is not above 0 and at most 0.2, if `months` is not 24, 60 or 120, or if `monthsLeft` is not from 1 to `months`. See [Municipal bonds](GOV02_BONDS.md).

<a id="bridges"></a>

**Bridges.** `roads.cells` can have cells with water, where the road is a bridge. Such a road was refused before, so older versions of the game do not open a city with one. Roads anywhere else where nothing can be built still make a save invalid. No field was added or has another meaning. See [Road bridges](BLD06_ROAD_BRIDGES.md).

<a id="roundabouts"></a>

**Roundabouts.** `transportation3R.intersections.roundabouts` lists the names of the intersections with a roundabout, in the order of the network. A save without it has none, and a city without roundabouts leaves it out. They are not in `controls`, whose meaning stays as it was. A save is invalid if a name is not that of an intersection, is there twice or is in `controls` as well. See [Roundabouts](TRN03_ROUNDABOUTS.md).

<a id="energy-source"></a>

**Energy sources.** A power station in `utilities.facilities` has a `source`, which is `wind` or `sun`, if it does not run on gas. Without the field it runs on gas, as in all cities before. A source on anything that is no power station, `gas` written down, or an unknown word makes a save invalid. What a station gives follows from the seed of the map and the tick, and is not saved. A wind park or solar park with a battery also has `battery`, what is stored, from 0 to 1500. A battery on anything else, or another number, makes a save invalid. See [Wind and solar parks](ENV06_WIND_SUN.md).

<a id="carbon"></a>

**Emissions.** `carbon` can have `sellsPower` if the region buys power that is left, and the units that it has not paid for yet as `sold`; both are absent by default, and `sold` below 0 is refused. `carbon` has the `traffic` since the last settlement, the `cleanShare` of power from 0 to 1 if it is not 0, the tick when the city `joined` the climate agreement if it did, and the tonnes of the `lastMonth` from `power` and `driving` once there was one. Amounts below 0, other shares and a tick in the future make a save invalid. Without the field nothing was counted and there is no policy, as in all cities before; the count starts with the next tick. A settlement has `climateRevenue` and `climateCharge` if they are not 0. See [Carbon policies](ENV06_CARBON_POLICIES.md).

<a id="water-charges"></a>

**Water charges.** `waterCharges` has the `price` for each unit of water, from 0 to 1, and what was `collected` and is not in the treasury yet, which is not below 0. `firmShare` is what firms pay for each dollar that homes pay, 0.5 or 2. It is absent if they pay the same. `baseFee` is what each home and firm pays in a month whatever it uses, 2, 5 or 10. It is absent if there is none, and it cannot be there together with `utilityBoard`. Other numbers make a save invalid. Without the field water is free and nothing is collected, as in all cities before, and a city like that leaves it out. A settlement has `waterRevenue`, the financials of a firm have `waterCost` and statements in `firmAccounts` have `water` if they are not 0. See [Water charges](UTL09_WATER_CHARGES.md).

**Sewage charges.** `sewageCharges` has the `price` for each unit of sewage that plants collected, from 0 to 1, and what was `collected` and is not in the treasury yet, which is not below 0. `firmShare` is what firms pay for each dollar that homes pay, 0.5 or 2. It is absent if they pay the same. Other numbers make a save invalid. Without the field sewage is free and nothing is collected, as in all cities before, and a city like that leaves it out. A settlement has `sewageRevenue`, the financials of a firm have `sewageCost` and statements in `firmAccounts` have `sewage` if they are not 0. See [Sewage charges](UTL09_SEWAGE_CHARGES.md).

**Flood insurance.** `floodInsurance` has the cover `inForce`, which is `none`, `half` or `full`. `coming`, if there is any, has more `cover` than that and the `tick` from which it counts, at most 150 ticks ahead. `lapsed` is there and true if the city did not pay, and then there is no cover. `damage` has what is still to repair, by the ID of a building: points of its structure, systems and exterior, from 0 to 100 and not all 0. Buildings that do not exist, and other numbers, make a save invalid. Without the field there never was any insurance, as in all cities before. See [Flood insurance](RSK03_FLOOD_INSURANCE.md).

<a id="reconstruction"></a>

**Rebuilding after disasters.** `reconstruction` has whose buildings crews repair `first`, which is `homes` or `firms` and absent if the city repairs nothing, whether repaired buildings get `stronger`, and whether the city is `aided`, which means that the region pays a part. `damage` has what floods and earthquakes took and no insurer covers, by the ID of a building: points of its structure, systems and exterior. `strengthened` lists the IDs of buildings that are stronger already. `prepares` is whether crews also make buildings stronger that nothing damaged. `strictSince` is the tick from which on new buildings have to be stronger, absent if they do not; a tick later than that of the save makes it invalid. `strongSites` lists the cells of building sites that began under the code of a policy area, absent without any; each must have a building or a site. Earthquakes themselves are not saved. `owed` is what the city has to pay the crews at the end of the month. All but `owed` are absent if there is nothing to say, and the whole field is absent if all are. A save is invalid if one of the buildings is not there, if damage is below 0, above 100 or nothing at all, if the region pays although nothing is damaged, or if `owed` is below 0 or not a number.

An optional `reconstruction.siteOrders` lists pairs of building identifier and approved dollar ceiling for extra strengthening. Missing or empty means no site orders. The reader rejects duplicate sites, nonpositive or nonfinite ceilings, orders on undamaged or already strengthened buildings, and a redundant order alongside blanket strengthening. See [site change orders](BLD04_SITE_CHANGE_ORDERS.md).

**Profit tax.** `profitTax` has the `rate` as a share of profits, from 0 to 0.3, whether new firms are spared, as `sparesNew`, whether losses lower later tax, as `offsetsLosses`, only if `true`, and what was `collected` and is not in the treasury yet, which is not below 0. Other numbers make a save invalid. Without the field there is no such tax and nothing is collected, as in all cities before, and a city like that leaves it out. A settlement has `profitTaxRevenue` and statements in `firmAccounts` have `profitTax` if they are not 0. An account has `losses`, in cents and above 0, while the firm can still count them. See [Profit tax](ECO04_PROFIT_TAX.md).

**Rent assistance.** `rentAssistance` has the `help` that players chose, which is `none`, `half` or `full`, and what the city `owed` for it at the time of the save, in dollars and not below 0. Other values make a save invalid. Without the field there is no help and nothing is owed, as in all cities before, and a city like that leaves it out. See [Rent assistance](SOC05_RENT_ASSISTANCE.md).

<a id="rent-limit"></a>

**Rent limit.** `rentLimit` has the `rise` that players chose, which is `none`, `twoPercent` or `fivePercent` a year, and `buildings`. That has the name of each building with limited rents, the `rent` in dollars a month when the limit began for it, and the tick `from` which it counts. A save is invalid if a name is not of a lot on the map, a rent is not a number or below 0, or a tick is in the future. Without the field there is no limit.

<a id="minimum-wage"></a>

**Minimum wage.** `minimumWage` is `tenPercent`, `twentyPercent` or `thirtyPercent`: how much more people with low incomes earn with their work than firms would pay by themselves. Other values make a save invalid. Without the field firms can pay what they want, as in all cities before. See [Minimum wages](SOC01_MINIMUM_WAGE.md).

<a id="long-illness"></a>

**Long-term illness.** `longIllness` has `buildings`, with the place `x` and `y` of each residential building and the share `ill` of its residents, from 0 to 1. `lostWork` is the share of all work that was not done because of it at the end of the last month, from 0 to 1. `checkups` is there if the city pays for them, and `owed` has the dollars for them that it has not paid yet. A save is invalid if a place is not on land, a place comes twice, a share is not from 0 to 1, or `owed` is not a number or below 0. Without the field, 5% of all residents are ill until the next month ends. See [Long-term illness](HLT02_LONG_ILLNESS.md).

<a id="park-lights"></a>

**Lights in parks.** `parkLights` is `true` if parks have light at night, and absent if not. See [Lights in parks](PUB01_PARK_LIGHTS.md).

<a id="family-allowance"></a>

**Family allowance.** `familyAllowance` has the `allowance`, `none`, `small` or `large`, and what is `owed` for it since the last settlement, absent for nothing. `families` is `poor` if only families with low incomes get it, and absent for all. A negative amount, or a field that says nothing, makes a save invalid. See [Family allowance](SOC01_FAMILY_ALLOWANCE.md).

<a id="tuition"></a>

**Tuition fees.** The `college` in `training` has a `tuition` of 5, 10 or 20 dollars a month, and none if it is free. Any other number makes a save invalid. See [Tuition fees](EDU02_TUITION.md).

<a id="scholarships"></a>

**Scholarships.** The `college` in `training` has `scholarships`, whether students from poor homes come for free, and `helped`, how many of the `students` did not have to pay. Both are left out if there are none. More `helped` than `students` makes a save invalid. See [Scholarships](EDU02_SCHOLARSHIPS.md).

<a id="utility-board"></a>

**Utility board.** `utilityBoard` is the tick in which the mayor let a board set the prices of water and sewage, and absent if there is none. A tick after now makes a save invalid. The prices themselves stay in `waterCharges` and `sewageCharges`. See [A board for water prices](INS01_UTILITY_BOARD.md).

<a id="social-tariff"></a>

**Help with water bills.** `socialTariff` is `half` or `free`, and absent if households with low incomes pay as much for water and sewage as others. Another word makes a save invalid. See [Help with water bills](UTL09_SOCIAL_TARIFF.md).

<a id="opening-hours"></a>

**Opening hours.** `openingHours` is `late` or `allNight`, and absent if shops close in the evening. Another word makes a save invalid. See [Opening hours](LIF01_OPENING_HOURS.md).

<a id="medicines"></a>

**Medicines.** `medicines` in `longIllness` is true if the city pays for them, and absent if not. See [Medicines](HLT04_MEDICINES.md).

<a id="renewal-budget"></a>

**Budget for renewals.** `renewalBudget` has the `monthly` dollars that the city may spend, 2000, 5000, 10000, 20000 or 50000, and what it `spent` in the last month on how many parks, buildings and fleets (`renewed`). It is absent if there is no budget. Other amounts, or money without renewals, make a save invalid. See [Budget for renewals](CIV02_RENEWAL_BUDGET.md).

<a id="reserve-fund"></a>

**Reserve fund.** `reserveFund` has how many `months` of costs the fund is meant to hold, 1, 3 or 6, and its `balance`. It is absent if the city has no fund. Another size, or a balance below 0, makes a save invalid. See [Reserve fund](FIN02_RESERVE_FUND.md).

<a id="street-trees"></a>

**Trees along streets.** `streetTrees` has whether the city plants them and cares for them, `arePlanted`, and how far they have `grown`, from 0 to 1. It is absent if there are none and the city plants none. Another number, or a field that says nothing, makes a save invalid. See [Trees along streets](PUB01_STREET_TREES.md).

<a id="promise"></a>

**Promises.** `promise` is what the mayor promised before an election: the `tick`, the `topic`, as for campaigns, the `satisfaction` with it then, from 0 to 0.9, and `isKept`, only if it is true, if residents were satisfied enough at the end of the last month. It is absent if voters wait for nothing. A save is invalid if the promise was not given in the last 300 ticks before an election, is later than the city, or should be forgotten by now. See [Promises before elections](POL08_PROMISES.md).

<a id="electric-cars"></a>

**Electric cars.** `electricCars` has `hasPoints`, whether the city pays for charging points, and the `share` of private cars that are electric, from 0 to 0.8. Other numbers, or a field with neither, make a save invalid. See [Electric cars](HIS03_ELECTRIC_CARS.md).

<a id="warnings"></a>

**Warnings.** `warnings` has `isPaid`, whether the city pays for sirens and drills, and the `share` of residents who know what to do, from 0 to 0.9. Other numbers, or a field with neither, make a save invalid. See [Warnings of disasters](RSK01_WARNINGS.md).

<a id="park-programs"></a>

**Programs in parks.** `parkPrograms` has `areOffered`, which is true. A city that offers none leaves the field out. See [Programs in parks](PUB01_PARK_PROGRAMS.md).

<a id="city-radio"></a>

**City radio.** `cityRadio` has `isOnAir`, which is true. A city without a station leaves the field out. See [City radio](MED01_CITY_RADIO.md).

<a id="car-tax"></a>

**Tax on cars.** `carTax` has the `rate`, `none`, `low` or `high`, and what was `collected` since the last budget, in dollars, which is never below zero. The month of the household books has `carTax` and `interest` in cents, and the last budget has `carTaxRevenue`; each is absent if it was nothing. See [Tax on cars](ENV02_CAR_TAX.md) and [Banks](FIN01_BANKS.md).

<a id="fire-aid"></a>

**Fire aid.** `fireAid` has `isAgreed`, whether other towns send fire crews to new fires; `calls`, the ids of the jobs for fires that such crews fight now; and `came`, to how many fires they came since the last end of a month. The last two are left out if there are none, and the whole field if there is no agreement either. A job that is unknown or not for a fire that still burns makes a save invalid. See [Fire crews from other towns](CIV03_OUTSIDE_FIRE_AID.md).

<a id="loan-guarantees"></a>

**Loan guarantees.** `loanGuarantees` has `isOffered`, whether the city vouches for the debts of new firms; `loans`, each with the number of the `firm` and how many eighths (`parts`) of the first sum are left, from 1 to 7; `owed`, what the city has to pay at the end of the month; and `paid`, what it paid so far. The last three are left out if there are none, and the whole field if there is no offer either. A firm that was never there makes a save invalid. See [Loans of new firms](FIN04_LOAN_GUARANTEES.md).

<a id="wage-tax"></a>

**Tax on wages.** `wageTax` has the `rate`, `none`, `low` or `high`, and what was `collected` since the last budget, in dollars, which is never below zero. The month of the household books has `wageTax` in cents, and the last budget has `wageTaxRevenue`; each is absent if it was nothing. See [Tax on wages](ECO04_WAGE_TAX.md).

<a id="apprentice-wages"></a>

**Wages for apprentices.** `apprenticeWages` has `areRaised`, which is true. A city that adds nothing leaves the field out. See [Wages for apprentices](ECO05_APPRENTICE_WAGES.md).

<a id="image-campaign"></a>

**Campaign for districts.** `imageCampaign` has `isRun`, which is true. A city without a campaign leaves the field out. See [A campaign for districts](IDN02_IMAGE_CAMPAIGN.md).

<a id="debt-rule"></a>

**Rule on debt.** `debtRule` has `isKept` and, for up to twelve months after the city gave a rule up, `doubt` with the months that are left. A city without either leaves the field out. See [A rule on debt](GOV04_DEBT_RULE.md).

<a id="debt-advice"></a>

**Plans for debts.** `debtAdvice` has `isOffered` and what the city still `owed` for them, in dollars, which is never below zero. The month of the household books has `debtHelp` in cents; it is absent if it was nothing. See [Plans to pay debts back](REA02_DEBT_PLANS.md).

<a id="fields-and-woods"></a>

**Leased fields and timber.** `fields` has the `crops`, `none`, `grain` or `rotation`, the `fertility` from 0.4 to 1, `areWatered` if it is true, and what the city `earned` in the last month. `woods` has the `cutting`, `none`, `careful` or `heavy`, the `stock` of trees from 0.05 to 1, and the same. A city without either leaves them out. See [Leased fields and timber](RES01_FIELDS.md).

<a id="service-tunnels"></a>

**Service tunnels.** `serviceTunnels` has whether the city looks after them, `areKept`, and how much is `dug`, from 0 to 1. Cities that never had any leave it out. See [Service tunnels](SUB05_SERVICE_TUNNELS.md).

<a id="research-licences"></a>

**Research licences.** `researchLicences` has whether the city sells them, `areSold`, and what it `earned` in the last month, from 0 to 6,000 dollars. Cities that never sold any leave it out. See [Licences for research](EDU04_RESEARCH_LICENCES.md).

<a id="ground-cleaning"></a>

**Cleaning dirty ground.** `groundCleaning` has whether crews `arePaid`, and how much they `cleaned` in the last month, 1 for each spot that was as dirty as it can be. Cities that never paid any leave it out. See [Cleaning dirty ground](RES06_CLEAN_GROUND.md).

<a id="taxis"></a>

**Taxis.** `taxis` has the `licenses`, which are `none`, `few` or `many`, and how many people took a taxi in this month so far, `rides`, and in the last one, `lastRides`. Both are 0 if left out. Numbers below 0 make a save invalid, as does a field without licenses and rides. See [Taxis](MOB01_TAXIS.md).

<a id="internet"></a>

**Fast internet.** `internet` has `isGrowing`, whether the city connects more residents, and the `share` who have it, from 0 to 0.95. Other numbers, or a field with neither, make a save invalid. See [Fast internet](UTL02_INTERNET.md).

<a id="family-doctors"></a>

**Family doctors.** `familyDoctors` has whether the city pays them, `arePaid`, and the `share` of residents who have one, from 0 to 0.9. Its optional boolean `specialistReferrals` is written only when on; older saves and absent fields are off. The object is absent if nobody has one, the city pays none and referrals are off. Another share, a non-boolean referral setting, or an object that says nothing makes a save invalid. See [Family doctors](HLT01_FAMILY_DOCTORS.md).

<a id="community"></a>

**Groups of neighbors.** `community` has how the city helps them, `support`, which is `rooms` or `staff` and absent for no help, and the share of residents who are `members`, from 0.001 to 1, or 0. It is absent if there are no groups and the city helps none. Another share, or a field that says nothing, makes a save invalid. See [Groups of neighbors](SOC06_COMMUNITY.md).

<a id="step-free"></a>

**Ramps and lifts.** `stepFree` has whether the city builds and repairs them, `isBuilt`, and the share of the city that is `done`, from 0 to 1. It is absent if there are none and the city builds none. Another share, or a field that says nothing, makes a save invalid. See [Ramps and lifts](SOC03_STEP_FREE.md). The on-demand service reach audit uses existing resident and building access observations and stores no additional save fields.

<a id="groundwater"></a>

**Ground water.** `groundwater` has whether water plants pump it, `hasWells`, and the `level` from 0 to 1. It is absent if the ground is full and nobody pumps. Another level, or a field that says nothing, makes a save invalid. See [Ground water](ENV03_GROUNDWATER.md).

<a id="apprentices"></a>

**Apprentices.** `apprentices` in `training` is `true` if the city pays firms that take apprentices, and absent if not. Those who are done count in `graduates`. See [Apprentices](ECO05_APPRENTICES.md).

<a id="stay-grants"></a>

**Help for graduates.** `stayGrants` in `training` is `true` if the city pays graduates without a fitting job to stay, and absent if not. See [Graduates who leave](EDU04_GRADUATES_LEAVE.md).

<a id="recruits"></a>

**Skilled newcomers.** `recruits` in `training` is `true` if the city helps skilled people to move there, and absent if not. Those who came count in `graduates`. See [Skilled newcomers](EDU04_RECRUITING.md).

<a id="deadlines"></a>

**Deadlines.** `deadlines` says whether they `areSet` and what is `owed` for them since the last settlement, absent for nothing. A negative amount, or a field that says nothing, makes a save invalid. Permits keep their own ticks as before. See [Deadlines](LAW06_DEADLINES.md).

<a id="room-limit"></a>

**Limit on rooms.** `roomLimit` in `hotels` is how many percent of their rooms hotels rent out at most, 75 or 50. It is absent for all rooms. Other numbers make a save invalid. See [Crowds](TOU05_CROWDS.md).

<a id="bargaining"></a>

**Bargaining.** An `offer` or `accepted` grant in `grants` can have what the mayor `asked` for: `money` or `time`. It is absent for the first offer of the region. Only a grant for more money can have a target above what is enough or an amount above the usual limit, and only one for more time can run for 900 ticks. See [Bargaining](POL07_BARGAINING.md).

<a id="advertising"></a>

**Advertising.** `advertising` has where the city advertises, `reach` (`region` or `country`; absent for nowhere), and the share of people outside who have `heard` of it, 0 or from 0.001 to 1. `audience` is `residents` if it is for people who look for a home, and absent if it is for visitors. Other numbers, or a field that says nothing, make a save invalid. See [Advertising](IDN03_ADVERTISING.md).

<a id="parking-spaces"></a>

**Cars of a trip.** `spaces` in `parking.reservations` says how many places a trip takes. It is absent if it is one, as in saves from before. Zero, or more than are taken there, makes a save invalid. See [Journeys to real places](TRN08_JOURNEYS.md).

**Metro tunnels.** `transit.network.tunnels` has pairs of metro stations, the lower number first. It is there whenever there are metro stations. If it is absent, each metro line has its tunnels, which is what older saves mean. Pairs that repeat, or that name anything but two metro stations, make a save invalid. See [Full streets, tunnels and lines that end](TRN08_STREETS.md).

**Journeys by place.** `reached` has two lists, `from` and `to`, with a pair for each block of 8 × 8 cells: people, and those who made it. `nearness.gateways` has a share or `null` for each block. Both are absent until they are measured. Lists of another length, shares outside 0 to 1, and more arrivals than people make a save invalid. See [How good journeys are, place by place](TRN08_ACCESS.md).

**Fleets.** A facility in `services.facilities` has `vehicles` if it does not have the usual number for its type. The usual number, zero, more than three times the usual, and any number for a school make a save invalid. See [Services that run out](CIV06_SHARED_CAPACITY.md).

**High schools.** `services.facilities` can have the type `high_school`, of the department `education`. See [High schools](CIV06_HIGH_SCHOOLS.md).

**Who goes to which school.** The optional `schoolRuns` has the pupils of each home who go to the same school, as they were when services were measured: `x` and `y` of the home, `schoolX` and `schoolY`, and `pupils`. Without it, that is found anew. Homes without a building, schools that are not there, a pair that is there twice, and a number of pupils that is not positive make a save invalid. See [Smaller groups](PRF03_GROWN_CITIES.md#smaller-groups).

**What homes cost.** The optional `homePrices` has the prices of homes from when they were worked out last: the `interestRate`, the `help` with rents (`none`, `half` or `full`), what the minimum wage adds (`raise`), what families get `forChild`, `onlyPoor` if only those with low incomes get it, three `wages` compared to usual, and `buildings` with `x`, `y`, the `rent` that the landlord asks for, `mostRent` if the city has a limit, `publicRent` if it asks for less than usual in a home of its own, and `access`, `services`, `neighborhood` and `utilities`, and if they are known `schools` and `clinics`, which are how well these reach it, `parks`, which is what parks nearby are worth, and `quiet`, from 0 in the loudest streets to 1. Without it, homes get new prices after loading, as before. Buildings without homes or that are there twice, and wrong numbers make a save invalid. See [Moves after the end of a month](PRF03_GROWN_CITIES.md#moves-after-the-end-of-a-month).

**Funerals.** The optional `funerals` has cemeteries and crematoriums, and those who wait for a funeral. See [Cemeteries and hearses](CIV06_FUNERALS.md).

**Prices and household books.** The optional `economy.markets` has prices and wages compared to usual, and the optional `residents.books` the accounts of households and those they deal with. See [Prices, wages and the money of households](ECO08_PRICES.md).

**Offices.** Firms can have the kind `office` and the trade `professional_services`. See [Offices, customers and jobs that are missing](ECO08_OFFICES.md).

<a id="sectors"></a>
**Sectors and equipment.** The optional `equipment` of a firm account is what its equipment is worth, in cents, and is absent if nothing is worn. The optional `economyDomain.sectors` has `open`, the time since firms last settled their accounts, and `last`, the time before that. Each has for each sector what was there `before`, the `flows`, and in `last` also what was there `after`. Numbers below zero, more workers than jobs, or flows that do not lead to what the firms have are refused. A save without it starts to count when it is opened. See [Sectors](ECO08_SECTORS.md).

<a id="air"></a>

**Dirty air.** `air` has what is in the air from `factories`, `stations`, `traffic` and `waste`. Each is a list of dirty cells next to each other in a row, row by row, with the `x` and `y` of the first one and `dirt` for each of them, in parts of 1/262,144 of a unit and above 0. A list is absent if it is empty. `went` has what came and where dirt went in the last round, in the same parts: `came`, `fell`, `washed`, `taken` and `left`. All of `air` is absent if the air is clean. Saves from before have none, so their air starts clean and fills up within two months. Cells off the map, out of order or named twice, and amounts that cannot be make a save invalid. See [Air pollution](ENV02_AIR.md).

<a id="soil"></a>

**Dirty ground.** `soil` has the `cells` that sewage made dirty, row by row, each with `x`, `y` and `dirt`, which is above 0 and at most 1. It is absent if all ground is clean, as in saves from before. An empty list, cells off the map, out of order or named twice, or other numbers make a save invalid. See [Pipes, sewers and dirty ground](UTL11_PIPES.md).

<a id="heating"></a>

**Heating.** `heating` has the `plants`, each with `x` and `y`, and the buildings that were `cold` when power was last shared out, each with `x`, `y` and `cold`, which is above 0 and at most 1. Either list is absent if it is empty, and all of it if both are, as in saves from before. `carbon.lastMonth.heating` has the tonnes of heating plants in the last month, absent at 0. A plant where none can be, a cell off the map or named twice, or other numbers make a save invalid. See [Heating](UTL11_HEATING.md).

<a id="nearness"></a>

**Nearness.** `nearness` has the shares of all `jobs` and of all `people` that are near each block of 8 × 8 cells, from 0 to 1, row by row, and `null` where there is none. It is absent if nothing was measured yet, as in saves from before; the next round measures everything then. Other numbers, or lists for a map of another size, make a save invalid. See [Nearness](URB06_NEARNESS.md).

<a id="apartments"></a>

**Apartments.** A zoned cell has `isDense: true` if apartments can be built there, and its parcel the district `R5`. It is absent otherwise. With the `zone` `commercial`, it stands for [homes above shops](ECO08_MIXED_USE.md) and the district `MU4`. With `industrial`, it makes a save invalid. See [Apartments](URB06_APARTMENTS.md).

<a id="flu-guests"></a>

**Fewer guests.** `fewerGuests` in `flu` is `true` if few people may be in shops and parks while many have the flu, and absent if not. See [Flu](HLT03_FLU.md).

<a id="laboratory"></a>

**Laboratory.** `laboratory` in `flu` is `true` if the city pays one that looks for the flu, and absent if not. `agreement` is the same for an agreement with other cities to warn each other. See [Early warning](HLT06_EARLY_WARNING.md).

<a id="credit-history"></a>

**Credit history.** `creditHistory` has the `trust` of lenders from -1 to 1 and how many `paidMonths` the city had in a row. It is absent as long as the city had no bills. Other numbers make a save invalid. A save from before starts with a trust of 0. See [Credit history](GOV05_CREDIT_HISTORY.md).

<a id="culture"></a>

**Culture.** `culture` has the `funding` (`some` or `generous`; absent for none) and the `traditions`, each with a `district`, where the first is 1, and a `strength` from 0.001 to 1. `month` is when the city holds its month of culture each year: `spring`, `summer` or `autumn`, absent for none. Unknown or repeated districts, other numbers, or a field with nothing make a save invalid. See [Culture](LIF02_CULTURE.md).

<a id="winter-market"></a>

**Winter market.** `winterMarket` is `true` if the city holds a market each winter, and absent if not. See [Seasons](TOU04_SEASONS.md).

<a id="research"></a>

**Research.** `research` has the `effort` (`small`, `large` or `leading`; absent for none) and the `knowledge`, which is 0 or from 0.001 to 1. Optional `patents` is exactly three entries: filing ticks for workshop methods, precision tooling and process engineering, then nulls for unfiled stages (e.g. `[150,null,null]`). Missing means no filings; canonical saves omit that default. Non-null ticks must be positive, strictly increasing, contiguous from the first stage, and not in the future. Knowledge must be at least the last disclosed floor (0.05/0.10/0.15). Patent expiry is derived, not saved. An effort without a college, other numbers, or a field with neither effort nor knowledge make a save invalid. A historical disclosure without a college is valid and retains its floor. Optional `clinicalStudy` holds the last completed review's positive integer `tick` (no later than save tick) and integer `cases` (1–20); no hospital identifier or patient details. Missing means no completed review, null and unknown review fields are invalid. A record without any current effort or knowledge is valid history, not a knowledge floor; no format bump. Format 2 unchanged. See [Research](EDU03_RESEARCH.md).

<a id="hearings"></a>

**Hearings.** `hearings` has `since`, the tick from which the city holds them, only if it does, and what it has `owed` for them since the last settlement, only if that is above 0. A later tick than now, other numbers, or a field without either make a save invalid. See [Public hearings](LAW01_HEARINGS.md).

<a id="chronicle"></a>

**Chronicle.** `chronicle` has `events`, `years` and `notes`, each absent if empty, with the oldest first. An event has its `tick`, `what` happened and, for `residents`, how many `people`. Events are sorted by tick and then by kind, none is in the future, and a size or a first building is there once. A year has the `tick` at which it ended, `people`, `jobs`, `cash` and, unless nobody lived there, `approval` from 0 to 1. A note has the `tick` in which the player wrote it and its `text`, one line of 1 to 200 characters without control characters or needless spaces. At most 300 events, 200 years and 100 notes. Anything else makes a save invalid. A city without the field starts its chronicle when it is opened. See [Chronicle](HIS04_CHRONICLE.md).

<a id="counselors"></a>

**Counselors.** `counselors` has `paid`, only if the city pays them, and what the city `owed` them since the last settlement, only if it is above 0. Other numbers, or a field without either, make a save invalid. Older cities have no counselors. See [Counselors](HLT05_COUNSELORS.md).

<a id="leaving"></a>

**People who leave.** `leaving` has `buildings` in which most households are under stress, sorted by `cell`, each with the `months` in a row for which that is so, from 1 to 6, where 6 also means longer. `due` is the part of a person who will leave next, from 0 to below 1. `left` has who left in the last year, the oldest first: the `tick`, always the end of a month, how many `people`, and the `cause`, one of `money`, `debt`, `work`, `travel`, `services`, `supply`, `noise` and `air`. Empty parts are left out, and so is the field if all are. Anything else makes a save invalid. In an older city, nobody has left and all months count anew. Optional boolean `stressRelocation` is present only when enabled; false/missing preserves ordinary move priorities. A true choice alone is a valid Leaving state. See [Household stress](SOC04_STRESS.md).

<a id="appeals"></a>

**Petitions of firms.** `appeals` has `open`, if there is one: the `wish` (`profitTax`, `propertyTax`, `utilities` or `freight`), how many `firms` ask, the `target` from 0 to 1, the tick `until` which the mayor has time, and `isPromised`, only if the mayor promised it. `remembered` has at most four answers of the last year, the oldest first: `wish`, `tick`, `ending` as in `petitions`, and `envy`, how much residents missed when firms got lower taxes, only if it is above 0. `freight` has how many `deliveries` there had been at each of the last four ends of months, and the sum of their `delay`, the oldest first. Fewer than four firms, falling counts or more than the economy counted, other times than the end of a month or later than the mayor could have, ticks in the future and `envy` for anything else make a save invalid. The field is absent if it would be empty, and firms of an older city remember nothing. See [Petitions of firms](POL04_FIRMS.md).

An optional format-2 boolean `appeals.open.continued` records the single paid continuance on an unanswered firm appeal. Absent or false means the original deadline. True requires a non-promised appeal with `until` exactly 150 ticks after a positive filing tick divisible by 250, with filing no later than the saved tick and expiry still in the future. Null, non-boolean, pre-format-2 true and contradictory dates are refused. See [Written continuance](LAW06_APPEAL_CONTINUANCE.md).

<a id="specialties"></a>

**What a city is known for.** `specialties` has how well the city knows each trade, `known`, as numbers above 0 and up to 1, and the trade that it has `promoted`. Trades have the names that firms have in saves, but `retail` and `hospitality` make a save invalid here. The field is absent if it would be empty, and an older city starts without it. See [What a city is known for](IDN04_SPECIALTIES.md). [College-industry partnerships](IDN01_CLUSTERS.md#college-partnerships) are derived from the existing college, research, specialties and firm jobs; there is no new saved partnership state.

<a id="reputations"></a>

**Names of districts.** `reputations` has what people say about districts, by their names, as numbers from -1 to 1. Those with 0 are left out. A save is invalid if there is no such district, or if a number is 0 or not in that range. The field is absent if it would be empty, and an older city starts with ordinary names. See [The name of a district](IDN02_REPUTATION.md).

<a id="pensions"></a>

**Pensions of city staff.** `pensions` has whether they are `promised`, how much of what staff earn the city has `setAside` (`nothing`, `half` or `all`), what it has `owed` them since, and the `fund`, both in dollars that are not below 0. It is absent if the city never promised any. The settlement of the city has `pensionCost` and `savedWages`, each only if it is not 0; both are a part of the operating cost. See [Pensions of city staff](GOV04_PENSIONS.md).

<a id="reversals"></a>

**Rules that changed.** `reversals` has the rules that are `known` from the end of the last month, by their names, as numbers above 0, and `changes` of the last year. A rule that is missing is 0, as in a new city. Each change has the `tick`, the `rule`, what it was `from`, and `reversal` if it went back to what it was, or `byCouncil` if a new council took it back. Rules with levels count them in their order from 0; rates are in percent; subsidies are ten times the percent plus the trade, and inspections ten times the visits plus how strict they are. These numbers must never change their meaning. A save is invalid if a known rule is 0, or if changes are in the future or not in the order of time. The field is absent as long as all rules are as in a new city and nothing changed. An older save with other rules starts with those as known. See [Mayors who change their mind](POL08_REVERSALS.md).

<a id="emission-tax"></a>

**Tax on emissions.** `emissionTax` has the `rate` (`none`, `low`, `medium` or `high`) that factories pay for dirty air, and what was `collected` and is not in the treasury yet, in dollars that are not below 0. It is absent without such a tax. Books of firms have `emissionCost`, statements `emissionTax` in whole cents, and the settlement of the city `emissionRevenue`, each only if it is not 0. See [A tax on emissions](ENV02_EMISSION_TAX.md).

<a id="subsidies"></a>

**Subsidies for firms.** `subsidies` has the `share` of their wages that firms get, from 0 to 0.3, which `trade` gets it (`all`, `shops`, `warehouses` or `factories`), and `owed`, the dollars that the treasury has not paid yet. `moving` is `half` or `all` if the city pays that of the moves of firms that lose their building. The field is absent if the city never chose any. Statements in `firmAccounts` have `subsidy`, whole cents that are not below 0, if there was any. A save with other values is invalid. See [Subsidies for firms](ECO04_SUBSIDIES.md).

<a id="attendance"></a>

**Catch-up lessons.** Optional format-2 fields inside `attendance`: `catchUp` (bool, default false) and `recovered` (number, default 0). The latter is instruction earned per enrolled pupil in the last school round, separate from physical attendance. It must be finite and between zero and one quarter of the lesser of attendance and its complement. Disabling future lessons does not erase earned instruction. The existing `owed` balance includes their cost.

**Going to school.** `attendance` has `present`, the share of all pupils who were at school on a usual day of the last month, from 0 to 1. `meals` is there if the city pays for free meals at schools, `buses` if it runs [school buses](EDU06_SCHOOL_BUSES.md), and `owed` has the dollars for both that it has not paid yet. A save is invalid if `present` is not from 0 to 1, or `owed` is not a number or below 0. Without the field, all pupils are there until the next month ends. See [Going to school](EDU01_ATTENDANCE.md).

<a id="justice"></a>

**Criminal court docket (LAW-05).** Optional `justice.court` stores `bench` (direct, one, two) and `waiting`, a two-element array of integer half-person units for prison and training. Each count must be 0–200. Absent means direct with no cases. Direct with cases is valid during wind-down. Salary uses the existing justice bill. Format 2 and replay of untouched cities are unchanged.

**Justice.** `justice` has `sentence`, which is `warning`, `prison` or `training`: what follows for people whom the police catch from now on. `held` and `trained` are the numbers of people in prison and in training, `settled` those who found a better life after training, and `bitter` those who came out of prison worse than before. They can be fractions. `owed` has the dollars for prison and training that the city has not paid yet. A save is invalid if one of the numbers is not a number or below 0. Without the field, everyone gets a warning and nobody is held. See [Justice](LAW05_JUSTICE.md).

<a id="heritage"></a>

**Heritage.** `heritage` has `buildings`, which are the protected ones. Each has the place `x` and `y` of its lot, the tick `since` which it is protected, and `ends` if players chose to end that. `owed` has the dollars for repairs that the city has not paid yet. A save is invalid if there is no finished building at a place, a place comes twice, `since` is in the future, `ends` is not in the 300 ticks after the save, or `owed` is not a number or below 0. Without the field no building is protected.

<a id="rescue"></a>

**Cities without money.** `rescue` has `shortMonths`, which is how many settlements in a row the city could not pay in full. `loan` is there while the city owes the region money, with all that it got as `granted`, what is left as `owed`, the tick `since` which it has the last part, and the `condition`, which is `services` if the city saves on services and absent if it raised taxes. `defaulted` is the tick at which the city last refused to pay its bonds. A save is invalid if there are more such months than the city is old, `owed` is not above 0 or more than `granted`, a tick is in the future, or a department gets more than 75% of its budget while the city saves on services. Without the field the city paid all of its last bills, owes the region nothing and never refused to pay.

<a id="newspapers"></a>

**Newspapers.** `press` has the last `issues`, at most 24 and oldest first. Each has the `tick` it came out, how many `residents` there were, and if there was something to write about: what the papers `courier` and `ledger` wrote most `about` and how high the `satisfaction` with that was, the `event` of the month, and the `report` with the `trouble` that a reporter found and whether it `wasPublic`. `publicSince` is the tick since which the city publishes its books. A save is invalid if an issue is not at the end of a month, in the future or not after the one before, if a paper wrote about a matter of the other one, if a satisfaction is not from 0 to 1, or if `publicSince` is in the future. Without the field there was no issue yet.

<a id="evictions"></a>

**Evictions.** `evictions` has the `rule`, which is `threeMonths` or `sixMonths`, the tick `from` which it counts, at most 50 ticks ahead, and how many people were `evicted` in the last month, absent if none. Without the field, owners cannot evict anyone. In `housingState.unplaced`, people who lost their home because of their rent have `evicted: true`, and then `displaced` has to be true, too. `households.evicted` has their money by `lower`, `middle` and `upper` income: how many `people` they are, and the `savings` and `debt` of each in whole cents. A save is invalid if there are more of them than `unplaced` has, or none, or if an amount is below 0.

<a id="wealth"></a>

**Earlier years of incomes and savings.** `wealth` is a list of at most 10 years, the oldest first, absent before the first year ended. Each has the `tick` at which it ended, a multiple of 600, how many `households` there were and how many of them were `poor`, and how unequal incomes and savings were, as `incomeGap` and `savingsGap` from 0 to 1. A save is invalid if a year is in the future or not in order, had no households, or had more poor households than households.

<a id="household-months"></a>

**Last months of households.** `residents.months` is a list of at most 24 months, the oldest first, absent before the first month ended. Each has the `tick` at which it ended, a multiple of 50, how many `people` and `households` there were, how many were `employed` and `unemployed`, and in whole cents the `income` and `spending` of the month and the `savings` and `debt` at its end. A save is invalid if a month is in the future or not in order, has more households or workers than people, or has an amount below 0.

<a id="mobility"></a>

**Moves to other income groups.** `mobility` has how many households have `risen` and `fallen` in `thisYear` and in `lastYear`, which is absent in the first year. Without the field, as in all cities before, none did yet. The numbers can be fractions; negative or impossibly large ones make a save invalid. Households that fell keep their savings, so the most that a household can have saved is now what one with high incomes can have, whatever its band is.

**Goods in stock.** Accounts in `firmAccounts` have `stock`, what the goods in stock cost at the last settlement in whole cents, which is not below 0. Statements there have `stocked`, how much that changed, if it did, which can be below 0. Other numbers make a save invalid. Without `stock`, as in all cities before, nobody counted, and the next settlement of the firm counts neither gain nor loss from its goods. See [Profits of firms](SIMULATION.md#profits-of-firms).

**Cooling centers.** `coolingCenters` has whether public buildings are `open` in heat waves, and what is `owed` for that since the last settlement, which is not below 0. Another number makes a save invalid. Without the field they are closed and nothing is owed, as in all cities before, and a city like that leaves it out. Who goes there is not saved. See [Cooling centers](RSK02_COOLING_CENTERS.md).

**Municipal rental covenants.** Optional rentCovenants lists the stable building slot and generation, quoted gross monthly cents, term months (3, 6 or 12), and signedTick. The ceiling is floor(90% of gross cents); expiry is the regular AfterMonth market reappraisal after the final bill. Missing or empty means no covenants; empty is omitted. Reject duplicates, stale or nonprivate building identities, invalid money/term, future signatures and expired entries. No format bump. See [Rental covenants](REA05_RENTAL_COVENANTS.md).

**Factory equipment.** Temporary production tooling is separate from an account's reusable equipment stock. A firm in economyDomain.firms.firms may have equipmentShifts from 1 through 20. Only an operating or distressed manufacturer with a produced good may have it. Normally the field is absent; absent means usual rated capacity. The value counts productive shifts left, not calendar time. Closed firms and expired equipment leave it out. Purchase postings use existing firmAccounts.balances.region and firmAccounts.flows.capex in whole cents. This optional field does not change format 2. See [Factory equipment](ECO02_FIRM_EQUIPMENT.md).

<a id="factory-filters"></a>

**Filters for factories.** `factoryFilters` is `true` if factories have to filter what they emit. Another kind of value makes a save invalid. Without the field they do not have to, as in all cities before, and a city like that leaves it out. The air itself is not saved. See [Air pollution](ENV02_AIR.md).

**Wastewater reuse.** `waterReuse` is an optional boolean. Missing or false means discharge all treated effluent and omit the field on save. True enables advanced treatment at existing plants; non-booleans are rejected. Recovered water is already part of the normal tank level and is never added again on load. Last-pass readings are transient.

**Saving water.** `waterSaving` is `true` if everyone has to save water. Another kind of value makes a save invalid. Without the field nobody has to, as in all cities before, and a city like that leaves it out. Droughts are not saved, as they follow from the seed of the map. See [Droughts](RSK01_DROUGHTS.md).

**Storm crews.** `stormCrews` has whether crews are `onCall` in storms, and what is `owed` for that since the last settlement, which is not below 0. Another number makes a save invalid. Without the field there are none and nothing is owed, as in all cities before, and a city like that leaves it out. Fallen trees are in `transportation3R.incidents` like all that is in the way on streets, with the kind `hazard` and names that start with `tree:`. Storms are not saved, as they follow from the seed of the map. See [Storms](RSK01_STORMS.md).

**Flood barriers.** `floodBarriers` has whether barriers are put up in floods, as `onCall`, and what is `owed` for that since the last settlement, which is not below 0. Another number makes a save invalid. Without the field there are none and nothing is owed, as in all cities before, and a city like that leaves it out. Flooded streets are in `transportation3R.incidents` like all that is in the way on streets, with the kind `hazard` and names that start with `flood:`. Floods and the water on land are not saved, as they follow from the seed of the map and its ground. See [Floods](RSK01_FLOODS.md).

**Flu.** `flu` has whether the city is `vaccinating`, what is `owed` for that since the last settlement, and `buildings` with the cell `x` and `y` and the shares of residents who are `sick` and `immune`. A save is invalid if money is below 0, a share is not from 0 to 1, both shares are more than 1 together, or a cell is named twice or cannot be built on. `distance` says what closes while many are ill, `schools` or `schoolsAndWork`, and is left out if nothing does. Without the field nobody is ill or immune and nobody is vaccinated, as in all cities before, and a city like that leaves it out. See [Flu](HLT03_FLU.md).

**Difficulty.** `difficulty` is `sandbox`, `easy`, `usual` or `hard`. Another value makes a save invalid. Without the field a city is at the usual level, as all cities before, and a city like that leaves it out. `nextDifficulty` is the level that a player chose for later; it is never the level of now, and neither of them is the sandbox then. See [Difficulty and sandbox](GAM01_DIFFICULTY.md).

**Goals.** `goals` has `reached`, with each `goal` and the `tick` at which the city reached it, and `underWay`, with each `goal` that takes a year and the `months` in a row for which the city was good enough. A save is invalid if a goal is unknown or named twice, a tick is in the future, months are not from 1 to 11, or a goal that is reached at once has months. Without the field no goal is reached or under way, as in all cities before, and a city like that leaves it out. See [Goals](GAM01_GOALS.md). `stepByStep` is `true` if tools come step by step, and `rewards` has what the player took (`money` or `tools`) for a `goal`. Both are absent by default.

Market Street charter: format 2, no migration. The world origin `market-street-1954` selects the scenario. Optional `goals.marketStreetWonAt` records the first successful hearing (50, 100, 150 or 200), no later than the saved tick. A result on another map or outside those hearings is refused. Without the field, the scenario clock distinguishes open and missed charters; other cities have no charter.

**Policy areas.** `areas` has a `number` from 1 to 8, `cells` in order, and the rules that differ from the city: `taxes` and `funding` in percent (-50, -25, 25 or 50), `isCalm`, `isWatched`, `localSchools` and `strongBuildings` (omitted when false), and `limit` (`small` or `medium`). It is absent without areas. Saved school trips must obey any resident-only boundaries; see [School districts](EDU01_SCHOOL_DISTRICTS.md). See [Policy areas](GAM02_POLICY_AREAS.md).

**Mods.** `mods` has the whole file of each mod, in the order in which the city got them, and a mod that comes before one that it `needs`, or with one in its `conflicts`, makes a save invalid. A firm in a trade of a mod has its id as `trade`, goods of mods are `extra1` to `extra4`, and the lists of `markets` go on after three goods if one of a mod does not cost what it usually does. All are absent without mods. A save is invalid if a mod breaks [the rules](MOD07_MODS.md), or if a building, a trade or goods are unknown.

<a id="utility-condition"></a>

**Condition of utilities.** `utilityCondition` lists the power stations and water plants that are not as good as new, by name. Each entry has a `facilityId`, a `condition` from 0 to 100 and, only if it is broken down, the `repairedTick` when its crew is done. That is a multiple of 10, later than the tick of the save and at most 120 ticks away. Without an entry, or without the field, a facility has a condition of 100 and works, as in all cities before. A save is invalid if a name is there twice or is not that of a power station or water plant, or if a number cannot be. See [Breakdowns](UTL05_BREAKDOWNS.md).

**Elections.** `elections` lists the results of up to 10 past elections, oldest first: `tick`, `eligible` (adults), `votesFor`, `votesAgainst` and, only after a defeat, the `taxLimit` with the highest rate that the council allows for each zone. A save without it never had an election, and a city without one leaves it out. A save is invalid if a tick is not a multiple of 1,200, does not rise or is later than that of the save, if fewer than 100 adults could vote, if there are more votes than adults, if `taxLimit` is there after a win or missing after a defeat, if a limit is not from 0 to 0.25, or if the tax rates are above a limit that is still in force. See [Elections](POL02_ELECTIONS.md).

<a id="opponents"></a>

**Two-term charter.** Optional `charterAdopted` is the adoption tick, never in the future. A ballot has `openSeat: true` only when the incumbent could not run; its vote totals then compare continuity and change. An absent charter means unlimited terms; false flags are omitted. Election loading validates the succession sequence against retained ballots, including old ballots before adoption. See [term limits](POL07_TERM_LIMITS.md).

**Opponents.** `opponent` is who stands against the mayor in the next election: the `tick` when that began, the `topic`, as for campaigns, the `satisfaction` with it then, from 0 to 1, and `isAnswered`, only if it is true, once the city got better at it. `councilLeader` has the same fields for the opponent who won the last election, with the tick of that election and the satisfaction on that day. Cities without them leave them out. The names follow from the seed of the map and the election, and are not saved. A save is invalid if `opponent` began at a tick that is not possible for a campaign, if `councilLeader` is there without a defeat on its tick that still counts, or if a satisfaction is out of range. Once the council is content, tax rates may be above `taxLimit`. See [Opponents](POL02_OPPONENTS.md).

**Campaigns.** `campaign` is the mayor's campaign for the next election: the `tick` when it began and its `topic`, one of `work`, `homes`, `safety`, `health`, `schools`, `waste`, `supply`, `travel`, `parks` and `taxes`. A city without one leaves it out, and it ends on election day. A save is invalid if the topic is another, or if the tick is later than that of the save, before the last election day, or more than 300 ticks before the next one. See [Election campaigns](POL03_CAMPAIGNS.md).

<a id="referendums"></a>

**Referendums.** `referendums` lists what the mayor asked voters since the last election, oldest first: the `tick` of the call, the `question`, `campaign` if the mayor spoke for a yes, and, once residents have voted, the `result` with `eligible` (adults), `yes` and `no`. The question is `"bonds"` or `{"taxes": {"points": n}}` with 2, 5 or 10 points. The vote is at the first end of a month that is at least 150 ticks after the call. A city without any leaves the field out, and it ends on election day. A higher limit of taxes that voters allowed is not saved again: it follows from the result and `taxLimit`. A save is invalid if the council does not watch the money, if a call is before the election, before the vote on an earlier question or later than the save, if a vote would not be before the next election, if two questions are both about taxes or both about bonds, if a result is there before the day or missing after it, if fewer than 100 adults could vote, or if there are more votes than adults. See [Referendums](POL05_REFERENDUMS.md).

<a id="grants"></a>

**Grants.** An approved application uses the existing offer and the last settlement supplies its reapplication date. No separate application state is saved. `grants` has at most one of `offer`, `accepted` and `owed`, and `last`. An offer or an accepted grant has the `project` (`work`, `services`, `health` or `parks`), the `target` as a share, the `amount` of both halves together and `until`, the tick when the offer ends or by when the city has to be done. `owed` is what the city still has to pay back. `last` is how the last grant ended: `project`, `tick` and `isDone`. A save without the field never had an offer, and a city with none of the four leaves it out. A save is invalid if there is more than one of the first three, if a target is not above 0 or more than is enough for the project, if an amount is not above 0 or more than $250,000, if a debt is not above 0 or more than half of that, if `until` is not the end of a month, not later than the save or later than the rules allow, or if the last grant ended in the future. See [Grants](GOV03_GRANTS.md).

<a id="hotels"></a>

**Hotels.** `hotels` has the `buildings` that players built, by cell: `x`, `y`, `kind` (`hotel` or `grand-hotel`) and `guests`, two whole numbers: who came in the latest 10 ticks, and who came in the 10 before and leaves next. `collected` is the room tax since the last settlement. `roomTax` is what a guest pays every 10 ticks, one of 0, 1, 4, 6 or 8 dollars; without it, that is 2. A save without the field has no hotels, and a city without hotels, without tax to settle and with the usual room tax leaves it out. A save is invalid if a hotel is off the map, on a road, on ground where nothing can be built, on a zone, on something else that stands there or in the same cell as another hotel, if it has more guests than room, if the tax is negative or not a finite number, or if players cannot choose this `roomTax`. A settlement has `roomTaxRevenue` only if there was any. See [Hotels and visitors](TOU01_HOTELS.md). Optional strictly boolean `hotels.seasonalPricing` enables private seasonal room prices. False or absent means fixed rates; false is never emitted. A nondefault policy persists even if no hotels are built. Existing tax balances, guest cohorts and save version are unchanged.

<a id="festivals"></a>

**Festivals.** `festivals` has `planned`, `last` and `yearly`, each only if there is one. `planned` has the cell of the park, `x` and `y`, the `tick` when it is and the `price` of a ticket in dollars. `last` has the `tick` and `price` of the last festival and how many `people` came. `yearly` is the next one of a festival that is held again each year and is not planned yet, with the same fields as `planned`. It is more than 100 ticks after the save, and at most 600 after the last date that players can choose. A save without the field never had a festival, and a city with none of them leaves it out. A save is invalid if a festival is planned where no park is, not later than the save, later than players can choose or at a tick that is not a multiple of 100, if a price is not 0, 5, 10 or 20, or if the last festival was after the save, at a tick that is not a multiple of 100 or with more than 420 people. See [Festivals in parks](TOU03_FESTIVALS.md).

<a id="stadium"></a>

**The stadium.** `stadium` has its cell, `x` and `y`, the `price` of a ticket in dollars and, if there were any, up to five `matches`, oldest first: the `tick`, how many `people` watched and the two `goals`, those of the club first. A save without the field has no stadium, and a city without one leaves it out. A save is invalid if the stadium is off the map, on a road, on ground where nothing can be built, on a zone or on something else that stands there, if the price is not 10, 20, 30 or 40, if there are more than five matches, or if a match is not later than the one before, is later than the save, is at a tick that is not a multiple of 200, had more than 1,200 people or had more than five goals for a side. See [The stadium](TOU02_STADIUM.md).

<a id="training"></a>

**The college.** `training` has `graduates`, how many work who learned a trade and how many who have a degree, and `college`, if there is one: its cell, `x` and `y`, the `course`, `trades` or `degrees`, the number of `places` and how many `students` came the last time. Both numbers can have fractions, as a course takes several visits. Without a college but with graduates, only `college` is left out. A save without the field has neither, and a city without both leaves it out. A save is invalid if the college is off the map, on a road, on ground where nothing can be built, on a zone or on something else that stands there, if there are not 20, 40 or 80 places, if there were more students than places, or if a number is negative or above 1,000,000,000. See [The college](EDU02_COLLEGE.md).

<a id="libraries"></a>

**Libraries.** `libraries` lists them by cell: `x` and `y`, the `hours`, `short`, `usual` or `long`, how many people `wanted` to come the last time and how many `visitors` did. Both numbers can have fractions, as they are shares of residents. A save without the field has none, and a city without any leaves it out. A save is invalid if a library is off the map, on a road, on ground where nothing can be built, on a zone or on something else that stands there, if there are two in one cell, if more came than wanted to or than the 90 that long hours have room for, or if a number is negative or more than a billion wanted to come. Visitors can be more than the hours of now allow, as the hours may have changed since.

<a id="shelters"></a>

**Shelters.** `shelters` lists them by cell: `x` and `y`, and the number of `beds`, which is 20, 40 or 80. Who sleeps there is not saved, as it follows from the beds and from who has no home. A save without the field has none, and a city without any leaves it out. A save is invalid if a shelter is off the map, on a road, on ground where nothing can be built, on a zone or on something else that stands there, if there are two in one cell, or if it has another number of beds. See [Shelters](SOC02_SHELTERS.md).

<a id="public-homes"></a>

**City homes.** `publicHomes` has the `buildings` that the city owns, by the cell of their lot as `x` and `y`, and `collected`, the rents in dollars since the last settlement. `rent` is `half` or `reduced` if tenants pay less than usual, and absent otherwise. The buildings themselves are saved with all others. A save without the field has none, and a city without buildings and rents leaves it out. A save is invalid if no residential building is on such a lot, if a lot is there twice, if the rents are below 0 or not a number, or if someone who is not a renter with a low income lives in such a building. The report of the last settlement has the rents as `publicRentRevenue`, absent if there were none.

<a id="petitions"></a>

**Petitions.** `petitions` has `open`, if there is one: the number of the `district` from 1, what it is `about`, how many `signed`, the `target` from 0 to 1, the tick `until` which the mayor has time, and `isPromised`, only if the mayor promised it. `remembered` has those that ended since the last election, oldest first, each with its `district`, what it was `about`, the `tick` and the `ending`: `kept`, `declined`, `ignored` or `broken`. A save without the field has neither, and a city without both leaves it out. A save is invalid if there is no such district, if a petition is about work or homes, has fewer than 5 or more than 1,000,000,000 signatures or a target below 0.5 or above 1, if its time is over, is longer than the 100 or 400 ticks that there are, or does not end with a month, or if more than eight are remembered, one of them from before the last election day, from the future or before the one that precedes it. See [Petitions](POL04_PETITIONS.md).

<a id="building-identity"></a>

**Identity of buildings.** Each of `buildings.items` has a `kernelId`, a whole number: its generation times 2^32, plus its slot. `buildingIdentity` has the `generations` of all slots, which is how often each was given out, and the `free` slots, of which the last is given out next. So the identity of a demolished building stays stale. A save is invalid if only some buildings have a `kernelId`, if there are some without `buildingIdentity` or the other way round, if two are the same or one does not fit its generation, if a slot is free and in use, free twice or neither, or if a generation is 0. A slot with the highest generation, 2^32 - 1, is never free again. Saves from before leave both out, and their buildings get identities in the order of `items`. Cities that never had a building leave `buildingIdentity` out. See [ADR 0008](adr/0008-kernel-authority.md).

<a id="protests"></a>

**Protests.** `protests` has `moods`, by district: the number of the `district` from 1, how many `months` in a row it has been angry, and the tick `calmUntil` which nobody there marches again; the last two are left out if they are 0. `march` has the `district`, what it is `about`, how many `people` march, the `approval` from 0 to 1 when it began, and the tick `until` which it goes on. `talks` has the `target` for the approval and the tick `until` which a `district` waits for it. `remembered` has the `district`, the `tick` and the `outcome` of what ended since the last election, oldest first: `kept`, `waited`, `cleared` or `broken`. The closed street is one of the `incidents` on streets, and its name starts with `march:`. A save is invalid if a district does not exist or is named twice, if a share is not from 0 to 1, if nobody marches in a march, if a time is over, too far away or not the end of a month, or if something is remembered from the future or before the last election. Cities where nobody is angry leave the field out, as do all cities from before. The newspapers can name a new `event`, `protest`. See [Protests](POL05_PROTESTS.md).

<a id="casualties"></a>

**People hurt by disasters.** `casualties` has the `cause`, which is `earthquake`, `storm` or `flood`, the tick `since` which people were hurt, and the IDs of the emergencies in `incidents` that belong to it: `hurt` has those for people, and `fires` those for fires, left out if there are none. It is only about the last disaster that caused any. Emergencies in buildings that are gone are left out. A save is invalid if one of these is not known, is of another kind or is there twice, or if the time is in the future. Cities where no disaster hurt anybody leave the field out, as do all cities from before. The newspapers can name a new `event`, `hurt`. See [People hurt by disasters](RSK01_PEOPLE_HURT.md).

<a id="inspections"></a>

**Inspections of buildings.** `inspections` has how many inspectors make `visits`, which is `none`, `few` or `many`, their `strictness`, which is `lenient`, `usual` or `strict`, and the ID of the building that they saw `last`, which can be gone. `orders` has by the ID of a building the tick `until` which its owner has to repair it, and how many `fines` were paid for it, left out if there were none. `owed` is what the city has to pay the inspectors, `collected` the fines that the treasury has not got yet, `repaired` how many buildings were repaired because of an order, and `fined` the sum of all fines. `helps` is there if the city pays for repairs that owners cannot pay, and `aided` is all that it paid for that. A save is invalid if an order is for a building that does not exist, is over or ends more than 100 ticks from now, if there are orders without inspectors, or if a sum is not a number or below 0. Cities that never had inspectors leave the field out, as do all cities from before. A settlement can have `fineRevenue`. See [Inspections of buildings](LAW04_INSPECTIONS.md).

<a id="oversight"></a>

**Fraud and oversight.** `oversight` has whether the city pays `auditors`, left out if not. `fraud` has the tick `since` which an official takes money, and how much was `taken`. `scandal` has the same for a fraud that newspapers wrote about, and whether the mayor `denied` it. `last` has the `tick` at which the last one ended, its `end`, which is `audited`, `admitted`, `proven` or `forgotten`, and the money that was `returned`. Its `missing` is what those who took the money still have, left out if the city does not know them, went to court, or nothing is missing. `trial` has the tick `since` which the city is in court, and its `claim`. `judgment` has the `tick` at which the last trial ended and what it `returned`, left out if the city lost. `distrust` is the share of voters who are against the mayor for it. A save is invalid if there is a fraud and a scandal at once, a tick is later than the city, a scandal is 150 ticks old or more, a trial is 250 ticks old or more, something is missing after a `forgotten` fraud, `distrust` is below 0 or above 0.15, or a sum is not a number or below 0. Cities without any of this leave the field out, as do all cities from before. A settlement can have `unexplainedCost`. See [Fraud, scandals and oversight](POL06_OVERSIGHT.md).

## Road tolls

```ts
transportation3R: {
  tolls?: {
    points: string[]  // road cells as "x,y", row by row
    rate: number      // above 0, at most 20
    collected: number // paid by cars, not yet in the treasury
    followsTraffic?: true // absent if prices never change
  }
}
```

Without the field there are no toll points, the rate is the usual 2 and nothing is collected. A settlement has an optional `tollRevenue`, which is 0 if it is missing. A city is refused if a point is not on a road or is there twice, or if an amount is out of its range. The format stays at 1, as a missing field has a truthful meaning.

## Older V-numbered saves

Save V34 adds `isolatedAlternatePowerPlantIds`: sorted unique IDs of existing power stations whose alternate feeder exports the player isolated. V33 or older ignore this top-level field and default to no isolation. Primary generation and geometry are unchanged. See [alternate feeder isolation](UTL10_ALTERNATE_FEEDER_ISOLATION.md).

Save V33 stores a bounded ordered unemployment cohort history and last observation tick. V32 and older start with no observation. See [estimated unemployment duration](ECO05_UNEMPLOYMENT_DURATION.md).

Save V32 adds `privateCarLeftTurnBans`, a sorted list of unique live left-turn movement IDs. The live transportation runtime owns this list and removes only private-car routing permission. Loading validates all IDs against the rebuilt road graph and rejects corruption; V31 and older default to no restrictions. Existing trips, traffic queues and independently configured signals retain their state. See [directional turn restrictions](TRN02_TURN_RESTRICTIONS.md).

Player work-zone windows (TRN-06) reuse the existing transportation incident list as bounded partial closures. BLD-02 adds a complete closure using the same `road-works:` ID, zero `capacityMultiplier`, and zero `traversalPenaltyTicks`; legacy partial windows retain 0.6 and eight ticks. The existing incident owner validates capacity, a valid start/end interval and finite penalties; the command bounds newly created windows to 10–120 ticks. Format 2 gains no new fields or migration. See [temporary road works](TRN06_TEMPORARY_ROAD_WORKS.md) and [complete closures](BLD02_CONSTRUCTION_CLOSURES.md).

Save V30 adds `crossings`, the mobility scheduler's pending and active right-of-way windows. Each record identifies a live road junction by `node` and carries integer ticks `start` (inclusive) and `end` (exclusive). Walking reserves 18 ticks and cycling reserves nine. Identical windows share one record. Hydration validates the full list, rejects duplicate, expired, malformed or disconnected entries, and installs it only after validation. V29 and earlier saves migrate with an empty schedule and ignore injected windows. Display traces remain transient.

Save V29 extends V28 with `civicResidentStaff`, an array of `{ facilityId, residents }` sorted by facility ID. It contains one row per civic facility, with a nonnegative safe integer resident count no greater than that facility's staff. Hydration rejects missing, duplicate, unknown or invalid rows before returning the candidate core. Older saves ignore a forged field and attribute existing staff to regional recruitment; this preserves their staffing levels. Civic institutions own this attribution and the transaction checkpoint restores it on rollback. Save V27 remains the Phase 9.2 wastewater format, and Save V26 the Phase 9.1 water-supply format (below).

Utility, service facility, dispatch job, incident, traffic vehicle, trip, transit (stop, line, vehicle, split, depot, unit), freight vehicle/order, shipment, firm and property transaction counters must be positive safe integers above every issued canonical numeric ID retained in their respective collections. Duplicate IDs and stale or invalid counters are rejected before the owner restores state. This validates existing fields without changing the save schema; a maximum-safe-integer counter denotes an exhausted namespace. See [Entity ID counter integrity](KRN01_ENTITY_COUNTERS.md).

The firm Inspector's input stock outlook is derived on request from the firm's current stock record and active orders. It persists nothing and makes no reservations.

Freight requires a bijection between dispatched orders and vehicles carrying shipments: the order assignment, destination, commodity and quantity must agree; exports must use their named exporter. Each live shipment must have exactly one matching cargo token. Historical delivered or cancelled orders need no truck. A contradictory import is refused instead of silently reconstructing or orphaning cargo. No new fields or save format are required.

Version allocation follows [the checked reservation procedure](KRN01_ENTITY_COUNTERS.md#save-version-allocation). The current serializer remains authoritative; the JSON allocation record is repository coordination only and adds no envelope fields. Registry schema 1 begins at frozen baseline V30. Each later serialized version requires its exact task/PIN allocation to be marked landed, with the existing migration, corruption and continuation requirements unchanged.

## Terrain sculpting V31 additions

V31 adds `terrainSculpting: { revision, buildablePermissions }`. The nonnegative safe-integer revision invalidates terrain presentation caches and stale work quotes. The complete row-major boolean permission array preserves authored construction permission before slope and permanent-water filtering; hydration validates its length and consistency against every physical sample before publishing a candidate city. Existing world terrain, drainage and legacy projection retain their established fields.

V30 and earlier migrate through their unchanged hydrators, with revision zero and conservative permission copied from stored buildability. Missing provenance is never guessed. Current V31 round trips preserve the exact permission array, terrain, drainage, costs and deterministic future. Earlier serializers do not emit V31 metadata.

## Wastewater V27 additions

```ts
wastewater: {
  facilities: Array<{
    facilityId: string; // a placed `water` utility facility, sorted by facilityId
    pendingUnits: number; // safe integer, 0..150 (queueCapacityPerFacility)
  }>;
}
```

- **Ownership.** `WastewaterSystem` (`src/simulation/utilities/UtilitySystem.ts`, live core only) owns the pending queues; `UtilitySystem` still owns facility existence and placement, and `WaterSupplySystem` still owns delivered volumes (the only legal inflow basis: per-building inflow is `floor(deliveredWater × 4/5)`). The field is always emitted — `facilities: []` when no water facility is placed.
- **Validation.** Hydration validates the whole payload against the restored facility list before the candidate core is returned: `wastewater` must be an object and `facilities` an array of records. V27 compatibility accepts record order other than facility-id order and ignores additional record keys, while the authoritative `facilityId` and `pendingUnits` fields remain required. Every `facilityId` must name a placed **water** facility (unknown and non-water ids are corruption), ids must not repeat, the records must cover exactly the placed water facilities (a missing record is corruption, not an empty-queue seed — only pre-V27 migration derives empty queues), and every `pendingUnits` must be a safe integer within `0..150`. Fractional, negative or over-capacity values are rejected, never clamped. A forged payload fails the whole load and leaves nothing half-applied.
- **Migration.** V26 and older saves carry no `wastewater` (any such field on a pre-V27-labelled payload is stripped and ignored, including fractional forged pending, mirroring the V26 water-supply rule); every placed water facility derives an empty queue (0 pending — no backlog is fabricated, as there was no wastewater authority before 9.2), so a migrated surplus city whose queue stays empty continues byte-identically to an uninterrupted run. Facilities placed or migrated start empty; a facility whose road was demolished collects and treats nothing and its queue freezes.

## Water supply V26 additions

```ts
waterSupply: {
  facilities: Array<{
    facilityId: string; // a placed `water` utility facility, sorted by facilityId
    storageUnits: number; // safe integer, 0..150 (storageCapacityPerFacility)
  }>;
}
```

- **Ownership.** `WaterSupplySystem` (`src/simulation/utilities/UtilitySystem.ts`, live core only) owns the storage levels; `UtilitySystem` still owns facility existence and placement. The field is always emitted — `facilities: []` when no water facility is placed — unlike the omit-at-default fields below, because the envelope version itself changed.
- **Validation.** Hydration validates the whole payload against the restored facility list before the candidate core is returned: `waterSupply` must be an object, `facilities` an array of records, every `facilityId` must name a placed **water** facility (unknown and non-water ids are corruption), ids must not repeat, the records must cover exactly the placed water facilities (a missing record is corruption, not a full-storage seed — only pre-V26 migration seeds full), and every `storageUnits` must be a safe integer within `0..150`. Fractional, negative or over-capacity values are rejected, never clamped. A forged payload fails the whole load and leaves nothing half-applied.
- **Migration.** V25 and older saves carry no `waterSupply` (any such field on a pre-V26-labelled payload is stripped and ignored, mirroring the V25 curb-regulation rule); every placed water facility starts with full storage (150), so a migrated surplus city continues tick-identically to an uninterrupted run and a migrated deficit city gains one documented buffer discharge. Facilities placed or migrated start full; a facility whose road was demolished produces nothing and its storage freezes.

## Curb regulation overrides V25 additions

```ts
transportation3R: {
  parking: {
    // ...every earlier field unchanged, plus only when some segment carries an override:
    curbRegulationOverrides?: Array<{
      segmentId: string                                  // street segment: the inspected road cell's "x,y" key
      regulation: "none" | "metered" | "loading" | "permit" | "no-parking" | "time-limited"
    }>
  }
}
```

- **Ownership.** `ParkingAuthoritySystem` owns the overrides beside the meter rate; no second store exists. A segment is one road cell — the stretch of street fronting the buildings whose curb spaces are derived from that cell (two spaces per frontage cell). Derivation groups a building's frontage cells by effective regulation (override where set, otherwise the building's derived default), so an override reprices only its own segment's spaces: metered and permit curb take the existing prices scaled by `meterRateMultiplier`, the other regulations are free, and `no-parking` removes the spaces from legal parking. Uniform frontage keeps the historical single `inv:curb:<building>` facility; mixed frontage splits into `inv:curb:<building>#<regulation>` groups with the same total capacity.
- **Omitted at the default.** When no segment carries an override, `curbRegulationOverrides` is absent entirely — the same rule as `parking.meterRateMultiplier` at its default of 1 and `signalTimings` at no overrides — so pre-V25-shaped snapshots stay byte-identical.
- **Validation.** Hydration validates entries in `validateTransportationReferences` before any restore: every `segmentId` must name a known, non-arterial road cell in the save's own roads (arterials carry no curb spaces), segments must not repeat, and every regulation must be in the enum above. Only an absent field means no overrides — a present null or other non-array is corruption. The parking restore re-validates the list atomically before swapping state. A forged override fails the whole load and leaves nothing half-applied.
- **Migration.** V24 and older saves carry no `curbRegulationOverrides` (any such field on a pre-V25-labelled payload is stripped and ignored, mirroring the V24 signal-timing rule); every segment restores with its building-derived regulation, which reproduces the pre-V25 behaviour tick-for-tick, so a migrated save continues identically to an uninterrupted run. Overrides are also purged on a network rebuild when their segment is demolished or rebuilt as an arterial.

## Signal timings V24 additions

```ts
transportation3R: {
  intersections: {
    // ...every earlier field unchanged, plus only when some junction carries an override:
    signalTimings?: Array<{
      junctionId: string                                  // junction carrying the override
      timing: {
        cycleTicks: number                               // sum of the four durations
        horizontalThroughTicks: number                   // default 30
        horizontalLeftTicks: number                      // default 10
        verticalThroughTicks: number                     // default 30
        verticalLeftTicks: number                        // default 10
        phaseOffsetTicks: number                         // default 0; 0 <= offset < cycleTicks
      }
    }>
  }
}
```

- **Ownership.** `IntersectionControlSystem` owns the overrides beside the control overrides; timing is independent of control type (a warrant-signal junction may carry timing, and timing on a stop-controlled junction is stored but inert). No phase index is persisted: permission derives the phase from tick, offset and cycle.
- **Omitted at the default.** When no junction carries an override, `signalTimings` is absent entirely — the same rule as `parking.meterRateMultiplier` at its default of 1 — so pre-V24-shaped snapshots stay byte-identical.
- **Validation.** Every field must be a safe integer, `cycleTicks` at least 4, every duration at least 1, the four durations summing exactly to `cycleTicks`, and `0 <= phaseOffsetTicks < cycleTicks` (rejected, never normalized). Hydration validates entries in `validateTransportationReferences` before any restore — an unknown junction throws like a control reference (junctions are rebuilt from the save's roads first, so a missing junction is corruption, not stale bookkeeping to prune) — and the intersection restore re-validates atomically before swapping state. A forged timing fails the whole load and leaves nothing half-applied.
- **Migration.** V23 and older saves carry no `signalTimings` (any such field on a pre-V24-labelled payload is stripped and ignored, mirroring the V23 roadway-target rule); every junction restores with the default 80-tick timing (30/10/30/10, offset 0), which reproduces the pre-V24 behaviour tick-for-tick, so a migrated save continues identically to an uninterrupted run.

## Crash roadway targets V23 additions

```ts
services: {
  incidents: Array<{
    // ...every earlier field unchanged, plus when this incident is a crash response:
    roadwayTarget?: {
      // recorded at creation, never re-derived
      crashId: string; // transportation crash id: crash:<tick>:<segmentId>:<severity>
      segmentId: string; // the crash segment id, also embedded in crashId
      anchorNodeId: string; // roadway destination node (n:<x>,<y>), a segment endpoint
      laneIds: readonly string[]; // lanes the crash closed
    };
  }>;
  jobs: Array<{/* ...the identical roadwayTarget on the spawned job */}>;
}
```

- **Ownership.** `SimulationCoreBase.dispatchCrashResponse` records the target once, when the crash creates its incident and job; `ServiceDispatchSystem` reads the job field directly to route the responder to the anchor node. No saved state is inferred from tick, kind, severity or building position. The incident record is anchored to the nearest occupied building at any distance (the building only carries the record; its distance from the crash never drops the crash). When no occupied building exists anywhere, or the segment has no anchor, no incident or job is created and the unanswered response is instead recorded as a failed entry in the existing `services.incidentOutcomes` list — no new persisted state, so this needs no save-version change. A job that no station, vehicle or route can take stays `waiting` (retried on the 10-tick service-loop cadence) until its pruned crash record cancels it and the incident resolves as failed — a bounded wait: at most `min(6, 1 + floor(segments/40))` crashes are active at once, and records are pruned after their duration plus the 300-tick crash history. Hydration validates `services.incidentOutcomes` before restoring it (known kind `fire`/`police`/`medical`, boolean `success`, finite non-negative integer `responseTicks`, at most 128 entries); forged entries reject the load.
- **Validation.** Hydration checks every target against the raw input before any candidate state is built: exact shape, crash id format and embedded tick/severity, `segmentId` equal to the crash segment, the anchor equal to one of that segment's endpoint cells, incident/job agreement (exactly one incident per targeted job, counting untargeted incidents too — a duplicate incident claiming a targeted job is rejected — with matching police/medical/fire job type), and no duplicate active claim on one crash. An active incident/job pair must additionally reference a transportation crash present in the save whose segment, lanes, start tick and required response match the target, with the anchor cell present among the save's road cells. Terminal pairs (completed or cancelled calls) are shape- and agreement-checked only, because their crash record may legitimately have been pruned after the call ended — unless a vehicle is still outbound or servicing for the job: a failed job may only be held by a returning vehicle (recall keeps `currentJobId` while driving home) or an idle one, and a completed job may be held by no vehicle at all (the vehicle system resets the vehicle before dispatch marks the job completed), so those forgeries are rejected by name. A returning pair that no vehicle is actively serving keeps the same narrow returning exemption as the runtime invariant: a pruned (missing) crash record is skipped and its anchor cell may have been demolished, but a crash record that is present is still compared in full (kind, segment, lanes, start tick and required response), and the returning targeted job must be held by exactly one returning vehicle (held by none or in another state, it would stick in returning forever). A forged target, a job whose incident is missing, a roadway mismatch or a duplicate responder job rejects the load and leaves nothing half-applied.
- **Migration.** V22 and older saves carry no roadway target; any such field is stripped and their incidents keep building-access dispatch. No responder job is invented for a crash that is already open at migration — an existing crash with no job in a migrated save is valid.

## Development finance V22 additions

```ts
developmentFinance: {
  projects: Array<{
    // ...every V17 field unchanged, plus:
    postedDrawCents: number; // cash principal draws posted to the ledger, integer cents
    postedInterestCents: number; // capitalized interest posted to the ledger, integer cents
  }>;
}
realEstate: {
  owners: Array<{
    // ...every V14 field unchanged, plus:
    constructionDebtCents: number; // construction draws + capitalized interest posted, integer cents
  }>;
}
```

- **Posted balances (7R).** Each registry pass advances a live project by posting its draw and interest targets at that tick less what was already posted, and records the result here. Cash draws fund only the pro forma loan net of its interest carry (the loan already finances the carry); the carry capitalizes into the developer's construction debt reaching the carry at completion, so total construction debt at completion equals the pro forma loan exactly. Construction draws and interest post only to `constructionDebtCents`, never to general ledger debt, so sale and rent auto-repayment — which repay general debt only — can never shrink construction debt below the posted balances mid-build. The completion targets are snapped to integer cents — draws are the rounded loan net of the rounded carry — so that equality holds for every loan/carry pair, and each target curve stays non-negative and non-decreasing. Closing a project — completion or cancellation — repays exactly `postedDrawCents + postedInterestCents` in cash out of construction debt and clears exactly that amount, so the developer bears the carry itself; repaying more than the recorded construction debt throws rather than clamping. Closing happens at release time: when a commitment is released, cancelled or bulldozed, the developer market notifies the live core synchronously and the project is repaid and removed in that same tick (several releases in one tick settle in sorted award-id order), always before the next registry posting pass, so no saved state can contain a project without a live commitment.
- **Validation.** A genuine V22 save must carry both posted balances on every project and `constructionDebtCents` on every owner as present non-negative safe integers. Posted balances must not exceed their completion targets in integer cents (the rounded loan net of the rounded carry, and the rounded carry) and, for every project, must equal the targets at the most recent registry pass at or before the save tick that the project tick and progress allow. There is no wholly-unposted exemption and no bound-only tier for projects without a commitment: zeroing every posted balance and construction debt in a save whose projects are past their start is rejected as inconsistent with project progress, because the V21 migration below posts that catch-up during hydration, so every genuine V22 save already carries it. Every project must have a live developer-market commitment; a project without one is rejected by name (`invalid development finance project <awardId> has no live developer commitment`), however its balances are forged, so deleting the commitment and zeroing the balances plus `constructionDebtCents` to hide debt cannot pass. Every owner's construction debt must equal exactly the sum of its open projects' posted balances. Every project is also cross-checked against its developer-market commitment before any state is built: `startTick` against the commitment's `awardTick`, `developerId` against the commitment's developer, `completionTick` against the commitment's `completionTick` plus the pro forma's `delayTicks`, `scheduleTicks` against completion minus start, and a developer with posted balances must exist as a real-estate owner; each mismatch throws naming the forged field. Hydration checks all of this against the raw input before any candidate state is built, and the finance book's and ledger's strict restores re-validate their own fields before committing — a failed restore leaves the existing snapshot unchanged — so a forged balance fails the load and leaves nothing half-applied.
- **Migration.** V21 and older saves carry no posted balances and no construction debt; their projects and owners restore at zero and hydration then posts, for each live project, the draw and interest targets for the most recent registry pass — floor(save tick / registry cadence) × cadence — exactly as the registry pass at that tick would have. A save with no projects past their start posts nothing. The migrated core therefore carries the same posted balances, construction debt and drawn cash a native V22 run had at the save tick, its first registry pass after load posts nothing twice, and a project loaded mid-construction later repays exactly what was posted to it, the catch-up included. A V21 project whose commitment had already left under the old pass-only settlement (restoring at zero posted balances) is settled during hydration, so the migrated core never re-saves an orphan project. On the live core a cancellation between passes stops postings at the last posted balance and repays it at cancellation time.

## Life cycle V21 additions

```ts
householdLifeCycle: {
  carriedBirths: number; // fraction of a birth accrued, 0..1
  carriedDeaths: number; // fraction of a death accrued, 0..1
  totals: {
    // weighted people since the city began
    births: number;
    deaths: number;
    graduations: number;
    cameOfAge: number;
    retirements: number;
    leftHome: number;
  }
  lastMonthTick: number; // -1 before the first month
}
```

- **Moves between household types (8.2).** Every 50 ticks is one month, and yearly rates are applied each month. These events keep every home's headcount:
  - young singles come of age at 1/7 a year;
  - working-age singles and couples retire at 1/40 a year;
  - families and single parents see their children leave home at 1/18 a year. The parents stay as a couple or single, and the children form young single households with a quarter of their band's starting savings.

  Youth in further education graduate after four years; graduations are counted.

- **Births and deaths.** Couples have children at 8% a year (two children, becoming a family) and singles at 1.5% (becoming single parents). Seniors die at 4% a year: a single senior leaves, or a senior couple becomes a single senior.
- **Whole people.** Births and deaths accrue citywide and happen in whole people, spread across homes by their rates. A birth also needs room in its building's units for that tenure: the room is the vacancy when the month starts plus the places freed by the senior deaths planned this month in the same building and tenure, so births still happen in a saturated city as deaths free room (bounded by those deaths and any vacancies), and a birth claimed this month is in place before the next legacy refill can give the vacancy to a new arrival. Planned births are shared across homes in proportion to their expected births, capped by that room and by each home's eligible households, and scaled down to a whole number. The fraction carries to the next month, up to one whole birth: `carriedBirths` stays the 0..1 fraction defined by V21, accrual beyond one whole birth while no room frees does not accumulate, and no new save version is added for this fix. Coming of age, retirement and children leaving home are likewise drawn from the household weights at the start of the month, so moves do not cascade within a month. The residents placed in each home and the population change by the same whole number, so housing has no one to add or remove.
- **Validation.** Negative totals, carried fractions outside 0..1, and a bad month tick fail the load. Each total is also bounded by what the months that have actually run could accrue — at most 10^7 weighted events a month, a level that would take over 8×10^8 residents in the affected groups at the fastest flow, with one extra month of slack — so a total such as 10^15 fails the load. Hydration also rejects a `lastMonthTick` later than the save's clock tick, and every total is capped absolutely at 10^12, so inflating the month tick and the clock tick together cannot loosen the bound.

### V20 → V21 migration

Loading V20 or older starts with no carried fractions and no life events counted. The life cycle starts at the next month.

## Households V20 additions

Save V20 is the households (Phase 8 slice 1) format. It is the complete V19 envelope plus one authoritative `households` field. Save V19 remains the explicit redevelopment format.

```ts
households: {
  cohorts: Array<{
    // sorted by building, band, tenure and type
    buildingId: string; // the home the housing system placed them in
    band: "lower" | "middle" | "upper";
    tenure: "renter" | "owner";
    type:
      | "young_single"
      | "single"
      | "couple"
      | "family"
      | "single_parent"
      | "senior_single"
      | "senior_couple";
    households: number; // weight: how many such households, > 0
    savings: number; // cents per household (registry-local shadow balance; never posted to the ledger)
    debt: number; // cents per household (registry-local shadow balance; never posted to the ledger)
  }>;
  formedHouseholds: number; // households that have arrived, weighted
  lastSettledTick: number; // last monthly settlement, -1 before the first
}
```

- **Membership (8.1).** Each household type has a fixed membership by age group: children (0-17), youth (18-24), adults (25-64) and seniors (65+). A family has two adults and two children, a single parent one adult and one and a half children, and a senior couple two seniors. People are not stored. Their age, education (by income band) and activity (school, work, looking for work, retired) are derived from household membership and the city's employment rate.
- **Following housing.** Every tick, each building's households are brought in line with the residents the housing system placed there, by income band and tenure. New residents arrive as their band's mix of household types, with savings of the band's savings months of income. Residents leaving take a proportional share of every household type there. Household members always equal the housed residents — the residents the housing system placed. Residents it could not place (the unplaced) are in no cohort, so members can be fewer than the aggregate population.
- **Money.** Every 50 ticks is one month. Each household earns its band's income: working households earn 35% of it with nobody employed, rising to all of it at full employment, and senior households earn 60% as a pension. Living costs take a band share of that income, and the household pays the building's posted rent or its owner cost. A surplus repays debt first and then goes to savings. A shortfall draws savings down and then becomes debt. These savings and debt balances are registry-local shadow money (Phase 8 audit decision F7): settling a month posts nothing to the property ledger — whose `households` account collects rent and sale proceeds separately — or to the treasury, and the registry rent a cohort pays is never reconciled with the ledger rent. Posting household savings and debt to the ledger is scoped to a later Phase 8 slice.
- **Validation.** Unknown bands, tenures or household types, non-positive weights, negative or non-integer money, and duplicate cohorts fail the load. Hydration also cross-validates the cohorts against the candidate core's housing placements and population before restoring any of them — the same pure per-allocation check as the `households-match-housing` invariant — so a cohort whose building, band and tenure match no placement, per-allocation cohort people that disagree with placed residents beyond tolerance, empty cohorts while residents are housed, or housed plus unplaced residents that do not account for the population all reject the load and leave nothing half-applied. Per-household savings are further bounded by starting savings plus the band's maximum monthly surplus for each month actually settled (plus one slack month). Debt and `formedHouseholds` carry only the finite, non-negative checks: debt also accrues housing costs and arrivals depend on historical placements, so no bound in elapsed ticks or current population provably contains every genuine run — implausibly large finite debt/`formedHouseholds` values remain a known limitation (both are registry-local shadow state that cannot affect headcount conservation). Mutations that change housing placements between ticks (bulldozing a residential building, road and zoning edits, development-policy changes, housing-state restore, site-assembly execution) reconcile households in the same call, so a genuine save taken at any point between ticks holds consistent households and loads. This stricter validation is a deliberate tightening within V20 and later envelopes, not a new save version: every internally consistent genuine save still loads, but corrupt or forged V20/V21 saves that earlier hydrators accepted (for example a cohort in a nonexistent building, or a blanked-out cohort list) now fail with a clear error instead of silently self-healing on the next tick.

### V19 → V20 migration

Loading V19 or older forms households from the residents already placed in each building, as new arrivals of their income band with starting savings.

## Redevelopment V19 additions

Save V19 is the redevelopment (7R slice 6) format. It is the complete V18 envelope plus one authoritative `redevelopmentSafeguards` field. Save V18 remains the explicit planning format.

## Redevelopment V19 additions

```ts
redevelopmentSafeguards: {
  cases: Array<{                                // the 24 most recent settled redevelopments
    tick: number
    buildingId: string                          // the residential building replaced
    awardId: string                             // the developer award that replaced it
    displacedRenters: number                    // weighted rented units
    displacedOwners: number                     // weighted owner-occupied units
    assistance: number                          // relocation aid paid, in cents
    buyouts: number                             // owner buyouts paid, in cents
    loansRepaid: number                         // household mortgages paid off
  }>
  approved: number                              // redevelopments settled
  blocked: {                                    // award attempts stopped, by safeguard
    'relocation-capacity': number
    'lower-income-protection': number
    'net-loss-of-homes': number
  }
  displacedRenters: number
  displacedOwners: number
  assistancePaid: number                        // cents
  buyoutsPaid: number                           // cents
}
```

- **Screening (7R.9).** Before planning, every award that would replace an occupied residential building is checked against the city's housing units, in this order:
  - relocation capacity: the homes listed for rent, listed for sale or vacant elsewhere must hold every displaced renter and owner;
  - lower-income protection: the lower-income share of displaced renters, scaled by the lower-income relocation protection policy, must fit in rentals listed elsewhere at rents lower-income households can afford;
  - net loss of homes: the replacement must hold at least as many homes as it displaces (resident capacity / 2.5).
    A blocked award is cancelled with full capital recovery and counted. These checks add to the V7 redevelopment safeguards; they do not replace them.
- **Settlement.** When a redevelopment closes financing, the developer pays each displaced renter three months of the building's posted rent and buys each owner-occupied home at 110% of its asking price. The building's household mortgages are paid off. Payments move from the developer to the ledger's `households` account; lenders cover a developer's shortfall as debt, so the ledger still balances.
- **Validation.** Negative or non-integer counts, more than 24 cases, and more cases than approvals fail the load.

### V18 → V19 migration

Loading V18 or older starts with no cases and zero counts. Redevelopments already under way keep going, and every award from the migration on is screened.

## Planning V18 additions

Save V18 is the planning (7R slice 5) format. It is the complete V17 envelope plus one authoritative `planning` field. Save V17 remains the explicit development-finance format.

## Planning V18 additions

```ts
planning: {
  entitlements: Array<{
    // open applications and unused permits
    key: string; // `${lotId}|${definitionId}`
    lotId: string;
    definitionId: string;
    zone: "residential" | "commercial" | "industrial";
    variance: boolean; // needed a variance hearing
    filedTick: number;
    zoningTick: number; // zoning check or variance hearing ends
    reviewTick: number; // planning review ends
    permitTick: number; // permit issued; financing may close from here
    expiresTick: number; // permit lapses
  }>;
  approvals: Array<{
    awardId;
    key;
    variance;
    filedTick;
    permitTick;
    startTick;
  }>; // projects under way
  filed: number;
  variances: number;
  expired: number;
  started: number;
  financingFailed: number;
}
```

- **Stages (7R.8).** A developer award with no entitlement for its lot and building type files an application. The award is cancelled with full capital recovery, and the application moves through its stages on a schedule fixed when it is filed:
  - concept: 5 ticks;
  - a zoning check (10 ticks), or a variance hearing (60 ticks) for a building above its zone's by-right intensity (medium for residential and commercial, high for industrial);
  - planning review: 30 ticks, skipped for low-intensity by-right buildings, which get administrative approval;
  - permit: 10 ticks.
- **Financing close and construction.** Once the permit has issued, the next award for that lot and building type goes to financing close. If financing closes, construction starts and the permit is used; if not, the permit stays valid for a later award. Entitlements run with the land, so any developer may use one. Unused permits lapse 500 ticks after they issue; expired permits are swept on the 50-tick registry pass even when no new award arrives, as well as at admission.
- **Policy.** The residential density bonus makes high-intensity housing by-right. The permitting cost reduction shortens review and permit by the same share.
- **Validation.** Mismatched keys, unknown zones, stage ticks out of order, and more started, lapsed or open applications than were filed fail the load.

### V17 → V18 migration

Loading V17 or older starts with no applications. Projects already under way keep going, and every award from the migration on needs a permit.

## Development finance V17 additions

Save V17 is the development-finance (7R slice 4) format. It is the complete V16 envelope plus one authoritative `developmentFinance` field. Save V16 remains the explicit mortgages format.

```ts
developmentFinance: {
  projects: Array<{
    awardId: string; // the developer award; its commitment keeps this id across saves
    buildingId: string; // the building id the award was made for
    developerId: string;
    lenderId:
      "lender:community_bank" | "lender:regional_bank" | "lender:pension_fund";
    contractorId:
      | "contractor:corner_builders"
      | "contractor:metro_construction"
      | "contractor:heavy_works";
    crews: number; // 1..the contractor's crews
    startTick: number;
    completionTick: number; // start plus the schedule, delay included
    escalation: number; // boom cost escalation, 0..0.3
    proForma: {
      // dollars, finite
      landAcquisition;
      demolition;
      hardCost;
      sitePreparation;
      softCost;
      fees;
      interestCarry;
      totalCost;
      scheduleTicks;
      delayTicks;
      leaseUpTicks;
      netOperatingIncome;
      capRate;
      value;
      loan;
      equity;
      rate;
      debtServiceCoverage;
      irr;
      equityMultiple;
    };
  }>;
  admitted: number;
  completed: number;
  cancelled: number;
  deferredForContractors: number;
  refusedFinancing: number;
  refusedEquity: number;
}
```

- **Contractors (7R.7).** Each award needs crews. A project takes one crew per $100k of hard cost, up to 8 crews. It goes to the cheapest contractor with enough free crews:
  - Corner builders: 4 crews, 8% markup;
  - Metro construction: 6 crews, 6% markup;
  - Heavy works: 8 crews, 7% markup.

  Crews are busy until the project's completion tick. When no contractor has room, the attempt is counted as deferred for contractors, the award is cancelled and the developer recovers its capital in full; the site stays open to a later bid.

- **Construction booms.** Above 60% city-wide crew use, labor and material costs escalate by up to 30% and the finance schedule stretches by up to half. The pro forma's `scheduleTicks` is `constructionTicks + delayTicks`, and its completion tick remains the immutable commitment finish plus `delayTicks`. For newly admitted delayed awards, the same `delayTicks` extends the physical prefab completion recorded in the inherited building record, and the existing commitment `releaseTick` holds equity until stabilization after the later of those two dates. Zero-delay awards and already-saved in-flight dates keep their previous behavior. Existing fields still carry their original meanings; no migration or new save version is needed.
- **Lenders (7R.7).** The cheapest lender that accepts makes the construction loan:
  - Pension fund: 75% loan-to-cost, 1.2× minimum coverage, 1.8% spread, $8M exposure;
  - Regional bank: 75%, 1.25×, 2.2%, $4M;
  - Community bank: 65%, 1.3×, 3%, $1.5M.

  The loan is the developer's leverage cut to the lender's loan-to-cost limit. Coverage is net operating income over 25-year amortizing debt service. Exposure counts open loans until the developer's commitment is released.

- **Equity.** Any equity above what the developer set aside at award must fit within its free capital. If it does not, the lender may make a stretch loan up to its own loan-to-cost limit, still subject to coverage. If that is not enough, the project is refused.
- **Pro forma (7R.6).** The pro forma covers:
  - land acquisition and demolition (with relocation);
  - escalated hard cost with the contractor's markup;
  - site preparation, soft costs and 1.5% permit fees;
  - interest carry on an average half-drawn loan over the schedule, itself financed;
  - net operating income, cap rate and stabilized value;
  - the debt and equity split, coverage, equity multiple and an IRR over the schedule plus the 100-tick lease-up.
- **Closing.** A project settles when its commitment leaves the developer market — released, cancelled or bulldozed — in that same tick (several releases in sorted award-id order), repaying exactly its posted balances: completed after the lender finish unless the bulldozed building was still physically under construction. An independently extended equity hold does not change whether a building was occupied. The 50-tick registry pass's reconcile sweep is only a safety net, so no save can carry a project without a live commitment.
- **Ledger posting since V22.** Construction finance is posted to the property ledger (see Development finance V22 additions above): cash draws and capitalized interest accrue to each developer's `constructionDebtCents`, never to general ledger debt. Developer equity stays the V7 developer capital, and physical construction keeps the award's schedule.
- **Validation.** Unknown lenders or contractors, more crews than the contractor fields, a loan above total cost, non-finite pro forma values, or closed and open projects that outnumber admitted ones fail the load. Summed across projects, the crews of projects under way at any start tick must fit the contractor's crews, and the summed loans must fit each lender's exposure limit; projects whose intervals do not overlap may sum past a crew cap in one snapshot, since a later project is admitted only after the earlier crews free up.

### V16 → V17 migration

Loading V16 or older starts with an empty book. Projects already under way keep their V7 commitments and finish without a pro forma. Only awards from the migration on are underwritten.

## Mortgages V16 additions

Save V16 is the mortgages (7R slice 3) format. It is the complete V15 envelope plus one authoritative `mortgages` field. Save V15 remains the explicit property-markets format.

```ts
mortgages: {
  loans: Array<{
    loanId: string; // mortgage:N, below nextLoan
    buildingId: string; // the building the financed home is in
    band: "lower" | "middle" | "upper"; // the borrowing household's income band
    principal: number; // cents, >= 1
    balance: number; // cents, 1..principal
    rate: number; // annual rate, integer x1,000,000
    payment: number; // level monthly payment, cents
    originatedTick: number;
    monthsPaid: number;
  }>;
  nextLoan: number;
  originated: number;
  originatedVolume: number; // cents
  cashPurchases: number;
  rejectedApplications: Record<"lower" | "middle" | "upper", number>;
  interestPaid: number; // cents
  principalRepaid: number; // cents
  prepaid: number;
}
```

- **Collateral scenarios.** The Housing report reads these balances and the existing per-home appraisal. Price scenarios and report results are not serialized; choosing one never edits or posts to the city.
- **Underwriting (7R.5).** Each home sale is split across buyer income bands in proportion to the city's owner-occupiers.
  - A buyer seeks its band's target loan-to-value: 96.5% for lower-income, 90% for middle-income and 80% for upper-income households.
  - The housing payment, which is debt service plus property tax, insurance and maintenance, may not exceed 36% of the band's monthly income. When it would, the loan shrinks.
  - The rest is the down payment, which must fit within savings of 4, 10 or 30 months of income.
  - A buyer that does not qualify is counted as a rejected application, and the next higher band tries. A home that no band can finance is a cash purchase.
- **Rates and terms.** Loans run 30 years at the market interest rate plus 0.5%. Loans above 80% loan-to-value pay a further 0.75%.
- **Service.** One market cycle (50 ticks) is one month. Each loan pays its level payment from `households` to `lenders` in the property ledger, splitting it into interest and principal. The last scheduled payment settles any cent rounding. Lenders fund new loans the other way, so the ledger still balances.
- **Exits.** A building keeps no more loans than owner-occupied homes. When owners leave, the newest loans are paid off at resale.
- **Owner cost.** The inspector breaks a building's monthly owner cost into financing (the average payment of its loans), property tax (0.75%), insurance (0.35%) and maintenance (0.4%) a year. Together these three are the V7 1.5% carrying rate.
- **Validation.** Duplicate or out-of-sequence loan ids, unknown bands, a balance above principal, a payment below the first month's interest on the principal, and non-integer amounts fail the load.

### V15 → V16 migration

Loading V15 or older starts with an empty mortgage book. Homes owned before then are owned outright, so no debt is invented. Only sales from the migration on are financed.

## Property markets V15 additions

Save V15 is the property-markets (7R slice 2) format. It is the complete V14 envelope plus one authoritative `propertyMarkets` field. Save V14 remains the explicit owners-and-ledger format.

```ts
propertyMarkets: {
  listings: Array<{
    buildingId: string; // a residential building
    rentPremium: number; // integer, x10000; 6000..18000 (0.6..1.8 of appraised rent)
    pricePremium: number; // integer, x10000; same bounds, on the asking price
    rented: number; // rented units at the last market cycle
    owned: number; // owner-occupied units at the last market cycle
    leases: number; // leases signed since first listed
    sales: number; // homes sold since first listed
  }>;
  comparables: Array<{
    // the last 48 home sales, oldest first
    tick: number;
    buildingId: string;
    units: number;
    pricePerUnit: number; // cents
    appraisalPerUnit: number; // cents
  }>;
  priceIndex: number; // integer, x10000; 6000..16000
  leasesSigned: number;
  homesSold: number;
  rentCollected: number; // cents, of all landlords since ECO-08
  saleVolume: number; // cents
}
```

- **Rental market (7R.3).** Every 50 ticks each landlord reprices its building from rental vacancy (units listed for rent ÷ rental stock):
  - above 8% vacancy the rent premium falls, by at most 3% a cycle;
  - below 3% vacancy it rises by 2% a cycle;
  - in between it holds.

  The posted rent is the appraised rent times the premium, and it is what households see when choosing housing. Rented units pay one posted rent each cycle, from `households` to the owner in the ledger; the owner's debt is repaid first. New leases are the increase in rented units.

- **For-sale market (7R.4).** Homes that become owner-occupied were sold. The asking price is the appraisal times the price index and the building's price premium. The buyer's offer is discounted by a quarter of the share of homes still listed, and never falls below 90% of asking, the seller's reservation price. A sale is recorded only when its proceeds actually move to a registered owner: the comparable, the sale counters and the returned mortgage sale all sit inside that collection, as with rent, so an ownerless building's increase feeds none of them.
- **Price index.** The median sale-to-appraisal ratio of the comparables. With fewer than eight comparables it is blended toward 1 in proportion, and it is bounded to 0.6–1.6.
- **Ledger.** `realEstate.balances` gains a `households` account. A V14 ledger without one reads it as zero.
- **Validation.** Premiums and the index outside their bounds, duplicate listings, more than 48 comparables, or non-integer counts and amounts fail the load.

### V14 → V15 migration

Loading V14 or older starts with no listings. The next market cycle sees each building for the first time: it records the occupancy in place without counting it as leases or sales and without collecting any rent. No market history is invented.

## Real Estate V14 additions

Save V14 is the Real Estate Capitalism (7R) owners format. It is the complete V13 envelope plus one authoritative `realEstate` field. Save V13 remains the explicit Economy 2.0 (6R) format.

```ts
realEstate: {
  owners: Array<{
    ownerId: string; // a parcel holder or a party to a property transaction
    kind:
      | "household"
      | "landlord"
      | "developer"
      | "firm"
      | "institutional"
      | "government";
    cash: number; // integer cents
    debt: number; // integer cents owed to lenders, >= 0
    purchases: number;
    sales: number;
  }>;
  balances: Record<"lenders" | "municipal" | "region" | "households", number>; // integer cents; households since V15
  lastPostedTransaction: number; // sequence of the last property:tx:N posted to the ledger
  transfers: number;
  transferVolume: number; // cents
  transferTaxes: number; // cents
}
```

- **Owners.** Every 50 ticks each parcel holder is registered, and its kind is fixed at first registration and persisted as recorded; loading never reclassifies an owner:
  - developers stay developers (a seeded developer-market id, or a `developer:` id);
  - an original owner (`owner:<parcel>`) is a household when its building is mostly owner-occupied, ties going to household;
  - it is a landlord when the building is mostly rented, or an institutional investor at 40 units or more;
  - it is a firm for commercial and industrial buildings;
  - every other holder carries its kind in its id prefix: `firm:` is a firm, `landlord:` a landlord, `investor:` and `institutional:` institutional investors, `household:` a household, and `city`, `city:`, `municipal*` and `government:` ids are government;
  - any other id prefix has no known kind and classification throws rather than guessing.
- **Ledger.** Each committed property transaction newer than `lastPostedTransaction` posts once, in sequence:
  - the buyer pays the price to the seller and a 1% transfer tax to the municipality;
  - lenders finance any shortfall as debt;
  - the seller repays its debt from the proceeds.

  Amounts are integer cents, and owner cash plus the named balances always sum to zero. A transaction rolled back by a rejected mutation never posts.

- **Units.** Housing units are derived and not saved. A building holds its resident capacity ÷ 2.5 units. Each unit is in exactly one state:
  - owner-occupied or rented, if it houses anyone;
  - listed for rent or for sale, by the building's tenure mix;
  - vacant, when there is no market to list at;
  - unavailable, while the building is out of use.
- **Validation.** Unknown owner kinds, duplicate owners, non-integer amounts, an unbalanced ledger, or a `lastPostedTransaction` beyond the property market's history fail the load.

### V13 → V14 migration

Loading V13 or older registers every current holder with zero cash and zero debt. Existing property transactions are adopted as already posted, so no past transaction is replayed or invented.

Save V13 is the Economy 2.0 (6R) format. It is the complete V12 envelope plus one authoritative `firmAccounts` field. Save V12 remains the explicit Mobility & Transit (5R) format, and Save V11 the Civic Institutions (4R) format.

## Economy 2.0 V13 additions

```ts
firmAccounts: {
  accounts: Array<{
    firmId: string; // an operating or distressed firm
    sector: SectorId; // one of the sectors its V7 archetype supports
    cash: number; // integer cents; may not stay negative after a settlement
    debt: number; // integer cents owed to lenders, >= 0
    last: Record<
      | "revenue"
      | "inputs"
      | "payroll"
      | "rent"
      | "utilities"
      | "logistics"
      | "taxes"
      | "interest"
      | "capex",
      number
    >; // last cycle, cents
    cumulativeRevenue: number;
    cumulativeProfit: number;
    cycles: number; // lifecycle cycles settled
  }>;
  balances: Record<
    | "households"
    | "landlords"
    | "utilities"
    | "lenders"
    | "municipal"
    | "region",
    number
  >; // integer cents
  flows: Record<StatementLine, number>; // cumulative cents posted per statement line
  writtenOff: number; // debt written off when insolvent or closed firms were wound up
  insolvencies: number;
}
```

- **Ledger.** Every posting moves integer cents between two accounts, so the named balances plus every firm's cash always sum to zero. A save whose ledger does not sum to zero fails the load.
- **Settlement.** (Since the Rust game, goods that are still in stock are no cost; see [Profits of firms](SIMULATION.md#profits-of-firms).) Each lifecycle cycle (250 ticks) a firm posts the cycle's accruals: revenue (scaled by its sector price multiplier, paid by households for retail and by the region otherwise), inputs, payroll to households (scaled by the sector wage multiplier), rent to landlords, utilities (scaled by energy intensity), logistics, business taxes to the municipality, 2% interest to lenders and capex. Negative cash is borrowed from lenders. Cash above one payroll cycle repays debt.
- **Insolvency.** A firm is insolvent when its debt exceeds six payroll cycles plus the market value of the goods it holds. It closes with the reason `insolvent: debt above credit limit`. On closure, cash repays lenders, the unpaid debt is written off and any remaining cash returns to households.
- **Validation.** Non-integer amounts, negative cash (settlement borrows back to zero in-cycle, so a saved account can never be negative), negative debt, negative `writtenOff`/`insolvencies` counters, duplicate firms, a sector that does not operate as firms or does not fit the firm's archetype, an account for a firm that is not active, an active firm with no account, or an unbalanced ledger fail the load. Restore validates the whole snapshot before committing any of it, so a rejected load leaves no partial account state behind.

### ECO-03 stock spoilage (unchanged envelope)

Spoilage changes the existing `economyDomain.inventories.records[].record.onHand` quantity. It does not alter reservation or cargo fields, add versioned state, change load-time validation, or account for any time while a save is closed. Loading never charges spoilage; the next existing economy production boundary uses the restored stock and simulation tick. The current-stock projection is recomputed for the Economy drawer. No migration is required.

### V12 → V13 migration

Loading V12 or older opens an account for every active firm in a sector its archetype supports. Each account starts with zero cash, zero debt and no cycles, so no financial history is invented.

## Mobility & Transit V12 additions

```ts
transitFleet: {
  contractCapacity: number; // units the regional contract operator lends (6, or more after migration)
  nextDepotId: number;
  nextUnitId: number;
  depots: Array<{ id; type: "bus_depot" | "rail_yard"; x; y }>;
  units: Array<{
    id: string;
    depotId: string; // a placed depot, or 'depot:regional' for a contract unit
    lineId: string;
    mode: TransitMode;
    condition: number; // 0..100; wears 0.02 per tick in service
    state: "ready" | "in_service" | "awaiting_bay" | "maintenance";
    remainingTicks: number; // maintenance ticks left
    vehicleId: string | null; // the running vehicle, exactly when in service
    serviceStartTick: number;
  }>;
  runs: Array<{ vehicleId; unitId; lineId; slotTick; departedTick }>; // the timetable slot each running vehicle serves
  schedules: Array<{
    lineId: string;
    pendingSlots: number[]; // timetable slots still waiting for a free unit
    scheduledRuns;
    missedSlots;
    lateDepartures;
    departureLatenessTicks;
    unitShortTicks: number;
    arrivals;
    onTimeArrivals;
    arrivalLatenessTicks;
    bunchedArrivals;
    holdTicks: number;
    leftBehindWeight: number; // passengers a full vehicle could not board
    unitShortfall: number; // units the line wants but no depot or contract can store
  }>;
  lastArrivals: Array<{ key: "lineId|direction|stopIndex"; tick }>; // headway reference for bunching and holding
}
```

- **Dispatch.** A timetable slot departs only when a ready unit of the line with condition of at least 25 is free. Otherwise it waits and leaves late. A slot older than one headway is missed. Lateness therefore carries from run to run when a round trip outlasts the headway.
- **Holding.** An on-time vehicle that reaches a stop less than half a headway after the previous one is held for up to 12 ticks. A late vehicle runs on.
- **Fleet.** Units are procured into the first depot with free storage for the mode. A bus depot stores 12 bus, BRT or tram units and a rail yard 8 metro units, each with 2 maintenance bays. When no depot has room, the contract operator supplies a unit at 1.5× operating cost. Idle contract units move to a city depot once one has room. A unit below condition 60 waits for a free bay and spends 120 ticks in maintenance.
- **Disabled lines.** Disabling a line freezes its parked fleet instead of deleting it. Precisely: a `ready` or `awaiting_bay` unit of a disabled line keeps its identity, condition and state, takes no maintenance bay and starts no maintenance while the line is disabled, and no units are procured for the line. The one exception is a unit already in maintenance when its line is disabled: it keeps its bay, counts down, and finishes ready at condition 100. A unit still in service when its line is disabled fails its run as usual and is released back to the parked fleet (wear applied). A save taken while a line is disabled carries these units as-is and hydration restores them. Parked units are retired only in two cases: the line's fleet limit is lowered (by `setFleetLimit`, including to 0) below the parked non-in-service count — surplus units retire newest-first, as on an enabled line — or an enabled line needs depot storage, no mode-compatible depot has room, and the oldest idle (`ready`/`awaiting_bay`) disabled-line unit in such a depot is retired to free the slot instead of putting the enabled line on a premium contract unit. Non-in-service units are deleted outright only when their line no longer exists, their line's mode no longer matches theirs, or their depot is gone.
- **Validation.** A unit at an unknown depot, a running unit without a run (or the reverse), a run whose vehicle does not exist, a running vehicle without a unit, or a depot on a road, building, service, stop, zoned or utility cell, an unbuildable cell, or a cell holding another depot fails the load. So do a unit whose mode is not a transit mode or does not match its line, a run or schedule naming a different or missing line, fractional or inconsistent schedule counters (`onTimeArrivals > arrivals`, `missedSlots > scheduledRuns`, `bunchedArrivals > arrivals`), duplicate arrival-history keys, a ready unit below the dispatch condition, and depot/unit/vehicle/split id counters that would reuse a live id. Queue, vehicle, operations and mobility restores validate before committing, so a rejected save leaves no partial state. These checks tighten the existing save versions without changing what a genuine save contains.
- **Fares.** Each boarding charges its leg's fare once, including each planned transfer leg. Onboard cohorts record the fare actually charged for the leg being ridden (`paidFare`, proportional for split cohorts, cleared while waiting); when a run fails, that fare and the boardings weight it was charged on are refunded in the fare statistics before the cohort is requeued. In treasury terms the refund is not debited back at the moment of failure: if the fare was already credited, the refund is netted against future fare revenue through the mobility fiscal cursor (the pending amount is cursor minus cumulative fare revenue, both persisted), so the completed trip is never credited twice, while a refund that is never replaced by later fares simply remains outstanding against future fare income rather than reducing the treasury immediately. Cohorts boarded before this field existed have no `paidFare` and keep the previous no-refund behaviour if their run fails after loading. The runtime `transit-consistent` kernel invariant additionally checks the fare ledger against boardings since the fare in effect when they were charged; those fare baselines are in-memory only and are not part of this envelope — a restore leaves them clear and the next operations step re-establishes them from the restored ledger, so a fare changed before saving never makes the loaded ledger inconsistent.

- **Traveler choices (5R slice 2).** The persisted `transit.mobility.decisions` log can now hold the modes `walk` and `cycle`, as well as `car`, `transit` and `unmet`. Traveler segments are derived from housing allocations each time trips are generated, so they are not stored.

### V11 → V12 migration

Loading V11 or older gives the contract operator enough capacity for every existing line's fleet limit (and at least its 6 units). Vehicles already on the road finish their runs as contract units. Existing transit lines therefore become valid timetabled service plans without losing a run.

## Civic Institutions V11 additions

```ts
civicInstitutions: {
  lastShiftTick: number                         // tick of the last staffing/maintenance shift, -1 before the first
  facilities: Array<{
    facilityId: string                          // must name a placed service facility
    staff: number                               // non-negative integer headcount
    condition: number                           // building condition, 0..100
    fleetCondition: number                      // vehicle fleet condition, 0..100
  }>
  healthcare?: {                                // 4R.2 intake; absent in the earliest V11 saves
    stays: Array<{ facilityId, patients, releaseTick }>          // patients in staffed beds
    waiting: Array<{ facilityId, patients, arrivedTick, stayTicks }> // intake queue, first come first served
    admitted: number                            // patients admitted since the city began
    turnedAway: number                          // patients who left after the 240-tick maximum wait
    recentWaitTicks: number                     // moving average of intake wait, 0..240
  }
  waste?: {                                     // 4R.5 logistics; absent in the earliest V11 saves
    facilities: Array<{ facilityId, intake, residue, landfillUsed }> // per waste facility, finite and non-negative
    recycled: number                            // waste diverted by recycling since the city began
    landfilled: number                          // waste landfilled since the city began
  }
}
```

- **What is derived, not stored.** Staffing ratio, effective capacity, vehicles in service, department effectiveness and the limiting factor are pure functions of the records and the facility definitions. Hydration rebuilds them.
- **Recovering units (4R.4).** A service vehicle restocking at base after a call is stored in the inherited `services.vehicles` list with state `recovering`; `serviceRemainingTicks` holds the ticks left. Older saves never contain it.
- **Waste logistics.** Records must name a waste depot or recycling center, appear once, and hold finite non-negative amounts; `landfillUsed` cannot exceed the 150,000-unit landfill volume. The inherited citywide `processingQueue` stays in the save and is still drained for cargo delivered without a facility. A V11 save without `waste` loads with empty queues.
- **Healthcare intake.** Stays and waiting groups must name a clinic or hospital, hold at least one patient, and use non-negative integer ticks. A V11 save without `healthcare` loads with an empty intake.
- **Validation.** A record for an unknown facility, a duplicate record, a negative or fractional headcount, or a condition outside 0..100 fails the load.
- **Facilities placed since the last shift** have no record yet and run on their opening crew. Serialization writes their opening record, so a save made mid-shift round-trips exactly.

### V10 → V11 migration

Loading V10 or older keeps every placed facility and seeds it fully staffed (staff = required staff) at condition 100. Pre-4R cities therefore keep their service levels on load; under-funding then takes effect over the following shifts.

## Transportation 3R V10 additions

Save V10 is the Transportation Engine 2.0 (3R) format. It is the complete V9 Urban Fabric envelope plus one authoritative `transportation3R` field. Save V9 remains the explicit Urban Fabric format, Save V8 the World Foundation format, and V7 stays available for historical migration/parity tests.

```ts
transportation3R: {
  intersections: IntersectionControlSnapshot; // per-junction control overrides and signal/queue state
  dynamicRouting: DynamicRoutingSnapshot; // cost epoch + per-carriageway travel/congestion/incident/blocked state
  incidents: TransportationIncidentSnapshot; // current tick + crash/closure/hazard incidents
  parking: ParkingAuthoritySnapshot; // facilities + reservations (optional releaseTick per parked vehicle)
}
```

- **Network topology is not stored.** Junctions, carriageways, lanes and turn movements are a deterministic projection of the persisted roads. Hydration rebuilds the projection first, prunes stale transportation references out of old saves — active incidents whose segment or lane is gone end at the snapshot tick and stay as history, not-yet-started dangling incidents are removed entirely, ended incidents are kept as-is, `lastSteppedTicks` for demolished junctions are dropped, and dynamic-routing record and blocked keys for missing carriageways and movements are pruned with the cost epoch preserved — then validates the remaining carriageway, lane and junction references (intersection controls, queues, pending releases and service credits, and the pruned routing state) against the projection. A dangling reference that survives pruning fails the load.
- **Parking (3R.6).** Managed inventory facilities (`inv:curb:*`, `inv:lot:*`, `inv:garage:*`) are re-derived from occupied buildings and their curb frontage every 20 ticks. Their occupancy is owned by reservations, so it is persisted. A reservation without `releaseTick` is a car still driving to its destination. A reservation with `releaseTick` is a parked car that leaves at that tick (dwell: 480 ticks for commutes, 120 for shopping). Earlier V10 saves, written before `releaseTick` existed, remain valid. The optional `parking.meterRateMultiplier` (0–4) stores the player's citywide parking meter rate; it is omitted when it is the default of 1. The meter rate scales every priced managed facility: off-street lots and garages charge a positive base price at every zone and intensity (low and medium lots 1 per trip, garages 4), retail shop curb parking is metered, high-intensity residential curb parking is permit-priced, and low/medium residential and industrial curb parking stays free — so raising the rate reaches lot-only and mall destinations too. These are derived values only, so the pricing needs no save version. Player-set stop or signal control is stored in `intersections`, as are player-set per-junction signal timings (`intersections.signalTimings`, Save V24), which are likewise omitted entirely when no junction carries an override. Player-set curb regulation is stored in `parking.curbRegulationOverrides` (Save V25, above), likewise omitted entirely when no segment carries an override; it changes only the derived curb facilities described here — priced through the same metered/permit table and exclusion of `no-parking` curb from legal spaces — never occupancy or reservations directly.
- **Crashes (3R.7).** Generated crashes are ordinary incidents with ids `crash:<tick>:<segmentId>:<minor|major|severe>`. Crash rolls are a stateless hash of the seed, tick and edge id, so no extra RNG state is needed. Ended crashes are pruned 300 ticks after they end, keeping saves bounded.
- **Mobility decisions.** An unmet trip has an infinite chosen cost in memory. Saves store it as `-1`, and hydration restores infinity. This keeps every persisted number finite.

### V9 → V10 migration

Loading V9 or older initializes 3R state neutrally: no incidents, an empty parking inventory (rebuilt at the next 20-tick sync), cost epoch 0 and default intersection control. Continuation from a pre-V10 save therefore matches an uninterrupted run only once that run's 3R parking and incident state is reset the same way.

## Inherited state

V9 retains the complete V8 envelope, which already contains the inherited deterministic V7 city state plus the authoritative `WorldFoundationSnapshot`.

That inherited state includes the simulation seed/RNG continuation, clock, treasury, compatibility terrain, roads/revision, legacy zoning/buildings/lots compatibility data, population, taxes, utilities, waste, economy, traffic/intersections, public services, transit, mobility continuation, firms/inventories/cargo/freight, housing/relocation, development policy, developer-market continuation, and World Foundation terrain/hydrology/geography/design-storm state.

## Urban Fabric V9 additions

V9 adds four authoritative Urban Fabric fields:

```ts
urbanFabric: CadastralSnapshot
zoningV2: {
  parcelAssignments: readonly ParcelZoningAssignment[]
}
buildingsV2: readonly BuildingV2[]
propertyMarket: PropertyMarketSnapshot
```

### `urbanFabric`

Persists the canonical legal-land topology:

- parcel nodes and boundary edges;
- urban blocks and block-to-parcel membership;
- parcels with canonical IDs, geometry-derived area/centroid, frontage/access edges, district identity, ownership, and historical parent IDs;
- easements;
- parcel lineage events from split, assembly, and right-of-way mutations.

The cadastral graph is the runtime land authority. Legacy `LotSystem` records are not a competing source of truth; after V9 hydration they are rebuilt as a compatibility projection from the restored cadastre.

### `zoningV2.parcelAssignments`

Persists parcel-level dimensional zoning assignments and overlays. References are validated against the restored cadastral graph before the live core is returned.

### `buildingsV2`

Persists canonical physical building state, including parcel references, footprints, massing, floor/use allocation, entitlement, lifecycle state, and project metadata where present. Legacy building persistence remains in the inherited envelope for compatibility; canonical V2 state is restored independently and must reference existing parcels.

### `propertyMarket`

Persists authoritative property holdings and transactions used by the Urban Fabric property market. Every persisted parcel reference is validated during hydration.

### Live Urban Fabric state

The live Urban Fabric kernel passes (lifecycle, renovation/adaptive reuse, property holdings, highest-and-best-use) persist exclusively through the fields above: lifecycle, project, and entitlement changes live on `buildingsV2`, and holdings/reservation values live on `propertyMarket`. They introduce no new persisted field, and they draw no kernel random stream, so save → load → continue reproduces uninterrupted simulation.

## V9 hydration order

`hydrateCoreV9()` restores in this order:

1. validate `saveVersion: 9`, `gameVersion`, and the four Urban Fabric envelopes;
2. construct the inherited V8 candidate through `hydrateCoreV8()` so `WorldFoundation` is restored before terrain-dependent legacy systems are created;
3. replace the runtime cadastral snapshot with `urbanFabric`;
4. rebuild the legacy lot facade from the restored cadastre;
5. validate parcel references in zoning assignments, canonical buildings, property holdings, and property transactions;
6. restore parcel zoning assignments;
7. restore canonical `BuildingV2` state;
8. restore the property market;
9. return the coherent V9 core.

Invalid or dangling Urban Fabric references fail hydration rather than being silently dropped or repaired.

## V8 → V9 migration

Loading a Save V8 through the current public API deterministically creates the V9 Urban Fabric state from the restored legacy land/city state. Migration preserves V8 identifiers and behavior and does not rewrite V8 itself.

The migration boundary is intentionally compatibility-first:

- `WorldFoundation` remains the physical/geographic authority introduced by V8;
- the cadastral graph becomes the legal-land authority introduced by V9;
- legacy lots remain derived compatibility records;
- legacy buildings remain available to older systems while canonical `BuildingV2` is projected/restored separately;
- no fabricated parcel transaction, easement, or redevelopment history is introduced merely because an old save was loaded.

## Older migration chain

The supported current-load chain remains progressive:

`V3/V4/V5/V6 → V7 → V8 → V9 → V10 → V11 → …` — the chain continues to the head version `SAVE_FORMAT` in `engine/prism/domain/src/compat/city_save.rs` writes today; that function's returned `saveVersion` is the authority, not this line.

Older formats retain their explicit serializers/hydrators for migration tests and historical fixtures. A V7-or-earlier load receives the deterministic neutral World Foundation migration behavior established by V8, then the deterministic Urban Fabric migration required by V9, then the neutral Transportation 3R initialization required by V10, then the fully staffed Civic Institutions seeding required by V11.

Housing follows the same progressive rule at the V7 link. Saves before V7 carry no housing placements (the housing system did not exist), so `hydrateCoreV7` seeds them fresh for such saves: `HousingRelocationSystem.initialize` places the saved aggregate population into the current tenure options, and the V20 link then forms households from those placements as new arrivals of their band. Seeded totals are conserved — housed plus unplaced residents equal the saved population, and household people equal the housed residents — but the per-building band/tenure split is the fresh seed placement, not a recovered history: drift a native run accumulates after its own first placement is not encoded in a pre-V7 save and cannot be reconstructed from it. The version-pinned `hydrateCoreV6` envelope reader alone does not seed: it returns the V6-era core with housing uninitialized (no placements, cohorts or derived people) until the first tick-time housing sync, because seeding is the V7 migration link's step. Production loads go through `hydrateCore` and therefore always pass that link.

## Derived and non-persisted state

Municipal utility corridors use the existing easement record in `urbanFabric.easements`, with kind `utility`, a reserved `easement:municipal-utility-corridor:<parcel-id>` identifier, exactly one known vacant unowned parcel, and a validated two-point anchor inside it. The city refuses contradictory reserved records and builds protection from the survey at load; there is no new save field or version. Older utility easements keep their existing meaning and cannot be released through the new municipal control.

The [stormwater detention preview](UTL01_STORMWATER_DETENTION.md) reads the current ground, drainage and seal mask. A proposal, its result, and the chosen capacity are not city state. There is no save field, migration or replay command.

V11 — and every layer built on it — still excludes state that can be deterministically reconstructed or is presentation-only, including:

- transportation and multimodal route caches, the 3R network projection, and routing topology;
- render geometry, selected cells/parcels, overlay modes, and UI state;
- recomputable zoning envelopes, massing candidates, compliance diagnostics, highest-and-best-use evaluations, redevelopment-pressure diagnostics, bids, and other transient underwriting outputs;
- other caches and diagnostics already excluded by inherited formats.

## Compatibility guarantees

The public `serializeCore()` / `hydrateCore()` API uses the current head version by default — the `saveVersion` of the object `SAVE_FORMAT` in `engine/prism/domain/src/compat/city_save.rs` returns. V11 is one carried layer in its chain; check that function rather than this prose for today's head version. Explicit V10 serialization (`serializeCoreV10`) remains available with `saveVersion: 10` and `gameVersion: "0.10.0-transportation-3r"`. Explicit V9 serialization (`serializeCoreV9`) remains available with `saveVersion: 9` and `gameVersion: "0.9.0-urban-fabric"`.

Explicit V8 serialization remains available and continues to use:

- `saveVersion: 8`
- `gameVersion: "0.8.0-world-foundation"`

Urban Fabric work therefore **extends persistence through Save V9**. It does not repurpose or silently mutate the World Foundation Save V8 contract.

## Acceptance requirements

V9 persistence is covered by tests requiring:

- exact Urban Fabric round-trip;
- deterministic continuation after load;
- canonical parcel/building/property references to remain valid;
- legacy lots to rebuild from persisted cadastral topology;
- V8 migration to produce deterministic V9 state;
- corrupt references to fail hydration;
- the compiled Urban Fabric browser smoke to preserve sorted canonical parcel and `BuildingV2` IDs across save/load.

### V28: pavement wear

`0.28.0-pavement-maintenance` adds required top-level `pavementWear`, a sparse array of `{ segmentId, wearBasisPoints }` sorted by segment ID. Omitted segment rows mean pristine pavement, so serialized rows must have integer wear from 1 to 6,000 inclusive. Duplicate IDs, invalid values and IDs absent from the rebuilt road network cause atomic rejection. V27 and older envelopes migrate to an empty book; any forged wear field on an older envelope is ignored. The V27 wastewater envelope and compatibility rules are unchanged. Resurfacing charges are ordinary treasury transactions and need no second history.

## WLD-02 derived surveys

Geological-material and watershed surveys add no save fields or version. V31 terrain strata and hydrology receivers/membership/accumulation remain authoritative; surveys recompute after hydration, edits and rollback. They neither allocate reserves nor change existing migration semantics. Selected malformed topology is reported as unavailable; this is a bounded read safeguard, not a replacement for general hydrology hydration validation.

## Municipal operating credit

Municipal operating credit is computed when read from the existing settlement. No grade or reserve estimate is saved, and loading does not change the settlement.

### Last-mile loading overflow

Optional format-2 `economyDomain.freightVehicles.loadingOverflow`: `returnAndRetry` returns and retries an actual truck's unchanged order if its designated bays are full at the existing final-edge patience boundary. The default `streetFallback` is omitted and preserves previous saves and development. Unknown modes or nondefault values in pre-format-2 saves are refused. Existing order, inventory, vehicle and parking state retain their own fields, including in-flight progress and receiving windows. No format or version bump.

### Freight receiving windows

In format 2, `economyDomain.freightVehicles.receivingWindow` is an optional enum. Missing means unrestricted, exactly the prior rule. `early` allows firm deliveries on ticks 0 through 24 modulo 50; `late` allows 25 through 49. The default (`anytime`) is omitted when writing, and an unknown value is rejected when reading a city. A waiting shipment already has an owner, position, order reference and delay in the fleet; no second copy of its cargo or timer is persisted. No version bump or conversion is required.

## Street directory

Street and avenue names are derived from row and column; all occupied cells and road classes come from existing saved roads. There is no new save field, format change, migration or second road network.

The on-demand terminal boarding-capacity sample is derived from saved stops, queues and
vehicles. Samples and their button state are not serialized; no migration is needed.

## Metro station interior access

Each metro stop in format 2 may carry `transit.network.stops[].interiorAccess` with
`stairsOnly`, `liftOperating` or `liftOffline`. The optional field is omitted when
unassessed, which preserves prior route behavior. Unknown values and actual access
profiles on surface stops are rejected. No new city migration or version is required.
The saved stop owns the profile; queues, vehicles and fare entries keep their existing
shape and hydrate without rerouting trips already admitted. Keep a copy before opening
an assessed city in an older build: it ignores the profile and will omit it when saving.


## Integrated transit fares

Format 2 optionally stores `transit.network.integratedFares` (true; omitted means
legacy separate fares) and `transferSince` on existing saved passenger cohorts
in the queue and onboard lists. A token is absent until an actual completed ride
under the policy. Its tick must be no later than the saved clock and cohort's
enqueue tick; a token while the policy is off is contradictory. The current leg's
`paidFare` still holds the exact refundable amount, not a fare estimate. Split
cohorts share the previous completion tick but each retains its own paid amount.
Disabling the policy removes outstanding rights without changing earlier charges.
No save version or migration is required. Older builds omit these optional fields
when resaving; keep a backup before downgrading.

## Timed metro connections

Format 2 optionally stores `transit.network.lines[].connectionHoldTicks`
(0/omitted, 5, 10 or 20; nonzero only on metro lines) and
`transitFleet.schedules[].connectionHoldTicks` (zero omitted; nonzero only for
metro and never greater than existing `holdTicks`). These record the existing
receiving-line policy and total allocated extra ticks, independently of the
earlier same-line holding budget. The ongoing actual door-open time stays in
the existing vehicle `dwellRemainingTicks` field, so a save in the middle of a
hold resumes the exact remaining wait without recomputing it. Missing fields
mean legacy behavior and no timed-connection count. Invalid caps/modes or a
counter exceeding the aggregate are refused as damaged transit, not silently
rounded. No new save version or migration; older builds omit the optional
fields when resaving. Keep a backup before downgrading.
