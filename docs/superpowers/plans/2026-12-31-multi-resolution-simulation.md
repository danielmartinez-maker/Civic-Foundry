# Multi-Resolution Simulation Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking. Each phase is one roadmap claim.

**Goal:** Make a city of 400,000 people playable, with SIM-01 to SIM-06.

**Architecture:** Repeated work goes first, then traffic becomes packets that move through flows, and one owner decides which area has which level. Matching, spreading and stocks follow on that base.

**Tech Stack:** Rust as pinned, no new dependency.

**Spec:** [Design](../specs/2026-12-31-multi-resolution-simulation-design.md)

## Global Constraints

- No `unsafe` in `domain`, `world`, `city` or `game`. No new dependency. No GPU.
- Same save, edits and ticks give the same save, with any number of workers.
- The save format stays 2. New state is optional and left out at its default.
- The camera never decides an outcome.
- A phase that says so changes no city: `futures.txt` stays as it is. Others record it again and compare grown cities before and after.
- No tick over 150 ms with 400,000 people on four cores, at the end of all phases.

## Review Focus

1. A street is removed while packets are on it: they find another way or fail, and the sums still match (SIM-02).
2. A city is saved while an area changes its level: it goes on as if it was not saved (SIM-01).
3. A full street whose next street is full too, in a ring: traffic must move again some day (SIM-02).
4. A city without any clinic, shop or firm: matching finds nobody and says so (SIM-05).
5. Dirt at the edge of the map and beside water (SIM-04).

## Phase 1 — SIM-06a: Work that is repeated (changes no city)

**Files:** `city/src/coverage.rs`, `city/src/travel/mod.rs`, `city/src/travel/journeys.rs`, `city/src/city/travel.rs`.

- [x] Services: each facility gives the sites that it reaches with the ticks, and sites turn to the nearest. No table of facilities × sites. Tests: `facilities_that_are_full_need_not_be_asked_again` (300 random cases) and `seats_are_found_as_if_everyone_knew_all_schools` (120 random towns), both against the old rule.
- [x] `futures.txt` unchanged; time 10,000, 40,000 and 100,000 people before and after.

## Phase 2 — SIM-02: Flows

**Files:** `city/src/planner.rs`, `city/src/traffic.rs`, `city/src/city/travel.rs`, `city/src/city/visitors.rs`, `city/src/city.rs`.

**Interfaces:** Produces `Knowledge { Cars, Flows }` with `Knowledge::of_city(people)`, and `Planner::see(way, next, weight)`.

The design said that packets would move through flows. Moving them turned out to be cheap, and foreseeing them expensive, so only the latter changed. See decision 2 of the design.

- [x] Tests: drivers avoid what is full now, expect queues to get shorter, cars find another way when a street goes and turn off before a jam with either knowledge.
- [x] Compare with cars in the grown cities by the limits of the design. The first model kept queues as long as they are and missed two limits with 10,000 people (trips not made +5.7 points, on foot or by bicycle -6.1). Queues that get shorter by half a tick for each tick are within all that were measured.
- [x] The map and the Inspector say what drivers know. Done with SIM-01.

## Phase 3 — SIM-06b: Ways over long distances

The next two were part of phase 1. They come here because flows change how much of this work is left.

- [x] Shops: a shop pulls half as much for each few cells, so what a column of the map does to a row is summed up once for all homes there. In cities with flows only, because it draws other shops than before. Test: `all_shops_are_as_likely_as_people_like_them`, against each shop's exact share.
- [x] Calm streets are kept until streets change. Test: `calm_streets_that_are_kept_are_as_if_new`. The map of transit is not kept, because the ticks of streets on it change all the time. Instead it only has places near stops, and there is none without stops.
- [x] With flows, nobody has to know what others choose in the same tick, so all cores look for ways and for better ways at once.
- [x] Cars keep the carriageway that they are on; crossings, street times, the traffic report and news of waste no longer go over long lists; searches around a place have a smaller queue. Tests: `those_who_look_around_find_the_same_as_others`, and saves of three cities that are the same as before.
- [ ] A coarser network for long ways. Not built: a search takes 0.11 ms on average with 400,000 people, and other work in the same ticks takes far longer. In towns whose streets are a grid, the ways between the edges of an area are also about as many as its streets, so little would be gained. Decide again with phase 8.

## Phase 4 — SIM-01: Levels

**Files:** Create `city/src/levels.rs`, `city/src/city/levels.rs`.

- [x] One owner says which level each area has and why: size of the city, a marked area, or no time left. The last follows from counts, never from a clock.
- [x] Edit to mark and unmark an area; optional field in saves; overlay and text of the reason. Areas with rules were there already, so watching one is a rule of it.
- [x] Changing a level keeps all weights. Test: `nobody_gets_lost_when_levels_change`, with 500 random changes. Cars that leave in the same tick do not know of each other in a watched area, unlike in a small city, so that all cores can look for ways at once.

## Phase 5 — SIM-05: Matching

- [x] `matching.rs`: seekers, places with room, a cost and who comes first. Tests: nobody over the room, nobody twice, nobody could change with another so that both gain, the same in any order of input.
- [x] Services use it, with the same results as before, and then jobs, compared with before in [the benchmarks](../../PERFORMANCE_BENCHMARKS.md#who-gets-which-job).
- [x] Homes do not use it. Those who need one the most choose first, and each takes the best that is left. With that order nobody could change with another so that both gain, so there is nothing to win. `nobody_is_passed_over_by_those_who_choose_later` checks it.
- [x] The city panel says how many found nothing and why.

## Phase 6 — SIM-04: Spreading

- [x] `spreading.rs`: a step on the grid with loss to wind, rain and the edge. Tests: sums match to 1e-9 per cell, an even field stays even, one source ends in the known steady state.
- [x] Dirt in air, then noise; land values and moves read them; overlay and reason at a parcel.

## Phase 7 — SIM-03: Stocks

- [x] `economy/sector_books.rs`: labor, goods, capital and money of each sector with what flowed in and out between two settlements. Equipment of firms is real and wears out. An invariant compares them with firms and households.
- [x] Wages and prices follow scarcity, slowly and within limits: they did already, since ECO-08. Compare a grown city for 5,000 ticks; test an interrupted supply and a change of tax.
- [x] Panel of sectors with the flows and why they changed.

## Phase 8 — 400,000 people

- [x] Measure a city of 400,000 before and after: slowest tick, memory, save. See [the benchmarks](../../PERFORMANCE_BENCHMARKS.md#all-ticks-of-a-large-city). It is a grown city with firms, which `pace -- grow 400000` does not make. The goal of 150 ms is not met: a tick takes 657 ms on average. The rest becomes a task of its own.
