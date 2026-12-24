# City news

Messages at the top of the page tell of each problem once, for a few seconds. The **News** button at the left shows how many problems there are now, and opens a list of them.

**What is in it.** All that messages tell of a city: unpaid debt, a lost election, heat waves, the flu, broken power stations and water plants, waiting calls, schools, services, waste and transit. Major and severe crashes are there until the road is free again. The most urgent problems are first, and crashes last. Texts keep up with the city.

**What players can do.** Each problem has the tick since which it is there, and a button:

| Button          | Where it goes                                                   |
| --------------- | --------------------------------------------------------------- |
| Open the panel  | The part of a panel with the choices that help                  |
| Show on the map | The layer that shows where it is worst                          |
| Go there        | The crash, or the first broken building, which is then selected |

**Earlier.** Below are the last 20 problems that are over, with their last text. One that comes back within 50 ticks goes on in the list as if it had never been gone.

**Edits.** Below the problems of now are the last 20 messages the page showed after something the player did, the newest first, such as an edit or "City saved". A message that is only a standing problem is not copied there. These are of this session, and go away when another city is opened.

**Muting.** Each problem has a button that mutes its kind, such as storms or late transit. Muted kinds give no messages, do not count and are not in the list, also when they are over. Below the list are the muted kinds, each with a button to hear of it again. What is muted is kept in the browser and goes for all its cities, not for one save. The map still shows its signs.

**Who owns it.** `News` in `engine/prism/game/src/news.rs`. It only reads the city and is not saved: a city that is opened starts with the problems it has then.
