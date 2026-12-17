"""Project the six authored facade frames into bounded, palette-baked atlas spans."""
import argparse
from collections import defaultdict
import hashlib
import json
from pathlib import Path
from PIL import Image

SLOTS = {
    "res_mid_walkup_01": {2: "ochre_steps", 6: "elm_court"},
    "com_low_corner_01": {2: "corner_bakery", 6: "green_grocer"},
    "ind_low_workshop_01": {2: "machine_shop", 6: "cooperage"},
}


def bake(path):
    # Source uses a building-only framing. Match the existing 120 px structural
    # footprint without enlarging a low-resolution sprite or shifting street grade.
    with Image.open(path) as hi:
        if hi.mode != "RGBA" or hi.size != (256, 384):
            raise ValueError(f"expected original 256x384 supersample: {path}")
        mask = hi.getchannel("A").point(lambda a: 255 if a >= 16 else 0)
        high_bounds = mask.getbbox()
        if not high_bounds or not (0 < high_bounds[0] < high_bounds[2] < 256
                                   and 0 < high_bounds[1] < high_bounds[3] < 384):
            raise ValueError(f"empty or clipped Blender render: {path}")
        factor = 112 / (high_bounds[2] - high_bounds[0])
        registration = round(128 * factor), round(320 * factor)
        scaled = hi.resize((round(256*factor), round(384*factor)), Image.Resampling.LANCZOS)
        source = Image.new("RGBA", (128, 192))
        source.paste(scaled, (64-registration[0], 160-registration[1]))
        bounds = source.getchannel("A").point(lambda a: 255 if a >= 16 else 0).getbbox()
        if not bounds or not (0 < bounds[0] < bounds[2] < 128 and 0 < bounds[1] < bounds[3] < 192):
            raise ValueError(f"facade exceeds bounded atlas slot: {path}")
        crop = source.crop(bounds)
    quant = crop.convert("RGB").quantize(colors=32, dither=Image.Dither.NONE)
    palette, groups = quant.getpalette(), defaultdict(list)
    indexed, alphas = quant.load(), crop.getchannel("A").load()
    for y in range(crop.height):
        row = [(indexed[x,y], min(8,(alphas[x,y]+16)//32)) for x in range(crop.width)]
        x = 0
        while x < len(row):
            end = x+1
            while end < len(row) and row[end] == row[x]:
                end += 1
            if row[x][1]:
                w = end-x
                groups[row[x]].append(f"M{x+bounds[0]-64},{y+bounds[1]-160}h{w}v1h-{w}z")
            x = end
    return {"collection": path.stem, "input_sha256": hashlib.sha256(path.read_bytes()).hexdigest(),
            "bounds": [v-offset for v,offset in zip(bounds,(64,160,64,160))],
            "layers": [["#"+bytes(palette[i*3:i*3+3]).hex(), a, "".join(spans)]
                       for (i,a),spans in sorted(groups.items())]}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path, help="unpacked original Blender modular facades kit")
    parser.add_argument("--output", type=Path, default=Path(__file__).with_name("blender_facade_paths.json"))
    args = parser.parse_args()
    manifest = json.loads((args.source / "manifest.json").read_text())
    claims = [(r["candidate_slot"]["family"], r["candidate_slot"]["style"], r["slug"])
              for r in manifest["variants"] if r.get("candidate_slot")]
    expected = [(f,s,name) for f,v in SLOTS.items() for s,name in v.items()]
    if sorted(claims) != sorted(expected) or manifest["anchor"] != [64,160]:
        raise ValueError("source manifest does not identify the six reserved facade slots")
    frames = {f:{str(s):bake(args.source / "proof" / "supersamples" / (name+".png")) for s,name in v.items()}
              for f,v in SLOTS.items()}
    args.output.write_text(json.dumps({"format":1,"frame_anchor":[64,160],"frames":frames},
                                     separators=(",",":"))+"\n", encoding="utf-8")


if __name__ == "__main__":
    main()
