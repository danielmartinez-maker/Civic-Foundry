"""Author the original ART-03 terrain kit in Blender and export its visible faces.

Runtime builds only read the JSON projection. An optional .blend keeps all 18
cell kits in independent editable collections, arranged into six columns.
"""
from __future__ import annotations

import argparse
import json
import math
import random
import sys
from pathlib import Path

import bpy
from mathutils import Vector


KINDS = ('meadow', 'forest', 'scree')
STYLES = (2, 5, 8)
VIEW = Vector((1, 1, 1))


def shade(paint, factor):
    return '#' + ''.join(
        f'{max(0, min(255, round(int(paint[i:i + 2], 16) * factor))):02x}'
        for i in (1, 3, 5)
    )


def material(paint, alpha):
    name = f'Decal {paint} {alpha:.2f}'
    cached = bpy.data.materials.get(name)
    if cached is not None:
        return cached
    mat = bpy.data.materials.new(name)
    channels = [int(paint[i:i + 2], 16) / 255 for i in (1, 3, 5)]
    mat.diffuse_color = tuple(
        c / 12.92 if c <= .04045 else ((c + .055) / 1.055) ** 2.4
        for c in channels
    ) + (alpha,)
    return mat


def ring(rng, x, y, rx, ry, z, n, angle=0):
    return [
        (x + rx * math.cos(a) * radius, y + ry * math.sin(a) * radius, z)
        for k in range(n)
        for a in [angle + k * math.tau / n]
        for radius in [rng.uniform(.84, 1.12)]
    ]


def turn_about(points, x, y, angle):
    c, s = math.cos(angle), math.sin(angle)
    return [(x + u * c - v * s, y + u * s + v * c, z) for u, v, z in points]


class Kit:
    def __init__(self, slot, style, variant, kind):
        self.slot = slot
        self.kind = kind
        self.rng = random.Random(20238 + 401 * slot)
        self.collection = bpy.data.collections.new(f'ART-03 {slot:02} {kind}')
        bpy.context.scene.collection.children.link(self.collection)
        self.collection['atlas_slot'] = slot
        self.collection['atlas_anchor'] = [64, 32]
        self.shape_sources = []
        self.style = style
        self.variant = variant

    def mesh(self, label, verts, faces, finishes, indices=None, layer=1):
        geometry = bpy.data.meshes.new(label)
        geometry.from_pydata(verts, [], faces)
        geometry.update()
        obj = bpy.data.objects.new(label, geometry)
        self.collection.objects.link(obj)
        for paint, alpha in finishes:
            geometry.materials.append(material(paint, alpha))
        if indices is not None:
            for face, number in zip(geometry.polygons, indices, strict=True):
                face.material_index = number
        self.shape_sources.append((obj, finishes, layer))

    def wash(self, label, x, y, rx, ry, paint, alpha):
        self.mesh(label, ring(self.rng, x, y, rx, ry, .002, 8),
                  [tuple(range(8))], [(paint, alpha)], layer=0)

    def stone(self, label, x, y, rx, ry, height, paint, alpha):
        rng = self.rng
        n = rng.choice((5, 6, 7))
        lower = ring(rng, x, y, rx, ry, .004, n, rng.random() * math.tau)
        upper = [
            (x + (a - x) * .72 - rx * .08, y + (b - y) * .72, height)
            for a, b, _ in lower
        ]
        verts = lower + upper + [(x - rx * .19, y + ry * .13, height * 1.13)]
        faces, indices = [], []
        for i in range(n):
            j = (i + 1) % n
            faces.extend(((i, j, j + n, i + n), (i + n, j + n, 2 * n)))
            indices.extend((0 if i % 3 else 1, 2 if i % 3 else 3))
        self.mesh(label, verts, faces,
                  [(shade(paint, scale), alpha) for scale in (.77, .87, 1, 1.09)],
                  indices, layer=2)

    def ribbon(self, label, points, widths, paint, alpha, layer=1):
        left, right = [], []
        for k, ((x, y), width) in enumerate(zip(points, widths, strict=True)):
            a = points[max(0, k - 1)]
            b = points[min(len(points) - 1, k + 1)]
            dx, dy = b[0] - a[0], b[1] - a[1]
            size = math.hypot(dx, dy)
            ox, oy = -dy * width / size, dx * width / size
            left.append((x + ox, y + oy, .008))
            right.append((x - ox, y - oy, .008))
        n = len(left)
        self.mesh(label, left + right,
                  [(i, i + n, i + n + 1, i + 1) for i in range(n - 1)],
                  [(paint, alpha)], layer=layer)

    def leaf(self, x, y, size, angle, paint):
        s = size
        points = turn_about(
            [(-s, 0, .007), (-.1 * s, -.38 * s, .009), (s, 0, .008),
             (.09 * s, .47 * s, .009), (0, 0, .018)],
            x, y, angle,
        )
        self.mesh('Leaf blade and central fold', points, [(0, 1, 2, 4), (0, 4, 2, 3)],
                  [(paint, .76), (shade(paint, .82), .77)], [0, 1], layer=2)

    def projected_faces(self):
        visible = []
        for obj, finishes, layer in self.shape_sources:
            for face in obj.data.polygons:
                if face.normal.dot(VIEW) <= 1e-6:
                    continue
                coords = [obj.data.vertices[k].co for k in face.vertices]
                points = [(round(64 + 64 * (x - y), 2), round(32 + 32 * (x + y) - 64 * z, 2))
                          for x, y, z in coords]
                assert all(abs(x - 64) / 64 + abs(y - 32) / 32 <= .94 for x, y in points), (
                    self.slot, obj.name, points
                )
                area = abs(sum(a[0] * b[1] - a[1] * b[0]
                               for a, b in zip(points, points[1:] + points[:1]))) / 2
                if area < .22:
                    continue
                paint, alpha = finishes[face.material_index]
                depth = sum(x + y + z for x, y, z in coords) / len(coords)
                visible.append((layer, depth, [paint, alpha, ' '.join(f'{x:g},{y:g}' for x, y in points)]))
        faces = [row for _, _, row in sorted(visible, key=lambda row: row[:2])]
        assert 8 <= len(faces) <= 96, (self.slot, len(faces))
        return faces


