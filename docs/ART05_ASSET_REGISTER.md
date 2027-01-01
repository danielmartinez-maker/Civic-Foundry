# The register of pictures and libraries

`assets/register.json` lists everything that the game is made of and that is not its own code:

- **Pictures.** Each file under `assets/` has a line: where it comes from, what it shows, and for rendered sheets the size of a slot and the kinds of buildings on it.
- **Sources.** What makes the pictures. All were made for this game: with the Blender models in `engine/prism/art`, by `tools/isometric_art.py`, or as instructions in the SVG file itself. No picture is by others.
- **Code of others** in this repository, with its author and terms.
- **Libraries** that the game is built with, as the lock file names them, with their terms.

`tests/asset_register.test.mjs`, a part of `npm test`, compares the register with the repository. It fails if a picture or library is missing or gone, if a source does not exist, if a picture is larger than 5 MB, if the size of a sheet is not a whole number of slots, or if the game does not know a rendered sheet.

**What players see.** The Credits in the City panel, which search finds too. `engine/prism/game/src/panels/credits.txt` has their text, and the test compares it with the register.

**When you add something.** Add a line for a new picture. For a new library, `cargo metadata` says its terms; add it to the text of the credits too.

**Not there yet.** The full texts of licenses in the packaged game, and mods with pictures of their own.
