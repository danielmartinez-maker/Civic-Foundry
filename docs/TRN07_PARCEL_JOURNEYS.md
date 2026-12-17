# Parcel journey estimates

Inspect a parcel and enter a destination cell to estimate a journey between their recorded road frontages. The estimate chooses the lowest generalized-cost connection among all valid frontage road nodes, with street walking and the existing enabled transit lines, waits, fares and transfer penalties. Missing parcels, missing connected frontage and disconnected networks are reported explicitly. The result shows walking, waiting and riding time, fare and boardings; it does not dispatch a traveler or change the city.

The preview builds a separate multimodal graph from current road and transit topology and current routing costs. Road links available to the route are treated as walking links at the existing walking speed, and one multi-source search finds the best frontage pair. The preview graph and planner are derived only and are not saved. The existing authoritative trip routing and stop-to-stop preview remain separate.

This is a frontage-to-frontage estimate, not door-to-door navigation: it omits walking within parcels and uses directed road links as a proxy for pedestrian connections. Sidewalks, crossings, slopes and step-free access are not modeled or guaranteed. Headway-based waits are estimates, not live arrival or available-capacity promises. Parcel selection uses the center of the entered map cell.

On the local Windows Node 24 runtime, a synthetic 100×100 road grid (10,000 nodes, 39,600 directed edges, no transit) took 24.21 ms median and 58.94 ms maximum over seven frontage-to-frontage queries, including the initial graph build. This is a targeted measurement, not a performance guarantee for larger or more complex networks.
