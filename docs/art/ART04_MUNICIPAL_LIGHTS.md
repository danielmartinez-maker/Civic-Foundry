# ART-04 / 90662: municipal motion cues

Under ART-04 / 78311, fire engines, ambulances and patrol cars show a low-intensity alternating roof
light while outbound or at the scene. A refuse truck shows amber warning lamps
while servicing. Returning or idle vehicles do not acquire active lights.

Source: the Civic Foundry municipal Blender study animates each lens at
four-frame intervals in a 24 fps, 16-frame repeating pattern. The renderer
preserves its 2/3-second period with 40 samples at 60 Hz and a softened glow
envelope. The underlying vehicle art remains the Blender-baked sprite where
that style already exists. The layer is a real-time overlay, not a baked
60-frame sprite sequence. A 60 Hz or faster display is needed to observe every
sample; this does not guarantee a game-wide frame rate.

Canvas and Pixi use the same dispatch-state mapping. Pixi follows the existing
interpolated vehicle position and culls off-screen cues. Both use a steady
marker when paused or when reduced motion is requested. The cues have no
simulation effect and are not persisted.

Scope deliberately excludes pedestrian route animation: current mobility mode
decisions expose aggregate weights but not placed walking actors or their journey
paths. Construction motion, emergency body articulation, and transport devices
are also outside this bounded slice. Existing sprite atlases and saves are unchanged.

Focused checks: service state mapping, source-period samples, authoritative
command identity and immutability, and the actual WebGL layer at two viewport
sizes with active/paused/reduced-motion/off-screen transitions.
