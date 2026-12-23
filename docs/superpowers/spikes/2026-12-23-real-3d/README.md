# Speed test of a 3D city

Throwaway code, kept so that `GFX-01` can take what works. Do not merge it. It draws 5,000 of the
game's own buildings on Mountain Valley through `wgpu` and measures frames.

`export.rs` and `maps.rs` go into a copy of `engine/prism/art/src` and write `data.bin`. `build.sh`
then makes one page that runs by itself. Its paths are those of the machine it was made on.
`shot.js` takes pictures without a graphics card, and `flow.js` checks the buttons.
