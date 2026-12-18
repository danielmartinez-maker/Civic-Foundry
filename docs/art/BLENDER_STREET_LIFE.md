# Street life in Civic Foundry

ART-04 / 19793 adds pedestrians and cyclists to occupied local and collector streets. They are ambient figures. The renderer reads roads and occupied buildings and never creates people, journeys, fares or traffic. Save V29 is unchanged.

## Track a live journey

Use Inspect on a road, then choose a walking or cycling trip from the selector. The cyan line marks its route and the yellow ring follows it. The road panel shows the trip ID, purpose, buildings, traveler weight, status and current route cell. Choosing the blank option or inspecting another cell clears the highlight.

ART-04 / 61961 reads the latest 128 routed walk and cycle choices from the mobility scheduler. One trace represents the travelers assigned to one mode within a person trip. It does not identify individual residents. The renderer uses the existing connected street path, or a separate shortest-distance street lookup when a car route was unavailable. Trips without a connected path or beyond the 40-cell display budget are omitted. These transient traces clear on restore and can be displaced by newer trips. They are separate from the ambient figures described below.

Tracked figures turn at corners and enter intermediate signalized intersections during the parallel through phase. A stop adds a three-tick pause. ART-04 / 24858 adds a curb check before entry. If a rendered vehicle center occupies the junction cell, the inspector shows "waiting for traffic". Walkers and cyclists resume when the cell clears and the through signal permits entry. The wait shifts the rest of the displayed journey. Once started, a crossing finishes even when the light changes or a vehicle arrives. ART-04 / 42407 also checks whether a vehicle on an incoming road segment will enter the junction cell before the crossing finishes. It uses the current travel time and progress for road traffic, emergency and municipal vehicles, freight and surface transit. Queued, servicing and dwelling vehicles count only at their current location. The prediction ends at the next node.

ART-04 / 85751 adds simulation priority for routed walking and cycling trips. Private cars stop before entering an active reserved junction. Cars already inside can clear it. The road inspector reports active priority even after reloading. Crossing times are set at departure. Later visual delays and control edits can shift a displayed journey relative to its reservation. Emergency vehicles, freight and transit still use their own movement rules.

Vehicles approaching a crossing already in use show brake lamps and use the braking motion curve when interpolating consecutive ticks. These cues do not change driver decisions, trip times or right of way. A vehicle arriving after the crossing starts can still overlap a traveler. These are visual estimates derived from departure tick, mode speed and current controls. They do not reserve intersections or change trip costs. The marker and inspector remain available with reduced motion. A missing road or active crash marker hides affected routes.

ART-04 / 78311 connects the three mast lamps to the same cached junction timing used for crossing waits. Green indicates the through direction. Both directions show red during protected left turns. Editing the offset or switching to a stop sign updates the view even while paused. Street figures and construction hoists use elapsed simulation ticks plus the fractional tick from the game loop. Fast-forward speeds up both. Emergency lights retain their real-time cadence.

## Where ambient actors appear

Straight runs end at crash markers, road gaps, intersections, bends and road class changes. Each stretch of two to six cells with occupied frontage gets a walker on each developed sidewalk. Stretches of three or more cells also get a cyclist on the roadway near the curb. The figures fade at the ends of the stretch. They do not cross intersections. Direction, clothing and starting phase come from a stable hash of the block. The camera changes the sprite heading while world positions stay fixed.

The WebGL renderer samples positions at 30 Hz, interleaves figures with static object rows, culls routes against the viewport, and reuses up to 96 sprites. Below 0.7 zoom the layer is hidden. Pausing or requesting reduced motion holds the current pose. The figures carry no simulation state.

## Rebuild the art

The two original Blender rigs, geometry, colors and animation are Civic Foundry work under the same terms as the project art. No external models, textures or add-ons are used. Run these commands at the repository root with Blender 5.3. Omit the final separator and path from the Blender command to export just the poses.

```sh
blender --background --factory-startup --python-exit-code 1 --python tools/blender_street_life.py -- ../Street-Life.blend
npx prettier --write tools/blender_street_life.json
npm run assets:check
npm run build
```

In Blender press Space to inspect both cycles in place. The exporter samples ten poses per rig in metres. The atlas baker projects those poses into four headings with three outfits per mode. The resulting 240 frames follow the original 480 fleet frames. Each uses the existing 80 by 64 slot and (40, 43) ground anchor. The vehicle atlas grows from 3840 by 640 to 3840 by 960, adding 4.69 MiB of uncompressed RGBA8 before mipmaps. The other seven atlases keep their dimensions.
