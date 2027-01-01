# Road noise

Cars and trucks are loud, and the noise spreads from cell to cell. Buildings, trees and parks keep some of it out, so it is quieter behind a row of houses.

**How loud it is.** Each street makes noise for the vehicles on it, more if they are fast. Half of it starts at each of its ends. Then it goes on 16 times: 20% to each of the four neighbors, and 8% is lost each time. A building takes 15% more in its cell, and trees and parks 6%. Nothing is heard farther than 16 cells away, and little beyond five. What arrives gives a number from 0, quiet, to 100. It is not in decibels.

**What it does.** Above 30, noise makes land and homes worth less, see [Noise, neighbors and sales nearby](URB06_SURROUNDINGS.md), and it is one of the things that put households under stress.

**What players see.** The Inspector shows the noise at a building, how loud it would be without the walls and trees around, and the loudest street within three cells. The map layer "Noise", under Services, shows it for all land.

**Who owns it.** Nothing stores it. `City::noise_everywhere` in `engine/prism/city/src/city/insight.rs` works it out from the traffic of now, with `city/src/noise.rs` and the same step as [dirt in the air](ENV02_AIR.md).

**Not there yet.** Noise of trains, factories and building sites, quiet hours, and walls along streets.
