"""Convert exact Blender renders to checked textual source with unchanged atlas slots.
python tools/blender_transport_projection.py <civilian-extracted> <commercial-frames> <output>
No binaries or linked assets are needed by CI. The per-view PNG hash binds source provenance.
"""
import argparse
import hashlib
import json
from pathlib import Path

from PIL import Image

OWNERS = ('crossharbor', 'meridian', 'northline', 'vale')
CIVILIAN = {
    'sedan': ('fielding', 'pipit', 'tamar', 'terrace', 'moraine', 'alder', 'cresset', 'regent', 'nocturne', 'argent'),
    'suv': ('sedge', 'juniper', 'ramble', 'cairn', 'basin', 'shoreside', 'linden', 'ridgeline', 'meridian', 'grosvenor'),
}
COMMERCIAL = {
    'delivery_van': ('van',),
    'box_truck': ('box', 'reefer', 'dump'),
    'freight_truck': ('container', 'curtain', 'tanker', 'logs'),
    'bus': ('bus', 'shuttle', 'coach', 'double'),
    'brt': ('artic',),
    'tram': ('tram',),
}
VIEW_ANCHOR = (40, 43)

def frame(path: Path) -> dict:
    with Image.open(path) as src:
        im = src.convert('RGBA')
    if im.size == (128, 96):
        raw_alpha = im.getchannel('A')
        if raw_alpha.crop((24, 27, 104, 91)).getbbox() is None:
            raise ValueError(f'Empty commercial file {path}')
        exterior = raw_alpha.point(lambda k: 255 if k >= 18 else 0).getbbox()
        if exterior and not (24 <= exterior[0] < exterior[2] <= 104 and 27 <= exterior[1] < exterior[3] <= 91):
            raise ValueError(f'Commercial coverage escapes the 80×64 slot: {path} {exterior}')
        im = im.crop((24, 27, 104, 91))
    if im.size != (80, 64):
        raise ValueError(f'Invalid atlas slot source: {path} {im.size}')
    a = im.getchannel('A')
    marker = a.point(lambda k: 255 if k >= 18 else 0).getbbox()
    if not marker:
        raise ValueError(f'Empty sprite: {path}')
    l, t, r, b = marker
    if not (1 <= l < r <= 79 and 1 <= t < b <= 63 and a.getextrema() == (0, 255)):
        raise ValueError(f'Unsafe alpha frame: {path} {marker}')
    crop = im.crop(marker)
    rgb = crop.convert('RGB').quantize(colors=20, dither=Image.Dither.NONE)
    pal = rgb.getpalette()
    indices = rgb.load()
    aa = crop.getchannel('A').load()
    paths: dict[tuple[int, int], list[str]] = {}
    ax, ay = VIEW_ANCHOR
    for y in range(crop.height):
        def key(x: int):
            return (indices[x, y], min(8, (aa[x, y] + 16) // 32))
        x = 0
        while x < crop.width:
            k = key(x)
            z = x + 1
            while z < crop.width and key(z) == k:
                z += 1
            if k[1]:
                paths.setdefault(k, []).append(f'M{x + l - ax},{y + t - ay}h{z - x}v1h-{z - x}z')
            x = z
    layers = [['#' + bytes(pal[i*3:i*3+3]).hex(), cover, ''.join(p)] for (i, cover), p in sorted(paths.items())]
    return {'input_sha256': hashlib.sha256(path.read_bytes()).hexdigest(),
            'bounds': [l - ax, t - ay, r - ax, b - ay], 'layers': layers}

def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('civilian', type=Path); p.add_argument('commercial', type=Path); p.add_argument('out', type=Path)
    a = p.parse_args()
    slots, designs = {}, {}
    for family, names in CIVILIAN.items():
        slots[family] = list(names)
        for name in names:
            designs[name] = [frame(next((a.civilian / 'Game_Resolution').glob(f'*/{name}_q{q}.png'))) for q in range(4)]
    for family, shapes in COMMERCIAL.items():
        slots[family] = []
        for style in range(10):
            owner = OWNERS[style % 4]
            shape = shapes[(style // 4 + style % 4) % len(shapes)]
            name = f'{shape}_{owner}'
            slots[family].append(name)
            if name not in designs:
                designs[name] = [frame(a.commercial / f'{name}_q{q}.png') for q in range(4)]
    # Emit one frame per line to keep source inspectable without very long rewrite diffs.
    packed = '{"format":1,"frame_anchor":[40,43],"slots":' + json.dumps(slots, separators=(',', ':')) + ',"designs":{\n'
    packed += ',\n'.join(json.dumps(k) + ':' + json.dumps(v, separators=(',', ':')) for k, v in designs.items())
    a.out.write_text(packed + '\n}}\n', encoding='utf-8')
    print(f'{len(designs)} Blender designs {sum(map(len, slots.values())) * 4} runtime frames')

if __name__ == '__main__':
    main()
