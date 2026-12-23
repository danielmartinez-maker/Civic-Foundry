# Blender construction cranes

> Rendered sheets have replaced this art in the game (see "Rendered sheets" in
> [the asset bible](ASSET_BIBLE.md)). The game still draws the moving hoist.

ART-04 / 63309 adds two tower cranes to the ten styles of medium and high construction sites during the structure and facade stages. The 40 affected frames retain their 128 by 192 source bounds and (64, 160) ground anchor. No atlas grows. All geometry, colors and motion are original Civic Foundry work under the same terms as the project art. No external assets are required.

Run from the repository root with Blender 5.3. The optional argument after the separator saves an editable scene outside the checkout. Use a fresh output path.

```sh
blender --background --factory-startup --python-exit-code 1 --python tools/blender_cranes.py -- ../Civic-Cranes.blend
npx prettier --write tools/blender_cranes.json
npm run assets:check
npm run build
```

The baker projects the static truss, glazed cab, ballast and counterweight. The jib starts at x = 52 and rises 102 or 140 source pixels above the anchor. A unit of trolley travel shifts the load left one pixel and down half a pixel. Keep those dimensions aligned with ConstructionVisuals when editing the models.

Press Space in Blender to play the ten-second loop. The WebGL renderer draws its own cable, slings and strapped bundle at 24 samples per second with a stable offset per building. The Blender scene shows both rigs in sync for editing. Each visible site updates one graphic in depth order without rebuilding the atlas. Offscreen rigs skip geometry updates. Pausing or requesting reduced motion holds the current pose. Completing or removing the site clears the rig on the next object refresh. No simulation data or save version changes.
