# Difficulty and sandbox

Who starts a new city chooses how hard it is, in the menu that opens with the game. The same choice is there for maps of the player's own.

| Level   | Money at the start                    | Heat waves, droughts, storms, floods, earthquakes, flu | Breakdowns of worn power stations and water plants |
| ------- | ------------------------------------- | ------------------------------------------------------ | -------------------------------------------------- |
| Sandbox | $100,000,000, and it does not run out | none                                                   | none, and nothing wears down                       |
| Easy    | twice the usual                       | half as often                                          | half as likely                                     |
| Normal  | the usual                             | as usual                                               | as usual                                           |
| Hard    | half the usual                        | 1.4 times as often                                     | 1.4 times as likely                                |

**Normal is the game as it was.** Cities from before are at this level and develop in the same way.

**The sandbox** fills the treasury up to $100,000,000 again whenever less than half of that is left. All payments still show in the Budget panel. Everything else goes on as usual: people have opinions and vote, buildings burn and cars crash.

**The same map brings the same trouble.** What comes to an easy city also comes to a harder one on the same map in the same year, which then gets more on top. Only a flood can stay away, if a drought comes in its place. Levels do not change how strong a heat wave, drought, storm or flood is, or how likely a storm breaks something.

**What players see.** The menu says what the chosen level means. The City panel says at which level the city is.

**Changing the level.** The City panel offers easy, normal and hard for a city that is at one of them. The new level begins at the end of the first month in which no heat wave, drought, storm, flood, earthquake, flu, slump or shortage is underway or announced, at the old level or at the new one. So no storm stops halfway, and none was there all along. Until then, players can take their choice back. A new level gives or takes no money. The sandbox stays apart, as its money would make any other level easy: no city gets into it or out of it.

**Who owns it.** `Difficulty` in `engine/prism/domain/src/difficulty.rs` names the levels, and `engine/prism/city/src/difficulty.rs` has their numbers. `City::begin` sets the level of a city that has just been founded. `Fate` in `weather.rs` decides with the seed of the map and the level what comes in a year. `City::start_next_level` changes it later. See [the save format](SAVE_FORMAT.md) for the two optional fields.

**Not there yet.** Levels with numbers of the player's own, and other effects, such as on demand, prices or voters.
