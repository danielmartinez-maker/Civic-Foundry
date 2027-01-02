# The stadium

A city can have one stadium. Pick the Stadium tool (F) and build it on a free cell beside a road. The preview says how many people would come now. Click the stadium with Inspect to see its matches and to set what a ticket costs.

| What        |                   |
| ----------- | ----------------: |
| Building it |          $120,000 |
| Upkeep      |   $500 each month |
| Room for    |      1,200 people |
| Matches     |   every 200 ticks |
| Ticket      | $10, 20, 30 or 40 |

**Matches.** The club of the city plays at home every 200 ticks, which is four months. Each side has five chances to score. The guests use 28% of theirs. The club uses 20% of its chances in an empty stadium and 40% in a full one, so a crowd helps it. The same city with the same crowd always gets the same result.

**Who comes.** If a ticket cost nothing and the club did neither well nor badly, 15% of the residents and 30% of the guests of hotels would come. Each dollar keeps away 2% of them, so $20 keeps away two fifths. The last five matches count too: half as many more come if the club won all of them, and only half as many if it lost all. A draw is half a win. If more want to come than there is room for, all places send fewer by the same share. Nobody comes from a home or hotel that no street joins to the stadium.

**How they get there.** Like those who go to [a festival](TOU03_FESTIVALS.md): on foot, by bicycle, transit or car, whatever costs them the least time and money, together with everyone else. Those who find no way that is worth it stay at home and buy no ticket. Whoever sets off pays, and the city gets the money at once. A match and a festival can be at the same time, and then some people go to both. Reports about how residents travel leave these trips out.

**Hotels.** In the 50 ticks before a match, more visitors want to come to the city. A match is worth 10 open shops at first, 20 if the club won its last five matches and nothing if it lost them.

**What players see.** The Inspector shows when the next match is, how the last one went, how the club did lately, and for each price how many people want to come today and what they would pay. The Budget names the upkeep and the last crowd. The cash statement counts tickets as recurring operations. Those on their way to a match have that as their purpose when the map follows them, and the Inspector of a hotel names a match that is near.

**Whether it pays.** A match at $20 has to bring 100 people to pay for the four months of upkeep since the one before. That takes about 1,100 residents if the club does neither well nor badly. Hotels and winning lower that.

**What can go wrong.** Without money, on a taken cell or if there is a stadium already, nothing is built and nothing is paid. If the stadium is bulldozed, its club and its results are gone. If streets are cut off or crowded, fewer people come than expected.

**Who owns it.** `Stadium` in `engine/prism/city/src/stadium.rs` owns where it is, what a ticket costs and how the last five matches went. `city/src/city/stadium.rs` works out who wants to come and takes the money. `Travel` sends them on their way and tells how many find one.

**Its picture.** `stadium` in `engine/prism/art/src/landmarks.rs` is the model. Its seats, doors and flags have the colors of the club, which depend on where it stands. See [rendered sheets](art/ASSET_BIBLE.md#rendered-sheets).

**Saves.** An optional field, without a new format. See [the save format](SAVE_FORMAT.md#stadium).

**Not there yet.** There are no conventions, other clubs or leagues, seasons, season tickets or clubs that leave a city. People buy tickets when they set off, and nobody sees them on the seats. Fans from other cities only come as guests of hotels.

Optional stadium construction commissioning is available in Leisure (100, 200 or 400 ticks). Match scheduling, ticket revenue and visitor draw are suspended until due, with normal upkeep. See [Stadium commissioning](BLD07_STADIUM_COMMISSIONING.md).
