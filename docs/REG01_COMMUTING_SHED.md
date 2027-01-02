# REG-01: Gateway commuting shed (PIN 50212)

Open City, Occupied parcel road access, and select Check road access. Choose a live road gateway to sample. This is potential local accessibility, not measured commuters, travel outside the map, or the population of any invented municipality.

The city reads the existing directed road network and current static private-car carriageway costs, including the effect of a closed road or unavailable lanes. Two bounded searches follow legal turns forwards and backwards, including the same static turn penalties as ordinary routes. For each real resident home and open firm, the longer of the two directional travel times at its best common street entrance determines its exclusive band: at most 5 minutes, over 5 to 15, over 15 to 30, or over 30/unreachable. Every local resident and each unit of open job capacity is counted once. No outside job or commuter count is inferred.

The sample is on demand, not a new simulation loop. There are two bounded graph searches, rather than one search per resident/firm. It adds no state to saves, no money or time, no change to routing, and no signal timing forecast or parking assumptions. A missing or removed gateway requests a fresh check.

Tests compare both directed sweeps against actual legal Network route results, including a banned turn, one closed direction and limited searches. The starter city test checks totals, invalid gateway, repeated sample and exact save bytes. The portable browser smoke builds a real city, samples connected and cut-off gateways, checks the opposite gateway, keyboard focus and exact unchanged saved state at both standard viewports.
