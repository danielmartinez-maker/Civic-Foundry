"""Bake only the 2D coverage of approved Blender source renders into SVG paths.

This offline authoring step never runs on the game or normal CI build. Pillow
is already used for the asset rasterizer. Nothing gets embedded as a data URL.
"""

import argparse
from collections import defaultdict
import hashlib
import json
from pathlib import Path

FAMILIES = {"police": "patrol", "ambulance": "ambulance", "garbage_truck": "refuse_truck"}
PIXEL_ORIGIN = (64, 70)

def bake_frame(frame: Path) -> dict:
    from PIL import Image

    with Image.open(frame) as image:
        if image.mode != "RGBA" or image.size != (128, 96):
            raise ValueError(f"{frame.name} must be a 128 by 96 RGBA Blender render")
        alpha = image.getchannel("A")
        if alpha.getextrema() != (0, 255):
            raise ValueError(f"{frame.name} is blank or does not have transparent edges")
        box = alpha.point(lambda n: 255 if n >= 16 else 0).getbbox()
        if box is None:
            raise ValueError(f"{frame.name} has no coverage")
        left, top, right, bottom = box
        if not (24 < left < right < 104 and 27 < top < bottom < 91):
            raise ValueError(f"{frame.name} would clip inside its 80 by 64 slot")
        crop = image.crop(box)
        palette = crop.convert("RGB").quantize(colors=28, dither=Image.Dither.NONE)
        rgb = palette.getpalette()
        opacity = crop.getchannel("A").load()
        indices = palette.load()
        spans = defaultdict(list)
        # Group run lengths by paint and coverage. Integer-aligned non-overlapping
        # paths preserve the original occlusion resolved by the Blender render.
        for y in range(crop.height):
            def key(x: int) -> tuple[int, int]:
                return indices[x, y], min(8, (opacity[x, y] + 16) // 32)

            x = 0
            while x < crop.width:
                start = x
                entry = key(x)
                x += 1
                while x < crop.width and key(x) == entry:
                    x += 1
                if entry[1]:
                    spans[entry].append((start + left - PIXEL_ORIGIN[0], y + top - PIXEL_ORIGIN[1], x - start))
        layers = []
        for (index, coverage), paths in sorted(spans.items()):
            color = "#" + bytes(rgb[index * 3:index * 3 + 3]).hex()
            layers.append([color, coverage, "".join(f"M{x},{y}h{w}v1h-{w}z" for x,y,w in paths)])
        return {
            "input_sha256": hashlib.sha256(frame.read_bytes()).hexdigest(),
            "bounds": [left - 64, top - 70, right - 64, bottom - 70],
            "layers": layers,
        }

def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("frames", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    source = {
        "format": 1,
        "source": "Civic Foundry Field Realism fleet, Blender 4.3.2",
        "frame_anchor": list(PIXEL_ORIGIN),
        "frames": {family: [bake_frame(args.frames / f"{slug}_q{q}.png") for q in range(4)] for family, slug in FAMILIES.items()},
    }
    args.output.write_text(json.dumps(source, separators=(",", ":")) + "\n", encoding="utf-8")

if __name__ == "__main__":
    main()
