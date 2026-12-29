# Power lines

Power used to reach every building of a connected street alike: all got the same share of what stations made. Now it flows along the streets in lines that carry only so much, so a blackout has a place and a reason.

## What changes for players

- **Lines have a capacity.** They lie along the streets, and wider streets carry more. Many buildings behind one small street can run short although stations have enough. A wider street, a second way or a station nearby helps.
- **Some come first.** When power is short, factories do without it first, then shops, then homes, and hospitals and the other services last.
- **Services need power.** Fire and police stations, clinics, hospitals, schools and waste depots use some. In the dark they do two fifths of their work, by hand and with their own generators.
- **Some gets lost on the way.** Fuller and longer lines lose more, and stations have to make that as well.
- **Long blackouts empty a place.** Fewer people want homes without power or water, buildings there wear faster, and nobody takes over an empty one. After some years owners give up buildings there. Places that have power notice nothing of it.
- **The game says why.** The inspector of a building says if a full line is the reason, the one of a street shows how full its line is, and the map has a view of power lines under services.

## Rules

| Service | Power units |
| --- | --- |
| Hospital | 60 |
| Recycling center | 40 |
| Elementary school | 25 |
| Clinic | 20 |
| Fire station, police station | 15 |
| Landfill | 5 |

| Street | Power units |
| --- | --- |
| Local | 360, as much as two gas power stations make |
| Collector | 900 |
| Arterial | 2,400 |

- Between two kinds of streets, the smaller capacity counts.
- Who comes first gets as much as the lines can bring, and who comes later gets what fits beside it. Those who come first lose nothing to them.
- A full line loses 0.2% of its power in each cell, one that is half full half of that share.
- Losses come out of what stations have to spare. If there is nothing to spare, those who come last get less.
- A home without any power or water is worth three tenths of what it would be to those who look for one.
- A building that gets less than half of its power or water counts as dark, and nobody wants to take it over.
- What homes, shops and factories get on average decides how many people and firms come to the city, each for its own kind. Whether visitors like it depends on shops, and whether firms complain on what firms get. Schools cool people in heat waves with the power that arrives there.
- Rents and land prices fall only where power or water is missing. The prices of the whole city do not follow it.
- Stations that send power to another street group put it into the lines there.

In the test cities of 2,000, 10,000 and 40,000 people, whose stations are spread out, no line is full, and less than half a percent gets lost.

## Saves

Nothing new is saved. What each building gets already was, and now services are in the same list. In older saves they have all their power until the next pass. What lines carry is worked out every 10 ticks, and unknown for that long after a load.

## Not yet

Parks, libraries, colleges, hotels and the stadium use no power. [Pipes and sewers](UTL11_PIPES.md) work the same way. So does [heating](UTL11_HEATING.md).

## Where it is

`engine/prism/city/src/lines.rs` works out what lines carry, with the network flow in `flow.rs` that also shares out water. `power.rs` says who needs how much and who comes first. `city/local.rs` says what a place gets.
