# Relative road noise at occupied properties

Open Inspect and select an occupied building. The inspector displays a relative
0–100 road-noise estimate and the strongest nearby segment if any simulated
traffic contributes. It uses the latest existing directed road load and speed
snapshot; closer segment midpoints matter more and links past three tiles do
not contribute. A stationary vehicle still contributes. The readout marks
missing or partial coverage instead of treating it as quiet.

This is a planning proxy, not a decibel reading or a health threshold. It does
not measure buildings, barriers, hourly noise, weather, or different vehicle
noise signatures. It does not reconstruct historical observations after
loading. It changes no saves, routing, demand, prices, emissions or pollution
stocks. The on-demand query checks a fixed local node window and scans the
current edge-metric array once to join the matching links; it adds no tick work.
