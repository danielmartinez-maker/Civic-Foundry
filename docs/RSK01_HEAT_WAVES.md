# Heat waves

About three in five summers have a heat wave. It lasts 40 to 80 ticks and is 5 to 9 °C hotter than usual. The game tells of it 60 ticks before it starts.

**What it does**

- **Power.** Homes and shops need more power for cooling, by the rule that always applies to warm weather. A city with little to spare runs short.
- **Healthcare.** People fall ill from the heat. At the highest risk, a resident needs six times the usual care. More calls and fuller clinics follow, and with them what [residents think of the city](POL01_PUBLIC_OPINION.md).

**Who is at risk.** The heat risk of a home goes from 0% to 100%:

| Cause             | Effect                                                |
| ----------------- | ----------------------------------------------------- |
| Local temperature | None up to 30 °C, all of it from 42 °C                |
| Age               | People younger than 65 feel 40% of what older ones do |
| Power             | Without any, the risk is half as high again           |

The local temperature depends on what covers the ground: buildings and roads make it hotter, water and plants cooler.

**What players can do.** Before the summer, build enough power, keep power stations in a good condition, add healthcare where older people live, and leave some green between buildings.

Open [cooling centers](RSK02_COOLING_CENTERS.md) for those who live nearby.

**What players see.** The City panel has the weather, the heat wave of now or the next one, and the average and the highest risk at home. Messages tell of a heat wave before and when it starts. The layer **Services → Heat risk** shows the risk of each home, and the Inspector that of the home that is selected, with its temperature and the share of older people. Without a heat wave, both show what one of 7 °C in the middle of summer would do.

**Who owns it.** `engine/prism/city/src/heat_waves.rs`. Whether and when a heat wave comes follows from the seed of the map and the year, so it can be repeated, and nothing is saved. Cities from older saves have them too.

**Not there yet.** Nobody dies of the heat or leaves because of it. There are no droughts, wildfires, or other disasters.
