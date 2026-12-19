# GFX-05: Coastal water tint

The retained GPU atlas tint combines existing elevation shading with up to two world cells of shoreline influence. A two-ring cardinal-distance scan ignores out-of-world coordinates. This is a color cue, not simulated water depth, and keeps the existing shore geometry, foam and underpaint.

The tint is assigned as part of the existing terrain rebuild and particle creation. Stationary frames add no terrain reads or draw submissions. No new particles, layers, textures, or save state. The focused browser fixture checks actual archived particle colors for flat water across a chunk boundary, rotation invariance and stable retained drawables.
