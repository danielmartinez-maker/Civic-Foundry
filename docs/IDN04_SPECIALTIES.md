# What a city is known for

A city becomes good at what it does. If many people work in one trade for years, its firms get better, and others of that trade come. This is why old steel towns keep making steel.

**How a city learns.** Each month the city goes 2% of the way to what it could know. For all of it, 60 people have to work in the trade, and 40% of all jobs in factories, warehouses and wholesale. If a trade shrinks, the city loses only 0.5% of the difference each month. What a city did long ago still counts.

**What it does.** Firms of a trade that the city knows best make 10% more with the same workers. Founders like to choose such a trade. Both add to what [clusters](IDN01_CLUSTERS.md) do, but those need firms next to each other now.

**What people elsewhere think.** From a quarter of all it could know on, a city is known for a trade beyond its borders, and the one it knows best gives it a name:

| Trade                    | Name         |
| ------------------------ | ------------ |
| Food                     | Bread Town   |
| Construction materials   | Brick Town   |
| Steel and metals         | Steel City   |
| Machinery                | Machine Town |
| Cars                     | Motor City   |
| Warehouses and logistics | Freight Town |
| Wholesale                | Market Town  |

Buyers come to see the goods and stay in [hotels](TOU01_HOTELS.md). A trade that the city knows perfectly brings as many visitors as 15 open shops, and half as well known brings half as many. Fairs for a trade that is well known bring half as many again.

**What players can do.** The Economy panel shows what the city is known for. There, players can also promote one trade: fairs, courses and advice cost $300 a month, and the city learns that trade twice as fast. Without firms of the trade, promotion teaches the city nothing.

**Risks.** A city that knows one trade gets more of the same. It is hard to become known for a second one, as that needs a large share of the jobs.

**Who owns it.** `Specialties` in `engine/prism/city/src/specialties.rs` owns what the city knows and which trade it promotes. The economy asks it when firms work and founders choose, and hotels when visitors do. The promotion is a part of the operating cost.

**Saves.** The optional field [`specialties`](SAVE_FORMAT.md#specialties). Older cities are known for nothing and learn from then on.

**Not there yet.** Trades that go out of fashion in the whole country, and names that players choose. The numbers are first guesses.