def scatter(kit, x, y, n, radius):
    rng = kit.rng
    for i in range(n):
        a = i * math.tau / n + rng.uniform(-.4, .4)
        r = radius * rng.uniform(.33, 1)
        yield x + math.cos(a) * r, y + math.sin(a) * r


def meadow(kit):
    rng = kit.rng
    x = -.15 if kit.variant == 0 else .13
    y = (.11, -.15, .02)[kit.style // 3]
    kit.wash('Broken loam under meadow gravel', x, y, .21, .14, '#918365', .31)
    kit.wash('Thin edge of exposed soil', x + .10, y + .07, .10, .07, '#9c936f', .21)
    tones = ('#9a987c', '#aaa58b', '#858777', '#9d8e73')
    for j, (a, b) in enumerate(scatter(kit, x, y, 8, .20)):
        w = rng.uniform(.022, .046) * (1.38 if j % 3 == 0 else 1)
        kit.stone('Rounded gravel face', a, b, w, w * rng.uniform(.57, .91),
                  rng.uniform(.012, .024), rng.choice(tones), .78)


def forest(kit):
    rng = kit.rng
    direction = -1 if kit.variant else 1
    y = -.05 if kit.style == 5 else .07
    kit.wash('Dark floor beneath wet leaf litter', 0, y, .24, .15, '#464b33', .34)
    kit.ribbon('Exposed tapering root',
               [(-.22, y - .16 * direction), (-.10, y - .055 * direction),
                (.065, y), (.16, y + .09 * direction), (.25, y + .13 * direction)],
               [.022, .025, .020, .011, .004], '#685642', .82)
    kit.ribbon('Thin fork of exposed root',
               [(-.09, y - .052 * direction), (-.02, y - .12 * direction),
                (.07, y - .16 * direction)],
               [.015, .010, .004], '#786348', .73)
    tones = ('#a4864f', '#836541', '#9c7550', '#697756', '#b18e56')
    for x, yy in scatter(kit, -.015, y, 13, .27):
        kit.leaf(x, yy, rng.uniform(.025, .052), rng.random() * math.tau, rng.choice(tones))


def scree(kit):
    rng = kit.rng
    x = -.12 if kit.variant == 0 else .12
    y = (.10, -.12, .026)[kit.style // 3]
    palette = ('#88908f', '#9a947f', '#aaa18c', '#778583')
    kit.wash('Weathered scree footing', x, y, .25, .18, '#696960', .43)
    kit.ribbon('Dark seam in weathered rock', [(x - .22, y - .07), (x - .11, y - .10),
               (x - .02, y + .02), (x + .05, y + .04), (x + .20, y + .08)],
               [.010, .012, .014, .009, .005], '#4c5553', .75)
    for i, (a, b) in enumerate(scatter(kit, x, y, 7, .23)):
        w = rng.uniform(.036, .063) * (1.65 if i % 3 == 0 else 1)
        kit.stone('Angular shale or granite fragment', a, b, w, w * rng.uniform(.56, .80),
                  rng.uniform(.015, .044), palette[(kit.variant + i + kit.style) % 4], .89)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--projection', required=True, type=Path)
    parser.add_argument('--blend-file', type=Path)
    opt = parser.parse_args(sys.argv[sys.argv.index('--') + 1:] if '--' in sys.argv else [])
    bpy.ops.wm.read_factory_settings(use_empty=True)
    frames = {}
    for column, style in enumerate(STYLES):
        for index in range(6):
            family = index // 2
            maker = (meadow, forest, scree)[family]
            kit = Kit(style * 8 + index, style, index % 2, KINDS[family])
            maker(kit)
            frames[str(kit.slot)] = kit.projected_faces()
            for obj in kit.collection.objects:
                obj.location = ((column * 2 + index % 2) * 1.2, -family * 1.2, 0)
    payload = {'format': 1, 'frame_anchor': [64, 32], 'frames': frames}
    opt.projection.write_text(json.dumps(payload, indent=2) + '\n', encoding='utf-8')
    if opt.blend_file:
        bpy.ops.wm.save_as_mainfile(filepath=str(opt.blend_file.resolve()))


if __name__ == '__main__':
    main()
