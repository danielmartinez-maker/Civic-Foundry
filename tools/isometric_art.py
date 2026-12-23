"""Original, deterministic vector art for the Civic Foundry isometric atlases.

Every sprite is drawn from simple 3D primitives (lit boxes, roofs, cylinders,
foliage clusters) projected into the shared 2:1 isometric contract:

* one simulation cell spans 128x64 source pixels;
* world +x projects down-right, world +y projects down-left;
* the sun is to the upper-left (north-west): tops are brightest, the
  south-west (+y, "left") faces are lit, the south-east (+x, "right") faces
  sit in shade, and cast shadows fall to the lower-right.

Nothing here uses randomness that is not seeded, so every build produces the
same SVG bytes. No text, logos or real-world landmarks are drawn.
"""
from __future__ import annotations

import json
import math
import random
import re
from typing import Callable, Iterable, Sequence
from functools import lru_cache
from pathlib import Path

STYLE_COUNT = 10
# Columns, frame width, frame height, and frames in one pass. Keep this layout
# in sync with PassAAssetManifest.ts. Pass zero retains the original art slots.
ATLAS_LAYOUT = {
    'terrain': (8, 128, 64, 8),
    'roads': (16, 128, 64, 64),
    'buildings': (32, 128, 192, 27),
    'construction': (16, 128, 192, 12),
    'civic': (16, 128, 192, 9),
    'utilities': (8, 128, 192, 7),
    'vegetation': (10, 96, 160, 16),
    'vehicles': (48, 80, 64, 72),
}
DIMS = {
    name: (columns * width, math.ceil(frames * STYLE_COUNT / columns) * height)
    for name, (columns, width, height, frames) in ATLAS_LAYOUT.items()
}


def slot_origin(name: str, slot: int) -> tuple[int, int]:
    columns, width, height, _ = ATLAS_LAYOUT[name]
    return (slot % columns) * width, (slot // columns) * height


TILE_W = 128
TILE_H = 64
HALF_W = TILE_W / 2
HALF_H = TILE_H / 2

Point = tuple[float, float]


# ---------------------------------------------------------------- colour --

def _rgb(color: str) -> tuple[int, int, int]:
    c = color.lstrip('#')
    if len(c) == 3:
        c = ''.join(ch * 2 for ch in c)
    return int(c[0:2], 16), int(c[2:4], 16), int(c[4:6], 16)


def _hex(rgb: Iterable[float]) -> str:
    return '#' + ''.join(f'{max(0, min(255, round(v))):02x}' for v in rgb)


def shade(color: str, factor: float) -> str:
    """factor < 1 darkens towards black, factor > 1 lightens towards white."""
    r, g, b = _rgb(color)
    if factor <= 1:
        return _hex((r * factor, g * factor, b * factor))
    t = min(1.0, factor - 1)
    return _hex((r + (255 - r) * t, g + (255 - g) * t, b + (255 - b) * t))


def mix(a: str, b: str, t: float) -> str:
    ra, ga, ba = _rgb(a)
    rb, gb, bb = _rgb(b)
    return _hex((ra + (rb - ra) * t, ga + (gb - ga) * t, ba + (bb - ba) * t))


LIT = 0.93      # south-west (+y) faces
SHADE = 0.72    # south-east (+x) faces
OUTLINE = '#1f272b'

PAL = {
    'grass': '#7f956e', 'lawn': '#89a272', 'lawn2': '#7d9967', 'forest': '#647d59', 'rock': '#7d7f7d',
    'water': '#5f88a4', 'asphalt': '#3f454a', 'parking': '#5a6064', 'sidewalk': '#b9b1a5',
    'concrete': '#aaa79f', 'paving': '#c2bbae', 'gravel': '#a39d90', 'dirt': '#a88c68',
    'lane_white': '#e3e0d5', 'lane_yellow': '#d9be69',
    'glass': '#5f7f92', 'glass_blue': '#55809f', 'glass_dark': '#3d5462', 'glass_teal': '#5a8c8c',
    'brick': '#a65f4a', 'brick_dark': '#8a4c3d', 'brick_tan': '#b98c68', 'brick_brown': '#8c6655',
    'stone': '#cfc5b2', 'stone_warm': '#c7b08e', 'concrete_light': '#cbc7bc', 'precast': '#d8d3c6',
    'siding_cream': '#ddd3bf', 'siding_blue': '#a6b6bf', 'siding_sage': '#b4bd9c', 'siding_grey': '#b9b6ae',
    'metal': '#a3aaab', 'metal_blue': '#7f99a8', 'metal_green': '#7f9784', 'metal_white': '#d4d6d2',
    'roof_shingle': '#6b6260', 'roof_red': '#8c5446', 'roof_slate': '#5d6468', 'roof_membrane': '#c8c5bc',
    'roof_dark': '#6d7174', 'trim': '#efebe1', 'awning_green': '#4f7a63', 'awning_red': '#9b4f45',
    'awning_blue': '#4f6f8f', 'safety_yellow': '#d6a83c', 'safety_orange': '#d9823b',
}


SURFACES: dict[str, str] = {PAL['lawn']: 'lawn', PAL['lawn2']: 'lawn', PAL['grass']: 'lawn', '#7b9a68': 'lawn',
                             PAL['paving']: 'paving', PAL['sidewalk']: 'paving', '#bfb8ab': 'paving', '#cdc4b2': 'paving',
                             PAL['parking']: 'asphalt', '#666c70': 'asphalt', '#6b7174': 'asphalt', '#7c8185': 'asphalt',
                             '#7c7b76': 'asphalt', '#8f8d87': 'asphalt', PAL['gravel']: 'gravel', '#8f8c84': 'gravel',
                             '#9c998f': 'gravel', '#8a8466': 'gravel', '#a9a69b': 'gravel', PAL['dirt']: 'dirt'}

# Facade material per wall colour, so every box picks up a consistent surface texture.
MATERIALS: dict[str, str] = {}
for _k in ('brick', 'brick_dark', 'brick_tan', 'brick_brown'):
    MATERIALS[PAL[_k]] = 'brick'
for _k in ('siding_cream', 'siding_blue', 'siding_sage', 'siding_grey'):
    MATERIALS[PAL[_k]] = 'siding'
for _k in ('stone', 'stone_warm'):
    MATERIALS[PAL[_k]] = 'stone'
for _k in ('concrete_light', 'precast'):
    MATERIALS[PAL[_k]] = 'panel'
MATERIALS.update({'#9c6b55': 'brick', '#a24d3f': 'brick', '#d7c9b0': 'stone', '#e1d5c0': 'stone', '#cbc3b2': 'block',
                  '#c9c4b8': 'panel', '#d3d0c6': 'panel', '#b8b5ab': 'panel', '#b4b3ab': 'panel', '#8b9cad': 'panel',
                  '#e6e3dc': 'panel', '#d9cfbd': 'stucco', '#d9d6cc': 'panel', '#cbbfa8': 'stucco', '#c9c4b5': 'block',
                  '#d8cdb8': 'stone', '#b9b3a4': 'panel', '#a6a99f': 'panel', '#cbc7bc': 'panel'})


# ----------------------------------------------------------- sheet / defs --

class Sheet:
    """Collects body markup plus shared <defs> (gradients, filters)."""

    def __init__(self, name: str) -> None:
        self.name = name
        self.defs: dict[str, str] = {}
        self.body: list[str] = []
        self.defs['ao'] = ('<linearGradient id="ao" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#1c2529" stop-opacity="0"/>'
                           '<stop offset=".55" stop-color="#1c2529" stop-opacity="0"/><stop offset="1" stop-color="#1c2529" stop-opacity=".26"/></linearGradient>')
        self.defs['sheen'] = ('<linearGradient id="sheen" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#ffffff" stop-opacity=".32"/>'
                              '<stop offset=".45" stop-color="#ffffff" stop-opacity=".06"/><stop offset=".55" stop-color="#ffffff" stop-opacity="0"/></linearGradient>')
        self.defs['soft'] = ('<filter id="soft" x="-20%" y="-20%" width="140%" height="140%">'
                             '<feGaussianBlur stdDeviation="1.4"/></filter>')

    def linear(self, c1: str, c2: str, horizontal: bool = False) -> str:
        gid = f'g{"h" if horizontal else "v"}{c1[1:]}{c2[1:]}'
        if gid not in self.defs:
            x2, y2 = ('1', '0') if horizontal else ('0', '1')
            self.defs[gid] = (f'<linearGradient id="{gid}" x1="0" y1="0" x2="{x2}" y2="{y2}">'
                              f'<stop offset="0" stop-color="{c1}"/><stop offset="1" stop-color="{c2}"/></linearGradient>')
        return f'url(#{gid})'

    def clip(self, cid: str, points: str) -> str:
        if cid not in self.defs:
            self.defs[cid] = f'<clipPath id="{cid}"><polygon points="{points}"/></clipPath>'
        return f'url(#{cid})'

    def slot(self, x: float, y: float, w: float, h: float) -> str:
        """Open a group clipped to one atlas slot so art never bleeds into a neighbour."""
        cid = f'slot{_f(x)}_{_f(y)}'.replace('.', 'p').replace('-', 'm')
        if cid not in self.defs:
            self.defs[cid] = f'<clipPath id="{cid}"><rect x="{_f(x)}" y="{_f(y)}" width="{_f(w)}" height="{_f(h)}"/></clipPath>'
        return f'<g clip-path="url(#{cid})">'

    def svg(self) -> str:
        w, h = DIMS[self.name]
        return (f'<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}">'
                f'<defs>{"".join(self.defs.values())}</defs>' + ''.join(self.body) + '</svg>')


def _f(v: float) -> str:
    s = f'{v:.2f}'.rstrip('0').rstrip('.')
    return '0' if s == '-0' else s


def _pts(points: Sequence[Point]) -> str:
    return ' '.join(f'{_f(x)},{_f(y)}' for x, y in points)


class Canvas:
    """Draws world-space primitives (cell units, z in source pixels) around an origin."""

    def __init__(self, sheet: Sheet, ox: float, oy: float) -> None:
        self.sheet = sheet
        self.ox = ox
        self.oy = oy
        self.height_scale = 1.0
        self.rnd = random.Random(int(ox * 31 + oy * 17))

    # projection ---------------------------------------------------------
    def P(self, x: float, y: float, z: float = 0.0) -> Point:
        return (self.ox + (x - y) * HALF_W, self.oy + (x + y) * HALF_H - z * self.height_scale)

    def emit(self, markup: str) -> None:
        self.sheet.body.append(markup)

    # raw shapes ---------------------------------------------------------
    def poly(self, pts3: Sequence[tuple[float, float, float]], fill: str, opacity: float | None = None,
             stroke: str | None = None, sw: float = 0.7, extra: str = '') -> None:
        pts = [self.P(*p) for p in pts3]
        attrs = f' fill="{fill}"'
        if opacity is not None:
            attrs += f' opacity="{_f(opacity)}"'
        if stroke:
            attrs += f' stroke="{stroke}" stroke-width="{_f(sw)}" stroke-linejoin="round"'
        self.emit(f'<polygon points="{_pts(pts)}"{attrs}{extra}/>')

    def line(self, a: tuple[float, float, float], b: tuple[float, float, float], color: str, width: float = 1.0,
             opacity: float | None = None, cap: str = 'round', dash: str | None = None) -> None:
        (x1, y1), (x2, y2) = self.P(*a), self.P(*b)
        attrs = f' stroke="{color}" stroke-width="{_f(width)}" stroke-linecap="{cap}"'
        if opacity is not None:
            attrs += f' opacity="{_f(opacity)}"'
        if dash:
            attrs += f' stroke-dasharray="{dash}"'
        self.emit(f'<line x1="{_f(x1)}" y1="{_f(y1)}" x2="{_f(x2)}" y2="{_f(y2)}"{attrs}/>')

    def polyline(self, pts3: Sequence[tuple[float, float, float]], color: str, width: float = 1.0,
                 opacity: float | None = None) -> None:
        pts = [self.P(*p) for p in pts3]
        op = f' opacity="{_f(opacity)}"' if opacity is not None else ''
        self.emit(f'<polyline points="{_pts(pts)}" fill="none" stroke="{color}" stroke-width="{_f(width)}" '
                  f'stroke-linejoin="round" stroke-linecap="round"{op}/>')

    def ground(self, x0: float, y0: float, x1: float, y1: float, fill: str, z: float = 0.0,
               opacity: float | None = None, stroke: str | None = None) -> None:
        self.poly([(x0, y0, z), (x1, y0, z), (x1, y1, z), (x0, y1, z)], fill, opacity, stroke, 0.8)

    def shadow(self, x0: float, y0: float, x1: float, y1: float, height: float, z: float = 0.0,
               strength: float = 0.24) -> None:
        s = min(0.2, 0.04 + height / 600)
        t = s * 0.35
        pts = [(x0, y0, z), (x1, y0, z), (x1 + s, y0 + t, z), (x1 + s, y1 + t, z), (x0 + s, y1 + t, z), (x0, y1, z)]
        self.poly(pts, '#1c2529', strength, extra=' filter="url(#soft)"')

    def ellipse_shadow(self, x: float, y: float, r: float, strength: float = 0.2, z: float = 0.0) -> None:
        cx, cy = self.P(x + r * 0.35, y + r * 0.12, z)
        self.emit(f'<ellipse cx="{_f(cx)}" cy="{_f(cy)}" rx="{_f(r * 90)}" ry="{_f(r * 45)}" fill="#1c2529" '
                  f'opacity="{_f(strength)}" filter="url(#soft)"/>')

    # solids -------------------------------------------------------------
    def box(self, x0: float, y0: float, x1: float, y1: float, z0: float, z1: float, color: str,
            top: str | None = None, left: str | None = None, right: str | None = None,
            outline: float = 0.22, material: str | None = None) -> None:
        stroke = OUTLINE if outline else None
        ex = f' stroke-opacity="{_f(outline)}"' if outline else ''
        self.poly([(x0, y1, z0), (x1, y1, z0), (x1, y1, z1), (x0, y1, z1)], left or shade(color, LIT), None, stroke, 0.7, ex)
        self.poly([(x1, y0, z0), (x1, y1, z0), (x1, y1, z1), (x1, y0, z1)], right or shade(color, SHADE), None, stroke, 0.7, ex)
        kind = material if material is not None else MATERIALS.get(color)
        if kind and kind != 'none':
            self.texture('L', y1, x0, x1, z0, z1, kind, shade(color, LIT))
            self.texture('R', x1, y0, y1, z0, z1, kind, shade(color, SHADE))
        if z1 - z0 >= 8 and z0 < 30:
            self.face_quad('L', y1, x0, x1, z0, min(z1, z0 + 26), 'url(#ao)')
            self.face_quad('R', x1, y0, y1, z0, min(z1, z0 + 26), 'url(#ao)')
        self.poly([(x0, y0, z1), (x1, y0, z1), (x1, y1, z1), (x0, y1, z1)], top or shade(color, 1.06), None, stroke, 0.7, ex)
        if z1 - z0 >= 3 and (x1 - x0) > 0.04:
            self.line((x0, y1, z1), (x1, y1, z1), '#ffffff', 0.7, 0.28, 'butt')
            self.line((x1, y0, z1), (x1, y1, z1), '#ffffff', 0.6, 0.16, 'butt')
            self.line((x1, y1, z0), (x1, y1, z1), '#ffffff', 0.6, 0.14, 'butt')

    def texture(self, face: str, plane: float, u0: float, u1: float, z0: float, z1: float, kind: str, base: str) -> None:
        """Low-contrast surface rhythm; kept coarse enough to survive the 50% gameplay scale."""
        if z1 - z0 < 5 or u1 - u0 < 0.04:
            return
        dark, light = shade(base, 0.72), shade(base, 1.18)
        if kind == 'brick':
            z, row = z0 + 3.2, 0
            while z < z1 - 0.6:
                self.face_line(face, plane, u0, u1, z, z, dark, 0.45, 0.22)
                row += 1
                z += 3.2
            for k in range(int((z1 - z0) / 9)):
                u = u0 + (u1 - u0) * self.rnd.random()
                zz = z0 + 2 + k * 9 + self.rnd.random() * 4
                self.face_quad(face, plane, u, min(u1, u + 0.03), zz, zz + 2.4, shade(base, 0.86 + self.rnd.random() * 0.2), 0.55)
        elif kind == 'siding':
            z = z0 + 2.6
            while z < z1 - 0.4:
                self.face_line(face, plane, u0, u1, z, z, dark, 0.5, 0.25)
                self.face_line(face, plane, u0, u1, z + 0.7, z + 0.7, light, 0.4, 0.25)
                z += 2.6
            self.face_line(face, plane, u0 + 0.004, u0 + 0.004, z0, z1, '#f2efe7', 1.0, 0.6)
            self.face_line(face, plane, u1 - 0.004, u1 - 0.004, z0, z1, '#f2efe7', 1.0, 0.6)
        elif kind in ('stone', 'block'):
            course = 6.5 if kind == 'stone' else 4.5
            unit = 0.07 if kind == 'stone' else 0.05
            row, z = 0, z0
            while z < z1 - 0.5:
                zt = min(z1, z + course)
                self.face_line(face, plane, u0, u1, zt, zt, dark, 0.5, 0.22)
                off = unit / 2 if row % 2 else 0.0
                u = u0 + off + unit
                while u < u1 - 0.01:
                    self.face_line(face, plane, u, u, z, zt, dark, 0.4, 0.16)
                    u += unit
                row += 1
                z = zt
        elif kind == 'panel':
            z = z0 + 18
            while z < z1 - 2:
                self.face_line(face, plane, u0, u1, z, z, dark, 0.55, 0.22)
                z += 18
            n = max(1, int((u1 - u0) / 0.14))
            for k in range(1, n):
                u = u0 + (u1 - u0) * k / n
                self.face_line(face, plane, u, u, z0, z1, dark, 0.45, 0.14)
        elif kind == 'stucco':
            for _ in range(int((u1 - u0) * (z1 - z0) / 1.2) + 2):
                u = u0 + (u1 - u0) * self.rnd.random()
                zz = z0 + (z1 - z0) * self.rnd.random()
                self.face_quad(face, plane, u, min(u1, u + 0.02), zz, min(z1, zz + 1.2), dark if self.rnd.random() < 0.5 else light, 0.25)
        # weathering streaks below the parapet
        if z1 - z0 > 30:
            for _ in range(2):
                u = u0 + (u1 - u0) * (0.15 + 0.7 * self.rnd.random())
                self.face_quad(face, plane, u, u + 0.012, z1 - 10 - self.rnd.random() * 8, z1 - 1, dark, 0.12)

    def courses(self, e0: tuple[float, float, float], e1: tuple[float, float, float], r0: tuple[float, float, float],
                r1: tuple[float, float, float], rise: float, color: str, opacity: float = 0.3, step: float = 2.4) -> None:
        """Shingle/standing-seam courses running parallel to an eave, from eave (e0-e1) up to ridge (r0-r1)."""
        n = max(2, int(rise / step))
        for k in range(1, n):
            t = k / n
            a = tuple(e0[i] + (r0[i] - e0[i]) * t for i in range(3))
            b = tuple(e1[i] + (r1[i] - e1[i]) * t for i in range(3))
            self.line(a, b, color, 0.55, opacity, 'butt')  # type: ignore[arg-type]

    def flat_roof(self, x0: float, y0: float, x1: float, y1: float, z: float, membrane: str = PAL['roof_membrane'],
                  inset: float = 0.025) -> None:
        self.ground(x0 + inset, y0 + inset, x1 - inset, y1 - inset, membrane, z)
        # parapet inner shadow along back edges
        self.poly([(x0 + inset, y0 + inset, z), (x1 - inset, y0 + inset, z), (x1 - inset, y0 + inset + 0.03, z),
                   (x0 + inset + 0.03, y0 + inset + 0.03, z), (x0 + inset + 0.03, y1 - inset, z), (x0 + inset, y1 - inset, z)],
                  '#20282c', 0.14)
        w, d = x1 - x0 - 2 * inset, y1 - y0 - 2 * inset
        if w * d > 0.04:
            n = int(w / 0.09)
            for k in range(1, n):
                u = x0 + inset + w * k / n
                self.line((u, y0 + inset, z), (u, y1 - inset, z), shade(membrane, 0.82), 0.5, 0.35, 'butt')
            for _ in range(2 if w * d > 0.15 else 1):
                vx = x0 + inset + 0.06 + (w - 0.12) * self.rnd.random()
                vy = y0 + inset + 0.06 + (d - 0.12) * self.rnd.random()
                self.cylinder(vx, vy, 0.012, z, z + 3.5, '#9aa0a0', '#6d7374')
            if w * d > 0.12:
                hx = x0 + inset + 0.05 + (w - 0.16) * self.rnd.random()
                hy = y0 + inset + 0.05 + (d - 0.14) * self.rnd.random()
                self.box(hx, hy, hx + 0.08, hy + 0.06, z, z + 2, '#9fb6c0', top='#b9d0d8', outline=0.2)  # skylight

    def gable_x(self, x0: float, y0: float, x1: float, y1: float, z: float, rise: float, roof: str,
                wall: str, eave: float = 0.03) -> None:
        """Ridge parallel to x; gable end visible on the +x face."""
        ym = (y0 + y1) / 2
        xa, xb = x0 - eave, x1 + eave
        self.poly([(xa, y0 - eave, z), (xb, y0 - eave, z), (xb, ym, z + rise), (xa, ym, z + rise)], shade(roof, 0.82), None, OUTLINE, 0.6, ' stroke-opacity=".25"')
        self.poly([(x1, y0, z), (x1, y1, z), (x1, ym, z + rise)], shade(wall, SHADE), None, OUTLINE, 0.6, ' stroke-opacity=".22"')
        self.poly([(xa, ym, z + rise), (xb, ym, z + rise), (xb, y1 + eave, z), (xa, y1 + eave, z)], shade(roof, 1.04), None, OUTLINE, 0.6, ' stroke-opacity=".25"')
        self.courses((xa, y1 + eave, z), (xb, y1 + eave, z), (xa, ym, z + rise), (xb, ym, z + rise), rise, shade(roof, 0.78), 0.45)
        self.line((xa, y1 + eave, z), (xb, y1 + eave, z), shade(roof, 0.6), 1.1, 0.7, 'butt')
        self.line((xa, ym, z + rise), (xb, ym, z + rise), shade(roof, 1.25), 1.0, 0.8)

    def gable_y(self, x0: float, y0: float, x1: float, y1: float, z: float, rise: float, roof: str,
                wall: str, eave: float = 0.03) -> None:
        """Ridge parallel to y; gable end visible on the +y face."""
        xm = (x0 + x1) / 2
        ya, yb = y0 - eave, y1 + eave
        self.poly([(x0 - eave, ya, z), (xm, ya, z + rise), (xm, yb, z + rise), (x0 - eave, yb, z)], shade(roof, 1.04), None, OUTLINE, 0.6, ' stroke-opacity=".25"')
        self.poly([(x0, y1, z), (x1, y1, z), (xm, y1, z + rise)], shade(wall, LIT), None, OUTLINE, 0.6, ' stroke-opacity=".22"')
        self.poly([(xm, ya, z + rise), (x1 + eave, ya, z), (x1 + eave, yb, z), (xm, yb, z + rise)], shade(roof, 0.74), None, OUTLINE, 0.6, ' stroke-opacity=".25"')
        self.courses((x0 - eave, ya, z), (x0 - eave, yb, z), (xm, ya, z + rise), (xm, yb, z + rise), rise, shade(roof, 0.78), 0.45)
        self.courses((x1 + eave, ya, z), (x1 + eave, yb, z), (xm, ya, z + rise), (xm, yb, z + rise), rise, shade(roof, 0.55), 0.4)
        self.line((xm, ya, z + rise), (xm, yb, z + rise), shade(roof, 1.25), 1.0, 0.8)

    def hip(self, x0: float, y0: float, x1: float, y1: float, z: float, rise: float, roof: str,
            eave: float = 0.03) -> None:
        x0, y0, x1, y1 = x0 - eave, y0 - eave, x1 + eave, y1 + eave
        w, d = x1 - x0, y1 - y0
        if w >= d:
            r0, r1 = (x0 + d / 2, (y0 + y1) / 2), (x1 - d / 2, (y0 + y1) / 2)
        else:
            r0, r1 = ((x0 + x1) / 2, y0 + w / 2), ((x0 + x1) / 2, y1 - w / 2)
        a, b = (r0[0], r0[1], z + rise), (r1[0], r1[1], z + rise)
        st = ' stroke-opacity=".25"'
        if w >= d:
            self.poly([(x0, y0, z), (x1, y0, z), b, a], shade(roof, 0.82), None, OUTLINE, 0.6, st)
            self.poly([(x0, y0, z), a, (x0, y1, z)], shade(roof, 0.95), None, OUTLINE, 0.6, st)
            self.poly([(x0, y1, z), a, b, (x1, y1, z)], shade(roof, 1.05), None, OUTLINE, 0.6, st)
            self.poly([(x1, y0, z), (x1, y1, z), b], shade(roof, 0.72), None, OUTLINE, 0.6, st)
            self.courses((x0, y1, z), (x1, y1, z), a, b, rise, shade(roof, 0.78), 0.45)
            self.courses((x1, y0, z), (x1, y1, z), b, b, rise, shade(roof, 0.55), 0.4)
        else:
            self.poly([(x0, y0, z), (x1, y0, z), a], shade(roof, 0.82), None, OUTLINE, 0.6, st)
            self.poly([(x0, y0, z), a, b, (x0, y1, z)], shade(roof, 0.97), None, OUTLINE, 0.6, st)
            self.poly([(x1, y0, z), (x1, y1, z), b, a], shade(roof, 0.72), None, OUTLINE, 0.6, st)
            self.poly([(x0, y1, z), b, (x1, y1, z)], shade(roof, 1.05), None, OUTLINE, 0.6, st)
            self.courses((x0, y1, z), (x1, y1, z), b, b, rise, shade(roof, 0.78), 0.45)
            self.courses((x1, y0, z), (x1, y1, z), a, b, rise, shade(roof, 0.55), 0.4)
        self.line(a, b, shade(roof, 1.25), 1.0, 0.7)

    def cylinder(self, x: float, y: float, r: float, z0: float, z1: float, color: str, top: str | None = None,
                 bands: Sequence[tuple[float, float, str]] = ()) -> None:
        cx, yb = self.P(x, y, z0)
        _, yt = self.P(x, y, z1)
        rx, ry = r * HALF_W * 1.4142, r * HALF_H * 1.4142
        fill = self.sheet.linear(shade(color, 1.1), shade(color, 0.62), horizontal=True)
        self.emit(f'<path d="M{_f(cx - rx)},{_f(yt)}L{_f(cx - rx)},{_f(yb)}A{_f(rx)},{_f(ry)} 0 0 0 {_f(cx + rx)},{_f(yb)}'
                  f'L{_f(cx + rx)},{_f(yt)}Z" fill="{fill}" stroke="{OUTLINE}" stroke-opacity=".22" stroke-width=".7"/>')
        for b0, b1, bc in bands:
            _, ya = self.P(x, y, z0 + b0)
            _, yb2 = self.P(x, y, z0 + b1)
            bfill = self.sheet.linear(shade(bc, 1.1), shade(bc, 0.62), horizontal=True)
            self.emit(f'<path d="M{_f(cx - rx)},{_f(yb2)}L{_f(cx - rx)},{_f(ya)}A{_f(rx)},{_f(ry)} 0 0 0 {_f(cx + rx)},{_f(ya)}'
                      f'L{_f(cx + rx)},{_f(yb2)}A{_f(rx)},{_f(ry)} 0 0 1 {_f(cx - rx)},{_f(yb2)}Z" fill="{bfill}"/>')
        self.emit(f'<ellipse cx="{_f(cx)}" cy="{_f(yt)}" rx="{_f(rx)}" ry="{_f(ry)}" fill="{top or shade(color, 1.12)}" '
                  f'stroke="{OUTLINE}" stroke-opacity=".25" stroke-width=".7"/>')

    # facade detail --------------------------------------------------------
    def face_quad(self, face: str, plane: float, u0: float, u1: float, z0: float, z1: float, fill: str,
                  opacity: float | None = None, out: float = 0.0) -> None:
        if face == 'L':
            y = plane + out
            self.poly([(u0, y, z0), (u1, y, z0), (u1, y, z1), (u0, y, z1)], fill, opacity)
        else:
            x = plane + out
            self.poly([(x, u0, z0), (x, u1, z0), (x, u1, z1), (x, u0, z1)], fill, opacity)

    def face_line(self, face: str, plane: float, u0: float, u1: float, z0: float, z1: float, color: str,
                  width: float = 0.8, opacity: float | None = None) -> None:
        if face == 'L':
            self.line((u0, plane, z0), (u1, plane, z1), color, width, opacity, 'butt')
        else:
            self.line((plane, u0, z0), (plane, u1, z1), color, width, opacity, 'butt')

    def windows(self, face: str, plane: float, u0: float, u1: float, z0: float, z1: float, floor_h: float,
                cols: int, color: str | None = None, wfrac: float = 0.55, hfrac: float = 0.55,
                sill: str | None = None, skip_floors: int = 0) -> None:
        glass = color or PAL['glass']
        glass = shade(glass, 1.0 if face == 'L' else 0.8)
        floors = max(1, int((z1 - z0 + 0.01) // floor_h))
        bay = (u1 - u0) / cols
        for f in range(skip_floors, floors):
            fz = z0 + f * floor_h
            wz0 = fz + floor_h * (1 - hfrac) * 0.55
            wz1 = wz0 + floor_h * hfrac
            for c in range(cols):
                mid = u0 + bay * (c + 0.5)
                half = bay * wfrac / 2
                self.window(face, plane, mid - half, mid + half, wz0, wz1, glass, sill)

    def window(self, face: str, plane: float, a: float, b: float, z0: float, z1: float, glass: str,
               sill: str | None = None, frame: str = '#e4e0d6') -> None:
        fr = shade(frame, 1.0 if face == 'L' else 0.78)
        self.face_quad(face, plane, a - 0.005, b + 0.005, z0 - 0.7, z1 + 0.7, fr, 0.85)
        self.face_quad(face, plane, a, b, z0, z1, self.sheet.linear(shade(glass, 1.22), shade(glass, 0.82)))
        lit = self.rnd.random() < 0.12
        if lit:
            self.face_quad(face, plane, a, b, z0, z1, '#f0d898', 0.38)
        h = z1 - z0
        if face == 'L':
            self.poly([(a, plane, z1), (a + (b - a) * 0.45, plane, z1), (a, plane, z1 - h * 0.65)], '#ffffff', 0.2)
        if b - a > 0.05:
            n = max(2, int((b - a) / 0.055))
            for k in range(1, n):
                u = a + (b - a) * k / n
                self.face_line(face, plane, u, u, z0, z1, fr, 0.6, 0.75)
        if h > 6.5:
            self.face_line(face, plane, a, b, z0 + h * 0.68, z0 + h * 0.68, fr, 0.55, 0.7)
        self.face_line(face, plane, a, b, z1 - 0.3, z1 - 0.3, '#1c2529', 0.6, 0.25)   # head shadow
        if sill:
            self.face_line(face, plane, a - 0.006, b + 0.006, z0 - 0.6, z0 - 0.6, sill, 1.2, 0.95)

    def ribbons(self, face: str, plane: float, u0: float, u1: float, z0: float, z1: float, floor_h: float,
                color: str | None = None, hfrac: float = 0.45, margin: float = 0.025) -> None:
        self.windows(face, plane, u0 + margin, u1 - margin, z0, z1, floor_h, 1, color, 1.0, hfrac)

    def curtain(self, face: str, plane: float, u0: float, u1: float, z0: float, z1: float, glass: str,
                floor_h: float, mullions: int, spandrel: str | None = None) -> None:
        g = shade(glass, 1.0 if face == 'L' else 0.78)
        fill = self.sheet.linear(shade(g, 1.18), shade(g, 0.86))
        self.face_quad(face, plane, u0, u1, z0, z1, fill)
        if face == 'L':
            self.face_quad(face, plane, u0, u1, z0, z1, 'url(#sheen)')
        floors = max(1, int((z1 - z0 + 0.01) // floor_h))
        for f in range(1, floors):
            z = z0 + f * floor_h
            if spandrel:
                self.face_quad(face, plane, u0, u1, z - 1.6, z + 1.0, shade(spandrel, 1.0 if face == 'L' else 0.8), 0.9)
            else:
                self.face_line(face, plane, u0, u1, z, z, shade(g, 0.7), 0.6, 0.8)
        for m in range(1, mullions):
            u = u0 + (u1 - u0) * m / mullions
            self.face_line(face, plane, u, u, z0, z1, shade(g, 1.35), 0.5, 0.55)

    def door(self, face: str, plane: float, u: float, width: float, height: float, color: str, z0: float = 0.0) -> None:
        self.face_quad(face, plane, u - width / 2, u + width / 2, z0, z0 + height, shade(color, 1.0 if face == 'L' else 0.8))

    def awning(self, face: str, plane: float, u0: float, u1: float, z: float, color: str, depth: float = 0.06,
               drop: float = 5.0, stripes: bool = True) -> None:
        if face == 'L':
            pts = [(u0, plane, z), (u1, plane, z), (u1, plane + depth, z - drop), (u0, plane + depth, z - drop)]
        else:
            pts = [(plane, u0, z), (plane, u1, z), (plane + depth, u1, z - drop), (plane + depth, u0, z - drop)]
        self.poly(pts, shade(color, 1.0 if face == 'L' else 0.82), None, OUTLINE, 0.5, ' stroke-opacity=".3"')
        if stripes:
            n = max(2, int((u1 - u0) / 0.045))
            for i in range(1, n, 2):
                a = u0 + (u1 - u0) * i / n
                b = u0 + (u1 - u0) * (i + 1) / n
                if face == 'L':
                    sp = [(a, plane, z), (b, plane, z), (b, plane + depth, z - drop), (a, plane + depth, z - drop)]
                else:
                    sp = [(plane, a, z), (plane, b, z), (plane + depth, b, z - drop), (plane + depth, a, z - drop)]
                self.poly(sp, PAL['trim'], 0.55)

    # ground surfaces -------------------------------------------------------
    def surface(self, x0: float, y0: float, x1: float, y1: float, fill: str) -> None:
        """Ground patch with a texture matched to its material (lawn, paving, asphalt, gravel, dirt)."""
        self.ground(x0, y0, x1, y1, fill)
        kind = SURFACES.get(fill)
        w, d = x1 - x0, y1 - y0
        rnd = self.rnd
        if kind == 'lawn':
            n = max(1, int(w / 0.09))
            for k in range(0, n, 2):
                a = x0 + w * k / n
                self.ground(a, y0, min(x1, a + w / n), y1, shade(fill, 1.08), 0, 0.55)
            for _ in range(int(w * d * 120)):
                px, py = x0 + w * rnd.random(), y0 + d * rnd.random()
                (sx, sy) = self.P(px, py)
                self.emit(f'<path d="M{_f(sx)},{_f(sy)}l-.6,-1.8M{_f(sx)},{_f(sy)}l.8,-1.6" stroke="{shade(fill, 0.8)}" stroke-width=".6" opacity=".7"/>')
        elif kind == 'paving':
            step = 0.07
            u = x0 + step
            while u < x1 - 0.01:
                self.line((u, y0, 0), (u, y1, 0), shade(fill, 0.86), 0.45, 0.6, 'butt')
                u += step
            u = y0 + step
            while u < y1 - 0.01:
                self.line((x0, u, 0), (x1, u, 0), shade(fill, 0.86), 0.45, 0.6, 'butt')
                u += step
        elif kind == 'asphalt':
            for _ in range(max(1, int(w * d * 14))):
                px, py = x0 + w * (0.1 + 0.8 * rnd.random()), y0 + d * (0.1 + 0.8 * rnd.random())
                sx, sy = self.P(px, py)
                self.emit(f'<ellipse cx="{_f(sx)}" cy="{_f(sy)}" rx="{_f(2 + rnd.random() * 3)}" ry="{_f(1 + rnd.random() * 1.3)}" fill="#1c2125" opacity=".22"/>')
            for _ in range(max(1, int(w * d * 6))):
                px, py = x0 + w * rnd.random(), y0 + d * rnd.random()
                pts = [(px, py, 0)]
                for _k in range(3):
                    px += (rnd.random() - 0.5) * 0.08
                    py += (rnd.random() - 0.5) * 0.08
                    pts.append((min(x1, max(x0, px)), min(y1, max(y0, py)), 0))
                self.polyline(pts, '#2a2f33', 0.5, 0.45)
        elif kind in ('gravel', 'dirt'):
            for _ in range(int(w * d * 160)):
                px, py = x0 + w * rnd.random(), y0 + d * rnd.random()
                sx, sy = self.P(px, py)
                col = shade(fill, 0.78 + rnd.random() * 0.45)
                self.emit(f'<rect x="{_f(sx)}" y="{_f(sy)}" width="1.1" height=".8" fill="{col}" opacity=".8"/>')

    # site furniture -------------------------------------------------------
    def hydrant(self, x: float, y: float) -> None:
        self.cylinder(x, y, 0.012, 0, 5, '#c0443b', '#d9675d')
        self.box(x - 0.02, y - 0.006, x + 0.02, y + 0.006, 2.5, 3.5, '#c0443b', outline=0)

    def bench(self, x: float, y: float, along: str = 'x') -> None:
        if along == 'x':
            self.box(x - 0.05, y - 0.012, x + 0.05, y + 0.012, 2.5, 3.5, '#8a6a4e', outline=0.2)
            self.box(x - 0.05, y - 0.014, x + 0.05, y - 0.006, 3.5, 7, '#8a6a4e', outline=0.2)
        else:
            self.box(x - 0.012, y - 0.05, x + 0.012, y + 0.05, 2.5, 3.5, '#8a6a4e', outline=0.2)
            self.box(x - 0.014, y - 0.05, x - 0.006, y + 0.05, 3.5, 7, '#8a6a4e', outline=0.2)

    def mailbox(self, x: float, y: float) -> None:
        self.line((x, y, 0), (x, y, 6), '#5a5048', 1.0)
        self.box(x - 0.012, y - 0.02, x + 0.012, y + 0.02, 6, 9, '#3f5a6a', outline=0.3)

    def ac_unit(self, x: float, y: float, z: float = 0.0) -> None:
        self.box(x - 0.025, y - 0.025, x + 0.025, y + 0.025, z, z + 5, '#c9ccca', outline=0.3)
        cx, cy = self.P(x, y, z + 5)
        self.emit(f'<ellipse cx="{_f(cx)}" cy="{_f(cy)}" rx="2.2" ry="1.1" fill="#6d7374"/>')

    def planter(self, x: float, y: float) -> None:
        self.box(x - 0.03, y - 0.03, x + 0.03, y + 0.03, 0, 3.5, '#a7a197', outline=0.3)
        self.shrub(x, y, 0.45, int(x * 100 + y * 1000))

    def bollards(self, x0: float, y0: float, x1: float, y1: float, n: int = 4) -> None:
        for k in range(n):
            t = k / max(1, n - 1)
            self.cylinder(x0 + (x1 - x0) * t, y0 + (y1 - y0) * t, 0.008, 0, 4, '#4a5256', '#d6a83c')

    def dumpster(self, x: float, y: float, color: str = '#4f7a5c') -> None:
        self.box(x - 0.05, y - 0.03, x + 0.05, y + 0.03, 0, 7, color, outline=0.35)
        self.box(x - 0.052, y - 0.032, x + 0.052, y + 0.032, 7, 8, shade(color, 0.7), outline=0.3)

    def barrels(self, x: float, y: float, n: int = 3, color: str = '#3f6f9a') -> None:
        for k in range(n):
            self.cylinder(x + (k % 2) * 0.03, y + (k // 2) * 0.03 + (k % 2) * 0.012, 0.013, 0, 6, color, shade(color, 1.2))

    def pallets(self, x: float, y: float, layers: int = 3) -> None:
        for k in range(layers):
            self.box(x - 0.035, y - 0.035, x + 0.035, y + 0.035, k * 3.2, k * 3.2 + 1.2, '#a07d56', outline=0.25)
            self.box(x - 0.03, y - 0.03, x + 0.03, y + 0.03, k * 3.2 + 1.2, k * 3.2 + 3.2, '#c9b896' if k % 2 else '#8f9a8c', outline=0.2)

    def bike_rack(self, x: float, y: float) -> None:
        for k in range(3):
            px = x + k * 0.025
            self.polyline([(px, y, 0), (px, y, 4), (px, y + 0.02, 4), (px, y + 0.02, 0)], '#6f7577', 0.8)

    def hedge(self, x0: float, y0: float, x1: float, y1: float, h: float = 5.0) -> None:
        self.box(x0, y0, x1, y1, 0, h, '#5d7d51', top='#78985f', outline=0.2, material='none')
        for _ in range(int(max(x1 - x0, y1 - y0) / 0.02)):
            px = x0 + (x1 - x0) * self.rnd.random()
            py = y0 + (y1 - y0) * self.rnd.random()
            sx, sy = self.P(px, py, h)
            self.emit(f'<circle cx="{_f(sx)}" cy="{_f(sy)}" r="1" fill="#8fae74" opacity=".8"/>')

    def power_pole(self, x: float, y: float, h: float = 34.0) -> None:
        self.line((x, y, 0), (x, y, h), '#6b5646', 1.4)
        self.line((x - 0.04, y + 0.04, h - 3), (x + 0.04, y - 0.04, h - 3), '#6b5646', 1.2)
        self.cylinder(x + 0.02, y + 0.02, 0.01, h - 9, h - 5, '#8e9496')

    def tree(self, x: float, y: float, size: float = 1.0, kind: str = 'round', seed: int = 0, z: float = 0.0,
             shadow: bool = True) -> None:
        draw_tree(self, x, y, size, kind, seed, z, shadow)

    def shrub(self, x: float, y: float, size: float = 1.0, seed: int = 0, flowers: str | None = None) -> None:
        draw_shrub(self, x, y, size, seed, flowers)

    def car(self, x: float, y: float, orientation: int, color: str, kind: str = 'sedan') -> None:
        draw_vehicle(self, x, y, orientation, kind, color)

    def stalls(self, x0: float, x1: float, y0: float, y1: float, n: int, along: str = 'x') -> None:
        for i in range(n + 1):
            if along == 'x':
                u = x0 + (x1 - x0) * i / n
                self.line((u, y0, 0), (u, y1, 0), PAL['lane_white'], 0.9, 0.75, 'butt')
            else:
                u = y0 + (y1 - y0) * i / n
                self.line((x0, u, 0), (x1, u, 0), PAL['lane_white'], 0.9, 0.75, 'butt')

    def lamp(self, x: float, y: float, h: float = 20.0) -> None:
        self.line((x, y, 0), (x, y, h), '#4a5256', 1.3)
        self.line((x, y, h), (x + 0.04, y, h + 1), '#4a5256', 1.3)
        cx, cy = self.P(x + 0.045, y, h)
        self.emit(f'<ellipse cx="{_f(cx)}" cy="{_f(cy + 1)}" rx="2.2" ry="1.2" fill="#f1e6c4"/>')

    def fence(self, pts: Sequence[tuple[float, float]], h: float = 6.0, color: str = '#7d8588', posts: float = 0.08) -> None:
        for (ax, ay), (bx, by) in zip(pts, pts[1:]):
            self.poly([(ax, ay, 0), (bx, by, 0), (bx, by, h), (ax, ay, h)], color, 0.18)
            self.line((ax, ay, h), (bx, by, h), color, 0.8, 0.9)
            length = max(abs(bx - ax), abs(by - ay))
            n = max(1, int(length / posts))
            for i in range(n + 1):
                t = i / n
                px, py = ax + (bx - ax) * t, ay + (by - ay) * t
                self.line((px, py, 0), (px, py, h), color, 0.8, 0.9)


# --------------------------------------------------------------- foliage --

LEAF = {
    'round': ('#4f6c46', '#66865a', '#86a274'),
    'oak': ('#4a6541', '#5f7f53', '#7f9c6a'),
    'young': ('#5b7a4f', '#749466', '#93b080'),
    'autumn': ('#7a6a3c', '#9b8447', '#bba45c'),
    'conifer': ('#3d5a43', '#4f7154', '#6a8c69'),
    'shrub': ('#55734b', '#6b8b5e', '#89a777'),
}


def draw_tree(c: Canvas, x: float, y: float, size: float, kind: str, seed: int, z: float = 0.0,
              shadow: bool = True) -> None:
    rnd = random.Random(seed * 7919 + int(size * 100))
    bx, by = c.P(x, y, z)
    if shadow:
        c.emit(f'<ellipse cx="{_f(bx + 9 * size)}" cy="{_f(by + 2.5 * size)}" rx="{_f(15 * size)}" ry="{_f(6 * size)}" '
               f'fill="#1c2529" opacity=".22" filter="url(#soft)"/>')
    if kind == 'conifer':
        h = 54 * size
        c.emit(f'<rect x="{_f(bx - 1.6 * size)}" y="{_f(by - 10 * size)}" width="{_f(3.2 * size)}" height="{_f(10 * size)}" fill="#5e4a3a"/>')
        dark, mid, light = LEAF['conifer']
        tiers = 4
        for i in range(tiers):
            t0 = by - 6 * size - i * h / (tiers + 0.6)
            w = 17 * size * (1 - i / (tiers + 1.2))
            tip = t0 - h / tiers * 1.25
            c.emit(f'<polygon points="{_f(bx - w)},{_f(t0)} {_f(bx)},{_f(tip)} {_f(bx + w)},{_f(t0)}" fill="{mid}"/>')
            c.emit(f'<polygon points="{_f(bx + w * 0.05)},{_f(tip + 2)} {_f(bx + w)},{_f(t0)} {_f(bx + w * 0.1)},{_f(t0 + 1.5 * size)}" fill="{dark}"/>')
            c.emit(f'<polygon points="{_f(bx - w)},{_f(t0)} {_f(bx - w * 0.1)},{_f(tip + 3)} {_f(bx - w * 0.35)},{_f(t0 - 1)}" fill="{light}" opacity=".65"/>')
        return
    trunk_h = {'young': 18, 'round': 16, 'oak': 18, 'autumn': 16}.get(kind, 16) * size
    radius = {'young': 10, 'round': 15, 'oak': 19, 'autumn': 15}.get(kind, 15) * size
    tw = (2.2 if kind == 'young' else 3.4) * size
    c.emit(f'<path d="M{_f(bx - tw / 2)},{_f(by)}L{_f(bx - tw / 3)},{_f(by - trunk_h - 4 * size)}L{_f(bx + tw / 3)},{_f(by - trunk_h - 4 * size)}'
           f'L{_f(bx + tw / 2)},{_f(by)}Z" fill="#5f4b3b"/>')
    if kind == 'young':
        c.emit(f'<path d="M{_f(bx - 5 * size)},{_f(by - 1)}l{_f(10 * size)},0" stroke="#6b5a48" stroke-width="1.2"/>')
    dark, mid, light = LEAF.get(kind, LEAF['round'])
    cy = by - trunk_h - radius * 0.72
    blobs: list[tuple[float, float, float]] = []
    count = 5 if kind != 'young' else 3
    for i in range(count):
        ang = (i / count) * 6.283 + rnd.uniform(-0.4, 0.4)
        dist = radius * rnd.uniform(0.35, 0.55)
        blobs.append((bx + math.cos(ang) * dist, cy + math.sin(ang) * dist * 0.75, radius * rnd.uniform(0.5, 0.68)))
    blobs.append((bx, cy - radius * 0.15, radius * 0.7))
    for (px, py, r) in blobs:
        c.emit(f'<circle cx="{_f(px + 1.2 * size)}" cy="{_f(py + 1.5 * size)}" r="{_f(r)}" fill="{dark}"/>')
    for (px, py, r) in blobs:
        c.emit(f'<circle cx="{_f(px)}" cy="{_f(py)}" r="{_f(r * 0.9)}" fill="{mid}"/>')
    for (px, py, r) in blobs:
        if px <= bx + radius * 0.1 and py <= cy + radius * 0.1:
            c.emit(f'<circle cx="{_f(px - r * 0.25)}" cy="{_f(py - r * 0.3)}" r="{_f(r * 0.5)}" fill="{light}" opacity=".85"/>')
    c.emit(f'<circle cx="{_f(bx + radius * 0.35)}" cy="{_f(cy + radius * 0.35)}" r="{_f(radius * 0.42)}" fill="{dark}" opacity=".45"/>')
    for _ in range(int(14 * size) + 6):
        ang, dist = rnd.uniform(0, 6.283), radius * math.sqrt(rnd.random()) * 0.95
        px, py = bx + math.cos(ang) * dist, cy + math.sin(ang) * dist * 0.85 - radius * 0.1
        upper_left = (px - bx) + (py - cy) < 0
        col = light if upper_left and rnd.random() < 0.7 else dark
        c.emit(f'<circle cx="{_f(px)}" cy="{_f(py)}" r="{_f(rnd.uniform(0.9, 1.8) * max(0.7, size))}" fill="{col}" opacity=".75"/>')


def draw_shrub(c: Canvas, x: float, y: float, size: float, seed: int, flowers: str | None = None) -> None:
    rnd = random.Random(seed * 31 + 7)
    bx, by = c.P(x, y)
    c.emit(f'<ellipse cx="{_f(bx + 4 * size)}" cy="{_f(by + 1)}" rx="{_f(10 * size)}" ry="{_f(4 * size)}" fill="#1c2529" opacity=".2" filter="url(#soft)"/>')
    dark, mid, light = LEAF['shrub']
    pts = [(bx + rnd.uniform(-6, 6) * size, by - rnd.uniform(3, 7) * size, rnd.uniform(4, 6.5) * size) for _ in range(4)]
    for px, py, r in pts:
        c.emit(f'<circle cx="{_f(px + 0.8)}" cy="{_f(py + 1)}" r="{_f(r)}" fill="{dark}"/>')
    for px, py, r in pts:
        c.emit(f'<circle cx="{_f(px)}" cy="{_f(py)}" r="{_f(r * 0.86)}" fill="{mid}"/>')
        c.emit(f'<circle cx="{_f(px - r * 0.3)}" cy="{_f(py - r * 0.35)}" r="{_f(r * 0.4)}" fill="{light}" opacity=".8"/>')
    if flowers:
        for _ in range(6):
            fx, fy = bx + rnd.uniform(-7, 7) * size, by - rnd.uniform(3, 10) * size
            c.emit(f'<circle cx="{_f(fx)}" cy="{_f(fy)}" r="{_f(1.1 * size)}" fill="{flowers}"/>')


# -------------------------------------------------------------- vehicles --

VehiclePart = tuple[float, float, float, float, float, float, str]  # a0,a1 (forward) b0,b1 (lateral) z0,z1 colour


def _vehicle_parts(kind: str, color: str) -> tuple[list[VehiclePart], list[tuple[float, float, float, float, float, float, str]]]:
    glass = '#3b4f5a'
    w = 0.095
    parts: list[VehiclePart] = []
    deco: list[tuple[float, float, float, float, float, float, str]] = []  # thin decals, drawn on top
    if kind in ('sedan', 'police'):
        L = 0.21
        parts += [(-L, L, -w, w, 2, 7.5, color), (-L * 0.45, L * 0.35, -w * 0.88, w * 0.88, 7.5, 12, glass),
                  (-L * 0.38, L * 0.28, -w * 0.8, w * 0.8, 12, 12.8, color)]
        if kind == 'police':
            deco += [(-0.05, 0.0, -0.06, 0.06, 12.8, 15, '#c9453d'), (0.0, 0.05, -0.06, 0.06, 12.8, 15, '#3f73c4')]
    elif kind == 'suv':
        L = 0.22
        parts += [(-L, L, -w * 1.05, w * 1.05, 2, 9.5, color), (-L * 0.75, L * 0.35, -w * 0.95, w * 0.95, 9.5, 14.5, glass),
                  (-L * 0.72, L * 0.3, -w * 0.9, w * 0.9, 14.5, 15.6, color)]
    elif kind == 'delivery_van':
        L = 0.23
        parts += [(-L, L * 0.62, -w * 1.08, w * 1.08, 2, 17, color), (L * 0.62, L, -w * 1.02, w * 1.02, 2, 9, color),
                  (L * 0.58, L * 0.72, -w * 0.95, w * 0.95, 9, 15, glass)]
        deco += [(-L * 0.8, L * 0.4, w * 1.08, w * 1.09, 8, 11, '#4f7a8c')]
    elif kind == 'box_truck':
        L = 0.29
        parts += [(-L, L * 0.45, -w * 1.15, w * 1.15, 3, 20, '#e2ded5'), (L * 0.5, L, -w * 1.05, w * 1.05, 2, 13, color),
                  (L * 0.72, L * 0.95, -w * 0.95, w * 0.95, 13, 17, glass), (L * 0.7, L, -w * 1.0, w * 1.0, 17, 18, color)]
    elif kind == 'freight_truck':
        L = 0.36
        parts += [(-L, L * 0.5, -w * 1.15, w * 1.15, 4, 21, color), (L * 0.56, L, -w * 1.05, w * 1.05, 2, 14, '#7a4a42'),
                  (L * 0.72, L * 0.97, -w * 0.95, w * 0.95, 14, 19, glass), (L * 0.6, L * 0.75, -w, w, 14, 22, '#6f433c')]
    elif kind in ('bus', 'brt'):
        L = 0.33 if kind == 'bus' else 0.37
        parts += [(-L, L, -w * 1.15, w * 1.15, 2, 8, color), (-L, L, -w * 1.15, w * 1.15, 8, 15, glass),
                  (-L, L, -w * 1.15, w * 1.15, 15, 18, shade(color, 1.15))]
        if kind == 'brt':
            deco += [(-0.015, 0.015, -w * 1.16, w * 1.16, 2, 18, '#2c3a40')]
    elif kind == 'tram':
        L = 0.38
        parts += [(-L, L, -w * 1.1, w * 1.1, 3, 9, color), (-L, L, -w * 1.1, w * 1.1, 9, 16, glass),
                  (-L, L, -w * 1.1, w * 1.1, 16, 19, shade(color, 1.2)), (-0.06, 0.06, -0.04, 0.04, 19, 21, '#4b5357')]
        deco += [(-0.12, -0.1, -w * 1.11, w * 1.11, 3, 19, '#2c3a40'), (0.1, 0.12, -w * 1.11, w * 1.11, 3, 19, '#2c3a40')]
    elif kind == 'fire_engine':
        L = 0.31
        parts += [(-L, L * 0.55, -w * 1.15, w * 1.15, 3, 14, color), (L * 0.55, L, -w * 1.1, w * 1.1, 3, 13, color),
                  (L * 0.66, L * 0.95, -w, w, 13, 17, glass), (L * 0.62, L, -w * 1.05, w * 1.05, 17, 18, color),
                  (-L * 0.9, L * 0.4, -0.03, 0.03, 14, 17, '#c9cdcd')]
        deco += [(L * 0.7, L * 0.8, -0.07, 0.07, 18, 20, '#f0c75e'), (-L, L, w * 1.16, w * 1.17, 7, 9, '#efe8d6')]
    elif kind == 'ambulance':
        L = 0.25
        parts += [(-L, L * 0.45, -w * 1.1, w * 1.1, 2, 17, color), (L * 0.45, L, -w * 1.05, w * 1.05, 2, 10, color),
                  (L * 0.5, L * 0.8, -w * 0.95, w * 0.95, 10, 14, glass)]
        deco += [(-L, L, w * 1.11, w * 1.12, 7, 10, '#b84a43'), (L * 0.3, L * 0.42, -0.06, 0.06, 17, 19, '#c9453d')]
    elif kind == 'dump_truck':
        L = 0.27
        parts += [(-L, L * 0.4, -w * 1.15, w * 1.15, 3, 13, color), (L * 0.48, L, -w * 1.05, w * 1.05, 2, 12, color),
                  (L * 0.62, L * 0.95, -w * 0.95, w * 0.95, 12, 17, glass), (L * 0.6, L, -w, w, 17, 18, color)]
        deco += [(-L * 0.92, L * 0.32, -w * 0.95, w * 0.95, 13, 14.5, '#8c6b48')]
    elif kind == 'garbage_truck':
        L = 0.28
        parts += [(-L, L * 0.42, -w * 1.15, w * 1.15, 3, 19, color), (L * 0.5, L, -w * 1.05, w * 1.05, 2, 13, '#e1ddd2'),
                  (L * 0.68, L * 0.95, -w * 0.95, w * 0.95, 13, 17, glass), (L * 0.66, L, -w, w, 17, 18, '#e1ddd2'),
                  (-L * 1.04, -L * 0.8, -w * 1.1, w * 1.1, 3, 16, shade(color, 0.8))]
    return parts, deco


_ORIENT = {0: ((1, 0), (0, 1)), 1: ((0, 1), (-1, 0)), 2: ((-1, 0), (0, -1)), 3: ((0, -1), (1, 0))}


def draw_vehicle(c: Canvas, x: float, y: float, orientation: int, kind: str, color: str,
                 shadow: bool = True, style: int = 0) -> None:
    (fx, fy), (lx, ly) = _ORIENT[orientation % 4]
    parts, deco = _vehicle_parts(kind, color)
    if style:
        # Compact, long-wheelbase and high-roof bodies keep the same
        # orientation and subtype markers, including sirens and tram doors.
        length = .82 + .055 * (style % 5)
        width = .90 + .045 * (style % 4)
        height = .85 + .04 * ((style + 1) % 6)
        if kind in ('delivery_van', 'box_truck', 'freight_truck', 'bus', 'brt', 'tram', 'garbage_truck'):
            span = max(part[3] for part in parts)
            near, far = (-.23, .06) if style % 2 else (-.14, .13)
            stripe = shade(color, 1.6) if style % 3 else '#d4b16c'
            deco.append((near, far, span, span + .004, 5.4, 7.5 + style % 3, stripe))
        def resize(part: VehiclePart) -> VehiclePart:
            a0, a1, b0, b1, z0, z1, col = part
            return a0 * length, a1 * length, b0 * width, b1 * width, z0 * height, z1 * height, col
        parts = [resize(part) for part in parts]
        deco = [resize(part) for part in deco]

    def rect(a0: float, a1: float, b0: float, b1: float) -> tuple[float, float, float, float]:
        xs = [x + a * fx + b * lx for a in (a0, a1) for b in (b0, b1)]
        ys = [y + a * fy + b * ly for a in (a0, a1) for b in (b0, b1)]
        return min(xs), min(ys), max(xs), max(ys)

    if shadow:
        a_min = min(p[0] for p in parts)
        a_max = max(p[1] for p in parts)
        bw = max(p[3] for p in parts)
        x0, y0, x1, y1 = rect(a_min, a_max, -bw, bw)
        c.shadow(x0, y0, x1, y1, 12, strength=0.26)
    # wheels
    a_min = min(p[0] for p in parts)
    a_max = max(p[1] for p in parts)
    bw = max(p[3] for p in parts)
    for a in (a_min * 0.68, a_max * 0.68):
        x0, y0, x1, y1 = rect(a - 0.035, a + 0.035, -bw * 1.02, bw * 1.02)
        c.box(x0, y0, x1, y1, 0, 4, '#24292c', outline=0)
    solids = []
    for (a0, a1, b0, b1, z0, z1, col) in parts:
        x0, y0, x1, y1 = rect(a0, a1, b0, b1)
        solids.append(((x0 + x1 + y0 + y1) / 2, z0, (x0, y0, x1, y1, z0, z1, col)))
    solids.sort(key=lambda s: s[0] + s[1] * 0.012)
    for _, _, (x0, y0, x1, y1, z0, z1, col) in solids:
        c.box(x0, y0, x1, y1, z0, z1, col, outline=0.3)
    # head/tail lights on the visible end of the vehicle
    (ba0, ba1, bb0, bb1, bz0, bz1, _bc) = parts[0]
    front_a = max(p[1] for p in parts)
    rear_a = min(p[0] for p in parts)
    showing_front = fx > 0 or fy > 0
    end_a = front_a if showing_front else rear_a
    lamp_col = '#f6efcf' if showing_front else '#d0443b'
    for side in (-1, 1):
        lb = side * bw * 0.68
        lx0, ly0, lx1, ly1 = rect(end_a - 0.002, end_a + 0.002, lb - 0.018, lb + 0.018)
        if fx != 0:
            c.poly([(x1p, ly0, bz0 + 2.5) for x1p in (lx1,)] + [(lx1, ly1, bz0 + 2.5), (lx1, ly1, bz0 + 4.5), (lx1, ly0, bz0 + 4.5)], lamp_col)
        else:
            c.poly([(lx0, ly1, bz0 + 2.5), (lx1, ly1, bz0 + 2.5), (lx1, ly1, bz0 + 4.5), (lx0, ly1, bz0 + 4.5)], lamp_col)
    for (a0, a1, b0, b1, z0, z1, col) in deco:
        x0, y0, x1, y1 = rect(a0, a1, b0, b1)
        if b0 < 0 < b1 and abs(b1) > 0.09:
            # side decal: paint it on whichever long side faces the viewer (+x or +y plane)
            if fx != 0:
                c.poly([(x0, y1, z0), (x1, y1, z0), (x1, y1, z1), (x0, y1, z1)], col)
            else:
                c.poly([(x1, y0, z0), (x1, y1, z0), (x1, y1, z1), (x1, y0, z1)], shade(col, 0.8))
        else:
            c.box(x0, y0, x1, y1, z0, z1, col, outline=0.2)


# ----------------------------------------------------------------- terrain --

_TERRAIN_DECAL_KINDS = ('meadow', 'forest', 'scree')
_TERRAIN_DECAL_SLOTS = {str(8 * style + i) for style in (2, 5, 8) for i in range(6)}


def _validate_terrain_decals(payload: object) -> dict:
    if (not isinstance(payload, dict) or payload.get('format') != 1
            or payload.get('frame_anchor') != [64, 32]
            or not isinstance(payload.get('frames'), dict)):
        raise ValueError('Blender terrain decal projection does not match the atlas anchor')
    frames = payload['frames']
    if set(frames) != _TERRAIN_DECAL_SLOTS:
        raise ValueError('Blender terrain decal projection does not match the land slots')
    point = r'[0-9]{1,3}(?:\.[0-9]{1,2})?,[0-9]{1,3}(?:\.[0-9]{1,2})?'
    polygon = re.compile(rf'{point}(?: {point}){{2,7}}')
    for slot_images in frames.values():
        if not isinstance(slot_images, list) or not 8 <= len(slot_images) <= 96:
            raise ValueError('Blender terrain decal projection exceeds the per-slot face budget')
        for face in slot_images:
            if not isinstance(face, list) or len(face) != 3:
                raise ValueError('Blender terrain decal projection has an invalid face')
            paint, alpha, data = face
            if (not isinstance(paint, str) or not re.fullmatch(r'#[0-9a-f]{6}', paint)
                    or type(alpha) not in (float, int) or not 0 < alpha <= 1
                    or not isinstance(data, str) or not polygon.fullmatch(data)):
                raise ValueError('Blender terrain decal projection has an invalid face')
            vertices = [tuple(map(float, pair.split(','))) for pair in data.split()]
            if any(abs(x - 64) / 64 + abs(y - 32) / 32 > .94 for x, y in vertices):
                raise ValueError('Blender terrain decal face leaves the inset diamond')
            if abs(sum(a[0] * b[1] - a[1] * b[0]
                       for a, b in zip(vertices, vertices[1:] + vertices[:1]))) < .44:
                raise ValueError('Blender terrain decal face is degenerate')
    return frames


@lru_cache(maxsize=1)
def _blender_terrain_decals() -> dict:
    source = Path(__file__).with_name('blender_terrain_decals.json')
    return _validate_terrain_decals(json.loads(source.read_text(encoding='utf-8')))


def _draw_blender_terrain_decals(sheet: Sheet, slot: int) -> None:
    faces = _blender_terrain_decals().get(str(slot))
    if faces is None:
        return
    sheet.body.append(f'<g data-blender-terrain-decal="{_TERRAIN_DECAL_KINDS[(slot % 8) // 2]}">')
    for paint, opacity, points in faces:
        sheet.body.append(f'<polygon points="{points}" fill="{paint}" opacity="{_f(opacity)}"/>')
    sheet.body.append('</g>')


def terrain() -> str:
    sh = Sheet('terrain')
    diamond = '64,0 128,32 64,64 0,32'
    clip = sh.clip('tile', diamond)
    biomes = ['grass', 'grass', 'forest', 'forest', 'rock', 'rock', 'water', 'water']
    for style in range(STYLE_COUNT):
        for i, kind in enumerate(biomes):
            rnd = random.Random(1000 + i + style * 401)
            x0, y0 = slot_origin(sh.name, style * len(biomes) + i)
            sh.body.append(f'<g transform="translate({x0},{y0})"><g clip-path="{clip}">')
            base = {'grass': PAL['grass'], 'forest': PAL['forest'], 'rock': PAL['rock'], 'water': PAL['water']}[kind]
            if style:
                targets = {'water': '#6397a8', 'grass': '#a1a768', 'forest': '#496b52', 'rock': '#a19580'}
                base = mix(base, targets[kind], (style - 4) * 0.075)
            sh.body.append(f'<polygon points="{diamond}" fill="{base}"/>')
            if kind == 'water':
                # Leave the shoreline and depth contrast to world-space lighting.
                sh.body.append(f'<polygon points="{diamond}" fill="{sh.linear(shade(base, 1.015), shade(base, 0.98))}"/>')
                for _ in range((5 if i % 2 else 4) if not style else 2 + style % 6):
                    x, y = rnd.uniform(14, 100), rnd.uniform(14, 52)
                    w = rnd.uniform(10, 22) if not style else rnd.uniform(7 + style, 15 + style * 2)
                    sh.body.append(f'<path d="M{_f(x)},{_f(y)}q{_f(w / 4)},-2.2 {_f(w / 2)},0t{_f(w / 2)},0" fill="none" stroke="#8fb3c8" stroke-width="1.1" opacity=".34"/>')
                for _ in range(5):
                    x, y = rnd.uniform(20, 108), rnd.uniform(12, 52)
                    sh.body.append(f'<path d="M{_f(x)},{_f(y)}h{_f(rnd.uniform(3, 6))}" stroke="#d6e6ee" stroke-width="1" opacity=".55"/>')
            else:
                light, dark = shade(base, 1.07), shade(base, 0.9)
                for _ in range(16):
                    x, y = rnd.uniform(0, 128), rnd.uniform(0, 64)
                    col = light if rnd.random() < 0.5 else dark
                    sh.body.append(f'<ellipse cx="{_f(x)}" cy="{_f(y)}" rx="{_f(rnd.uniform(6, 16))}" ry="{_f(rnd.uniform(3, 7))}" fill="{col}" opacity=".45"/>')
                if kind == 'grass':
                    for _ in range(26 if not style else 11 + style * 3):
                        x, y = rnd.uniform(8, 120), rnd.uniform(6, 58)
                        h = rnd.uniform(2, 3.6)
                        col = '#6c8560' if rnd.random() < 0.6 else '#93a97f'
                        sh.body.append(f'<path d="M{_f(x)},{_f(y)}l-1,-{_f(h)}M{_f(x)},{_f(y)}l1.3,-{_f(h * 0.85)}" stroke="{col}" stroke-width=".9" opacity=".8"/>')
                    for _ in range(3 if i == 0 else 5):
                        x, y = rnd.uniform(20, 108), rnd.uniform(14, 50)
                        col = ('#e4dcb0', '#d6c3d8', '#f4d186', '#e2e4ca', '#a7bec0')[style % 5] if style else ('#e4dcb0' if rnd.random() < 0.6 else '#d6c3d8')
                        sh.body.append(f'<circle cx="{_f(x)}" cy="{_f(y)}" r=".9" fill="{col}" opacity=".85"/>')
                elif kind == 'forest':
                    for _ in range(30):
                        x, y = rnd.uniform(6, 122), rnd.uniform(4, 60)
                        col = rnd.choice(['#7c7148', '#5b6f4b', '#86774c', '#4f6444'])
                        sh.body.append(f'<ellipse cx="{_f(x)}" cy="{_f(y)}" rx="{_f(rnd.uniform(1.2, 2.6))}" ry="{_f(rnd.uniform(0.8, 1.4))}" fill="{col}" opacity=".75"/>')
                    for _ in range(4):
                        x, y = rnd.uniform(20, 108), rnd.uniform(14, 50)
                        sh.body.append(f'<ellipse cx="{_f(x)}" cy="{_f(y)}" rx="5" ry="3" fill="#56714c"/><ellipse cx="{_f(x - 1.5)}" cy="{_f(y - 1)}" rx="2.6" ry="1.6" fill="#6f8c61"/>')
                else:  # rock
                    for _ in range((9 if i == 4 else 12) if not style else 5 + style):
                        x, y = rnd.uniform(14, 114), rnd.uniform(10, 54)
                        r = rnd.uniform(2.2, 6.5)
                        sh.body.append(f'<ellipse cx="{_f(x + 1)}" cy="{_f(y + 1)}" rx="{_f(r)}" ry="{_f(r * 0.6)}" fill="#5a5c5c" opacity=".55"/>'
                                       f'<ellipse cx="{_f(x)}" cy="{_f(y)}" rx="{_f(r)}" ry="{_f(r * 0.58)}" fill="#8e8f8b"/>'
                                       f'<ellipse cx="{_f(x - r * 0.3)}" cy="{_f(y - r * 0.22)}" rx="{_f(r * 0.5)}" ry="{_f(r * 0.28)}" fill="#a8a9a3"/>')
                    for _ in range(8):
                        x, y = rnd.uniform(14, 114), rnd.uniform(10, 54)
                        sh.body.append(f'<path d="M{_f(x)},{_f(y)}l2,-2.5l1.5,2.5" stroke="#7a8c66" stroke-width=".9" fill="none"/>')
            _draw_blender_terrain_decals(sh, style * len(biomes) + i)
            sh.body.append('</g></g>')
    return sh.svg()


# ------------------------------------------------------------------- roads --

ROAD_HALF = {'local': 0.275, 'collector': 0.34, 'arterial': 0.41, 'highway': 0.45}
ROAD_MATERIALS = (
    ('#3f454a', '#b9b1a5', '#d4cdc1'), ('#383e44', '#c5bcad', '#ddd6c5'),
    ('#58585a', '#b2a28f', '#cfc0ad'), ('#44474a', '#959e7e', '#c8c6b1'),
    ('#52606a', '#b7b8b1', '#dedfda'), ('#4a4644', '#ab8f79', '#c9b5a1'),
    ('#545957', '#a5a99a', '#cdd4c6'), ('#343b42', '#a19f98', '#cac7bb'),
    ('#514d48', '#c4ac92', '#dccebd'), ('#424b4d', '#a6ada1', '#cdd0c5'),
)



def _dash_segments(start: float, end: float, dash: float = 0.09, gap: float = 0.07) -> list[tuple[float, float]]:
    """Dashes measured from the tile edge (start) inward so neighbouring tiles join seamlessly."""
    segs: list[tuple[float, float]] = []
    direction = 1 if end > start else -1
    first = True
    total = abs(end - start)
    travelled = 0.0
    while travelled < total - 1e-6:
        length = dash / 2 if first else dash
        seg_end = min(total, travelled + length)
        segs.append((start + direction * travelled, start + direction * seg_end))
        travelled = seg_end + gap
        first = False
    return segs


_BLENDER_ROAD_INLAY_TONES = {
    'patch': (.76, .82), 'repair': (1.22, .84), 'crack': (.49, .94),
    'rubber': (.51, 1.0), 'metal': (1.52, .92),
}


@lru_cache(maxsize=1)
def _blender_road_inlays() -> dict:
    source = Path(__file__).with_name('blender_road_details.json')
    payload = json.loads(source.read_text(encoding='utf-8'))
    frames = payload['frames']
    if payload['format'] != 1 or payload['units_per_tile'] != 10000 or set(frames) != set(ROAD_HALF):
        raise ValueError('Blender road inlays do not match the runtime road atlas')
    for cls, h in ROAD_HALF.items():
        if len(frames[cls]) != 16:
            raise ValueError('Blender road inlays must cover all cardinal masks')
        h0 = h - .004
        for mask, faces in enumerate(frames[cls]):
            rects = [(-h0, -h0, h0, h0)]
            for key, bounds in ((1, (-h0, -.47, h0, 0)), (2, (0, -h0, .47, h0)),
                                (4, (-h0, 0, h0, .47)), (8, (-.47, -h0, 0, h0))):
                if mask & key:
                    rects.append(bounds)
            for kind, ordinates in faces:
                if kind not in _BLENDER_ROAD_INLAY_TONES or len(ordinates) % 2 or not 6 <= len(ordinates) <= 64:
                    raise ValueError('Malformed Blender road inlay polygon')
                if not all(type(n) is int for n in ordinates):
                    raise ValueError('Malformed Blender road inlay coordinates')
                points = list(zip(ordinates[::2], ordinates[1::2]))
                if not any(all(x0 <= x/10000 <= x1 and y0 <= y/10000 <= y1 for x, y in points)
                           for x0, y0, x1, y1 in rects):
                    raise ValueError('Blender road inlay leaves the allowed asphalt footprint')
    return frames


def _draw_blender_road_inlays(c: Canvas, cls: str, mask: int, asphalt: str) -> None:
    for kind, ordinates in _blender_road_inlays()[cls][mask]:
        tone, opacity = _BLENDER_ROAD_INLAY_TONES[kind]
        points = [(x / 10000, y / 10000, 0) for x, y in zip(ordinates[::2], ordinates[1::2])]
        c.poly(points, shade(asphalt, tone), opacity, extra=f' data-blender-road-detail="{kind}"')


def roads() -> str:
    sh = Sheet('roads')
    arms = {1: (0, -1), 2: (1, 0), 4: (0, 1), 8: (-1, 0)}
    for style in range(STYLE_COUNT):
        for row, cls in enumerate(ROAD_HALF):
            asphalt, sidewalk, curb = ROAD_MATERIALS[style]
            h = ROAD_HALF[cls]
            for mask in range(16):
                x0, y0 = slot_origin(sh.name, (style * len(ROAD_HALF) + row) * 16 + mask)
                c = Canvas(sh, x0 + 64, y0 + 32)
                sh.body.append(sh.slot(x0, y0, 128, 64))
                # sidewalk / verge
                c.ground(-0.5, -0.5, 0.5, 0.5, sidewalk)
                for k in range(1, 4):
                    u = -0.5 + k * 0.25
                    c.line((u, -0.5, 0), (u, 0.5, 0), '#a59d91', 0.6, 0.55)
                    c.line((-0.5, u, 0), (0.5, u, 0), '#a59d91', 0.6, 0.55)
                present = [b for b in (1, 2, 4, 8) if mask & b]
                degree = len(present)
                # asphalt
                c.ground(-h, -h, h, h, asphalt)
                for b in present:
                    dx, dy = arms[b]
                    if dx:
                        x0, x1 = (h, 0.5) if dx > 0 else (-0.5, -h)
                        c.ground(x0, -h, x1, h, asphalt)
                    else:
                        y0, y1 = (h, 0.5) if dy > 0 else (-0.5, -h)
                        c.ground(-h, y0, h, y1, asphalt)
                # subtle asphalt wear in the wheel paths
                c.ground(-h * 0.85, -h * 0.85, h * 0.85, h * 0.85, '#474d52', 0.35)
                if style:
                    # Surface patches, inspection covers and utility cuts never
                    # extend to the map-cell join or replace the lane markings.
                    for patch in range(1 + style % 3):
                        x, y = c.rnd.uniform(-h * .65, h * .38), c.rnd.uniform(-h * .65, h * .38)
                        w = c.rnd.uniform(.06, .14)
                        c.ground(x, y, x + w, y + .07, shade(asphalt, .77 + .025 * style), opacity=.72)
                    if style in (2, 5, 8):
                        c.line((-h * .8, h * .55, 0), (h * .8, h * .55, 0), '#a9a39a', .8, .5, dash='3 1')
                    if style in (3, 6, 9):
                        cx, cy = c.P(h * .63, -h * .55)
                        c.emit(f'<ellipse cx="{_f(cx)}" cy="{_f(cy)}" rx="3.6" ry="1.8" fill="#333d40" stroke="#9fa6a4" stroke-width=".6"/>')
                if style in (3, 6, 9):
                    _draw_blender_road_inlays(c, cls, mask, asphalt)
                # curbs: every asphalt boundary that is not a tile-edge cut
                segs: list[tuple[tuple[float, float], tuple[float, float]]] = []
                # north side of centre square / north arm sides
                if 1 in present:
                    segs += [((-h, -h), (-h, -0.5)), ((h, -h), (h, -0.5))]
                else:
                    segs += [((-h, -h), (h, -h))]
                if 4 in present:
                    segs += [((-h, h), (-h, 0.5)), ((h, h), (h, 0.5))]
                else:
                    segs += [((-h, h), (h, h))]
                if 2 in present:
                    segs += [((h, -h), (0.5, -h)), ((h, h), (0.5, h))]
                else:
                    segs += [((h, -h), (h, h))]
                if 8 in present:
                    segs += [((-h, -h), (-0.5, -h)), ((-h, h), (-0.5, h))]
                else:
                    segs += [((-h, -h), (-h, h))]
                for (ax, ay), (bx, by) in segs:
                    if (ax, ay) == (bx, by):
                        continue
                    c.line((ax, ay, 0), (bx, by, 0), curb, 1.6, 0.95, 'butt')
                # markings
                intersection = degree >= 3
                straight = mask in (5, 10)
                if cls != 'local' or intersection:
                    for b in present:
                        dx, dy = arms[b]
                        inner = h + 0.02 if intersection else 0.0
                        if cls != 'local':
                            if cls == 'collector':
                                for s0, s1 in _dash_segments(0.5, inner):
                                    c.line((dx * s0, dy * s0, 0), (dx * s1, dy * s1, 0), PAL['lane_white'], 1.3, 0.85, 'butt')
                            else:
                                off = 0.018
                                for sgn in (-1, 1):
                                    ox, oy = (0, sgn * off) if dx else (sgn * off, 0)
                                    c.line((dx * 0.5 + ox, dy * 0.5 + oy, 0), (dx * inner + ox, dy * inner + oy, 0), PAL['lane_yellow'], 1.1, 0.95, 'butt')
                                lane_start = max(inner, h + 0.02) if not straight else inner
                                for sgn in (-1, 1):
                                    ox, oy = (0, sgn * h / 2) if dx else (sgn * h / 2, 0)
                                    for s0, s1 in _dash_segments(0.5, lane_start):
                                        c.line((dx * s0 + ox, dy * s0 + oy, 0), (dx * s1 + ox, dy * s1 + oy, 0), PAL['lane_white'], 1.0, 0.8, 'butt')
                        if intersection:
                            # crosswalk stripes just outside the junction box
                            n = 7 if cls == 'local' else 9 if cls == 'collector' else 11
                            for k in range(n):
                                t0 = -h + 0.03 + (2 * h - 0.06) * k / n
                                t1 = t0 + (2 * h - 0.06) / n * 0.55
                                a0, a1 = h + 0.025, h + 0.095
                                if dx:
                                    c.ground(dx * a0 if dx > 0 else dx * a1, t0, dx * a1 if dx > 0 else dx * a0, t1, '#e6e2d6', 0.85)
                                else:
                                    c.ground(t0, dy * a0 if dy > 0 else dy * a1, t1, dy * a1 if dy > 0 else dy * a0, '#e6e2d6', 0.85)
                # surface wear: patches, a manhole and curbside storm drains
                rnd = random.Random(row * 97 + mask * 13)
                for _ in range(2):
                    px, py = rnd.uniform(-h * 0.7, h * 0.7), rnd.uniform(-h * 0.7, h * 0.7)
                    c.ground(px - 0.05, py - 0.03, px + 0.03, py + 0.04, '#363b3f', 0.55)
                mx, my = (h * 0.45, -h * 0.35) if mask % 2 else (-h * 0.35, h * 0.45)
                sx, sy = c.P(mx, my)
                c.emit(f'<ellipse cx="{_f(sx)}" cy="{_f(sy)}" rx="3.4" ry="1.7" fill="#2d3236" stroke="#575d61" stroke-width=".6"/>')
                if degree:
                    b = present[0]
                    dx, dy = arms[b]
                    if dx:
                        gx0, gx1 = sorted((dx * (h + 0.12), dx * (h + 0.18)))
                        c.ground(gx0, h - 0.035, gx1, h - 0.005, '#24292c')
                    else:
                        gy0, gy1 = sorted((dy * (h + 0.12), dy * (h + 0.18)))
                        c.ground(h - 0.035, gy0, h - 0.005, gy1, '#24292c')
                for _ in range(3):
                    px, py = rnd.uniform(-h, h), rnd.uniform(-h, h)
                    c.polyline([(px, py, 0), (px + rnd.uniform(-0.06, 0.06), py + rnd.uniform(-0.06, 0.06), 0),
                                (px + rnd.uniform(-0.08, 0.08), py + rnd.uniform(-0.08, 0.08), 0)], '#2a2f33', 0.5, 0.5)
                if degree == 0:
                    c.ground(-h * 0.4, -h * 0.4, h * 0.4, h * 0.4, '#4a5055')
                sh.body.append('</g>')
    return sh.svg()


# --------------------------------------------------------------- buildings --

BUILDINGS = [
 ('res_low_detached_01','residential','low'),('res_low_detached_02','residential','low'),('res_low_detached_03','residential','low'),
 ('res_mid_rowhouse_01','residential','medium'),('res_mid_walkup_01','residential','medium'),('res_mid_courtyard_01','residential','medium'),
 ('res_high_slab_01','residential','high'),('res_high_podium_01','residential','high'),('res_high_tower_01','residential','high'),
 ('com_low_corner_01','commercial','low'),('com_low_strip_01','commercial','low'),('com_low_office_01','commercial','low'),
 ('com_mid_block_01','commercial','medium'),('com_mid_office_01','commercial','medium'),('com_mid_hotel_01','commercial','medium'),
 ('com_high_office_01','commercial','high'),('com_high_hotel_01','commercial','high'),('com_high_corporate_01','commercial','high'),
 ('ind_low_workshop_01','industrial','low'),('ind_low_repair_01','industrial','low'),('ind_low_warehouse_01','industrial','low'),
 ('ind_mid_distribution_01','industrial','medium'),('ind_mid_logistics_01','industrial','medium'),('ind_mid_factory_01','industrial','medium'),
 ('ind_high_plant_01','industrial','high'),('ind_high_processing_01','industrial','high'),('ind_high_manufacturing_01','industrial','high')]


def _lot(c: Canvas, fill: str, inset: float = 0.03) -> None:
    c.surface(-0.5 + inset, -0.5 + inset, 0.5 - inset, 0.5 - inset, fill)
    # curb/edge strip around the lot
    e0, e1 = -0.5 + inset, 0.5 - inset
    c.line((e0, e1, 0), (e1, e1, 0), '#d4cdc1', 1.0, 0.7, 'butt')
    c.line((e1, e0, 0), (e1, e1, 0), '#a39c90', 1.0, 0.7, 'butt')


def _rooftop_units(c: Canvas, z: float, spots: Sequence[tuple[float, float, float, float]]) -> None:
    for (x, y, w, h) in spots:
        c.box(x - w, y - w * 0.7, x + w, y + w * 0.7, z, z + h, '#a7aba9', outline=0.25)
        cx, cy = c.P(x, y, z + h)
        c.emit(f'<ellipse cx="{_f(cx)}" cy="{_f(cy)}" rx="{_f(w * 40)}" ry="{_f(w * 20)}" fill="#7f8584" opacity=".7"/>')


def res_detached_01(c: Canvas) -> None:
    _lot(c, PAL['lawn'])
    c.surface(0.18, 0.1, 0.36, 0.47, PAL['paving'])               # driveway
    c.ground(-0.05, 0.12, 0.01, 0.47, '#cbc4b6')                 # path
    c.tree(-0.32, -0.3, 1.0, 'oak', 3)
    c.shadow(-0.24, -0.2, 0.36, 0.12, 36)
    c.box(-0.24, -0.2, 0.18, 0.12, 0, 22, PAL['siding_cream'])
    c.windows('L', 0.12, -0.24, 0.18, 0, 22, 22, 3, hfrac=0.45, sill=PAL['trim'])
    c.windows('R', 0.18, -0.2, 0.12, 0, 22, 22, 2, hfrac=0.45, sill=PAL['trim'])
    c.door('L', 0.12, -0.02, 0.05, 13, '#6a4d3c')
    c.gable_x(-0.24, -0.2, 0.18, 0.12, 22, 15, PAL['roof_shingle'], PAL['siding_cream'])
    c.box(-0.14, -0.08, -0.09, -0.03, 30, 42, PAL['brick'])       # chimney
    c.box(0.18, -0.12, 0.36, 0.1, 0, 17, PAL['siding_cream'])     # garage
    c.face_quad('L', 0.1, 0.2, 0.34, 0, 12, '#e6e1d6')
    for k in range(1, 4):
        c.face_line('L', 0.1, 0.2, 0.34, k * 3, k * 3, '#b9b2a4', 0.6)
    c.flat_roof(0.18, -0.12, 0.36, 0.1, 17, PAL['roof_shingle'], 0.0)
    c.box(-0.12, 0.12, 0.08, 0.2, 0, 1.5, '#b6ab98')               # porch deck
    c.shrub(-0.2, 0.2, 0.8, 1)
    c.shrub(0.1, 0.24, 0.7, 2, '#e3c86a')


def res_detached_02(c: Canvas) -> None:
    _lot(c, PAL['lawn2'])
    c.surface(-0.06, 0.2, 0.18, 0.47, PAL['paving'])
    c.tree(0.33, -0.3, 0.9, 'round', 5)
    c.shadow(-0.34, -0.22, 0.28, 0.2, 30)
    c.box(-0.34, -0.22, 0.28, 0.02, 0, 18, PAL['siding_blue'])
    c.windows('R', 0.28, -0.22, 0.02, 0, 18, 18, 1, wfrac=0.5, hfrac=0.45, sill=PAL['trim'])
    c.box(-0.34, 0.02, -0.08, 0.26, 0, 18, PAL['siding_blue'])
    c.windows('L', 0.26, -0.34, -0.08, 0, 18, 18, 2, hfrac=0.45, sill=PAL['trim'])
    c.windows('R', -0.08, 0.02, 0.26, 0, 18, 18, 1, hfrac=0.45, sill=PAL['trim'])
    c.box(-0.08, 0.02, 0.2, 0.2, 0, 16, PAL['siding_blue'])        # garage wing
    c.face_quad('L', 0.2, -0.04, 0.17, 0, 11, '#e9e5dc')
    c.door('R', 0.2, 0.08, 0.06, 12, '#5d4a3d')
    c.hip(-0.34, -0.22, 0.28, 0.02, 18, 11, PAL['roof_slate'])
    c.hip(-0.34, 0.02, -0.08, 0.26, 18, 9, PAL['roof_slate'])
    c.hip(-0.08, 0.02, 0.2, 0.2, 16, 7, PAL['roof_slate'])
    c.car(0.06, 0.36, 3, '#a8473f')
    c.fence([(-0.46, 0.46), (-0.46, -0.46), (0.46, -0.46)], 5, '#d9d4c8', 0.05)
    c.shrub(-0.38, 0.36, 0.75, 4)
    c.shrub(0.32, 0.2, 0.8, 6, '#d78ea0')


def res_detached_03(c: Canvas) -> None:
    _lot(c, PAL['lawn'])
    c.surface(0.2, -0.1, 0.46, 0.14, PAL['paving'])
    c.ground(0.0, 0.2, 0.05, 0.47, '#cbc4b6')
    c.ground(-0.4, 0.26, -0.12, 0.42, '#7b6a52')                  # garden bed
    for k in range(3):
        c.line((-0.38, 0.29 + k * 0.05, 0), (-0.14, 0.29 + k * 0.05, 0), '#5f7f4c', 2.0, 0.9)
    c.tree(-0.34, -0.34, 1.05, 'round', 8)
    c.shadow(-0.17, -0.22, 0.17, 0.2, 52)
    c.box(-0.17, -0.22, 0.17, 0.2, 0, 36, PAL['siding_sage'])
    c.windows('L', 0.2, -0.17, 0.17, 0, 36, 18, 2, hfrac=0.5, sill=PAL['trim'])
    c.windows('R', 0.17, -0.22, 0.2, 0, 36, 18, 3, hfrac=0.5, sill=PAL['trim'])
    c.door('L', 0.2, 0.025, 0.05, 13, '#3f5a6a')
    c.gable_y(-0.17, -0.22, 0.17, 0.2, 36, 16, PAL['roof_red'], PAL['siding_sage'])
    c.box(0.04, -0.12, 0.1, -0.06, 42, 56, PAL['brick_dark'])
    c.box(-0.08, 0.2, 0.12, 0.28, 0, 1.5, '#b6ab98')
    c.line((-0.07, 0.28, 1.5), (-0.07, 0.28, 14), PAL['trim'], 1.2)
    c.line((0.11, 0.28, 1.5), (0.11, 0.28, 14), PAL['trim'], 1.2)
    c.box(-0.09, 0.2, 0.13, 0.3, 14, 16, PAL['roof_red'])
    c.car(0.33, 0.02, 0, '#4d6d84', 'suv')
    c.shrub(0.24, 0.32, 0.8, 9, '#e3c86a')


def res_rowhouse(c: Canvas) -> None:
    _lot(c, PAL['paving'])
    c.surface(-0.46, 0.24, 0.46, 0.46, PAL['lawn'])
    units = [(-0.4, -0.13, 56, PAL['brick']), (-0.13, 0.14, 62, PAL['brick_tan']), (0.14, 0.41, 56, PAL['brick_brown'])]
    c.shadow(-0.4, -0.26, 0.41, 0.2, 60)
    for i, (x0, x1, h, col) in enumerate(units):
        c.box(x0, -0.26, x1, 0.2, 0, h, col)
        c.windows('L', 0.2, x0, x1, 0, h - 4, 18, 2, '#4f6875', 0.5, 0.55, sill=PAL['trim'], skip_floors=0)
        c.door('L', 0.2, x0 + 0.06, 0.05, 13, '#3b4a52')
        c.box(x0 - 0.005, -0.265, x1 + 0.005, 0.205, h - 3, h, shade(col, 0.75))      # cornice
        c.flat_roof(x0, -0.26, x1, 0.2, h, PAL['roof_dark'])
        c.box(x0 + 0.02, 0.2, x0 + 0.1, 0.26, 0, 3, PAL['stone'])                      # stoop
        c.box(x1 - 0.1, -0.2, x1 - 0.04, -0.14, h, h + 6, shade(col, 0.85))            # chimney
    c.windows('R', 0.41, -0.26, 0.2, 0, 52, 18, 3, '#4f6875', 0.5, 0.55, sill=PAL['trim'])
    c.tree(-0.3, 0.38, 0.8, 'young', 11)
    c.tree(0.3, 0.38, 0.8, 'young', 12)


def res_walkup(c: Canvas) -> None:
    _lot(c, PAL['paving'])
    c.shadow(-0.34, -0.32, 0.34, 0.28, 80)
    c.box(-0.34, -0.32, 0.34, 0.28, 0, 78, PAL['brick_dark'])
    c.face_quad('L', 0.28, -0.34, 0.34, 0, 8, shade(PAL['stone'], LIT))
    c.face_quad('R', 0.34, -0.32, 0.28, 0, 8, shade(PAL['stone'], SHADE))
    c.windows('L', 0.28, -0.34, 0.34, 8, 78, 17.5, 5, '#4b6270', 0.5, 0.6, sill=PAL['stone'])
    c.windows('R', 0.34, -0.32, 0.28, 8, 78, 17.5, 4, '#4b6270', 0.5, 0.6, sill=PAL['stone'])
    c.door('L', 0.28, 0.0, 0.07, 9, '#3a3f42', 0)
    c.box(-0.06, 0.28, 0.06, 0.34, 0, 2.5, PAL['stone'])
    # fire escape on the +x face
    for k in range(4):
        z = 8 + k * 17.5 + 1
        c.box(0.34, -0.2, 0.39, 0.0, z, z + 1, '#2f3538', outline=0)
        c.line((0.39, -0.2, z + 1), (0.39, 0.0, z + 1 + 5), '#2f3538', 0.7)
        c.line((0.39, -0.2, z + 6), (0.39, 0.0, z + 6), '#2f3538', 0.7)
    c.box(-0.35, -0.33, 0.35, 0.29, 74, 79, PAL['stone'])
    c.flat_roof(-0.34, -0.32, 0.34, 0.28, 79, PAL['roof_dark'])
    c.box(-0.2, -0.2, -0.06, -0.08, 79, 88, PAL['brick_dark'])
    for (lx, ly) in ((0.06, -0.2), (0.2, -0.2), (0.06, -0.06), (0.2, -0.06)):
        c.line((lx, ly, 79), (lx, ly, 92), '#5b4c3f', 1.0)
    c.cylinder(0.13, -0.13, 0.085, 92, 106, '#8a6a4e', '#6f5642')
    c.tree(-0.4, 0.4, 0.7, 'young', 21)
    c.tree(0.42, 0.38, 0.7, 'young', 22)


def res_courtyard(c: Canvas) -> None:
    _lot(c, PAL['paving'])
    st = PAL['stone_warm']
    h = 58
    c.shadow(-0.42, -0.42, 0.42, 0.42, h)
    c.box(-0.42, -0.42, 0.42, -0.16, 0, h, st)
    c.box(-0.42, -0.16, -0.16, 0.42, 0, h, st)
    c.windows('L', 0.42, -0.42, -0.16, 0, h, 19, 3, '#4f6672', 0.5, 0.55, sill=PAL['trim'])
    c.windows('R', -0.16, -0.16, 0.42, 0, h, 19, 4, '#4f6672', 0.5, 0.55, sill=PAL['trim'])
    c.windows('L', -0.16, -0.16, 0.16, 0, h, 19, 3, '#4f6672', 0.5, 0.55, sill=PAL['trim'])
    c.surface(-0.16, -0.16, 0.16, 0.44, PAL['lawn'])
    c.surface(-0.03, -0.16, 0.03, 0.44, '#cdc4b2')
    c.tree(0.0, 0.08, 0.85, 'round', 31)
    c.box(0.16, -0.16, 0.42, 0.42, 0, h, st)
    c.windows('L', 0.42, 0.16, 0.42, 0, h, 19, 3, '#4f6672', 0.5, 0.55, sill=PAL['trim'])
    c.windows('R', 0.42, -0.42, 0.42, 0, h, 19, 8, '#4f6672', 0.5, 0.55, sill=PAL['trim'])
    for (x0, y0, x1, y1) in ((-0.42, -0.42, 0.42, -0.16), (-0.42, -0.16, -0.16, 0.42), (0.16, -0.16, 0.42, 0.42)):
        c.box(x0 - 0.008, y0 - 0.008, x1 + 0.008, y1 + 0.008, h - 3, h, shade(st, 0.78), outline=0.15)
        c.flat_roof(x0, y0, x1, y1, h, PAL['roof_dark'], 0.02)


def res_slab(c: Canvas) -> None:
    _lot(c, PAL['paving'])
    c.surface(-0.46, 0.2, 0.46, 0.46, PAL['lawn'])
    c.shadow(-0.42, -0.14, 0.42, 0.14, 120)
    h = 122
    c.box(-0.42, -0.14, 0.42, 0.14, 0, h, PAL['precast'])
    c.windows('R', 0.42, -0.14, 0.14, 0, h, 12, 2, '#4f6672', 0.55, 0.55)
    c.face_quad('L', 0.14, -0.42, 0.42, 0, 10, '#556c78')
    for k in range(1, 10):
        z = k * 12
        c.face_quad('L', 0.14, -0.4, 0.4, z + 3, z + 10, '#4f6672')
        c.box(-0.4, 0.14, 0.4, 0.19, z, z + 1.8, PAL['trim'], outline=0.12)
        c.face_quad('L', 0.19, -0.4, 0.4, z + 1.8, z + 5, '#d8e0e2', 0.45)
    c.box(-0.43, -0.15, 0.43, 0.15, h, h + 3, shade(PAL['precast'], 0.9))
    c.flat_roof(-0.42, -0.14, 0.42, 0.14, h + 3, PAL['roof_membrane'])
    _rooftop_units(c, h + 3, [(-0.2, 0.0, 0.06, 7), (0.2, 0.0, 0.05, 5)])
    c.tree(-0.34, 0.36, 0.85, 'round', 41)
    c.tree(0.32, 0.36, 0.85, 'round', 42)


def res_podium(c: Canvas) -> None:
    _lot(c, PAL['paving'])
    c.shadow(-0.42, -0.42, 0.42, 0.42, 120)
    c.box(-0.42, -0.42, 0.42, 0.42, 0, 26, PAL['brick_tan'])
    c.face_quad('L', 0.42, -0.4, 0.4, 2, 12, '#55717f')
    c.face_quad('R', 0.42, -0.4, 0.4, 2, 12, '#55717f')
    c.windows('L', 0.42, -0.42, 0.42, 13, 26, 13, 6, '#4f6672', 0.55, 0.6)
    c.windows('R', 0.42, -0.42, 0.42, 13, 26, 13, 6, '#4f6672', 0.55, 0.6)
    c.flat_roof(-0.42, -0.42, 0.42, 0.42, 26, '#9aa39b')
    tx0, ty0, tx1, ty1 = -0.3, -0.3, 0.14, 0.1
    c.box(tx0, ty0, tx1, ty1, 26, 128, PAL['concrete_light'])
    for k in range(8):
        z = 28 + k * 12.5
        c.face_quad('L', ty1, tx0 + 0.03, tx1 - 0.03, z + 2, z + 10, '#4c6371')
        c.face_quad('R', tx1, ty0 + 0.03, ty1 - 0.03, z + 2, z + 10, '#4c6371')
        c.face_line('L', ty1, tx0, tx1, z, z, '#a29d92', 0.8)
    c.face_quad('L', ty1, tx1 - 0.08, tx1 - 0.04, 26, 128, '#e7e3da')
    c.box(tx0 - 0.01, ty0 - 0.01, tx1 + 0.01, ty1 + 0.01, 128, 131, '#8d9396')
    c.flat_roof(tx0, ty0, tx1, ty1, 131)
    # roof garden on the podium
    c.ground(0.18, -0.38, 0.38, 0.38, '#7b9a68', 26)
    c.ground(-0.38, 0.16, 0.14, 0.38, '#7b9a68', 26)
    c.tree(0.28, 0.25, 0.6, 'young', 51, 26)
    c.tree(-0.1, 0.28, 0.6, 'young', 52, 26)


def res_tower(c: Canvas) -> None:
    _lot(c, PAL['paving'])
    c.surface(-0.44, 0.18, -0.06, 0.44, PAL['lawn'])
    c.shadow(-0.2, -0.2, 0.2, 0.2, 130)
    c.box(-0.2, -0.2, 0.2, 0.2, 0, 126, '#d9d6cc')
    c.face_quad('L', 0.2, -0.18, 0.18, 0, 10, '#4b6270')
    c.face_quad('R', 0.2, -0.18, 0.18, 0, 10, '#3f5562')
    for k in range(1, 10):
        z = k * 12.4
        c.face_quad('L', 0.2, -0.17, 0.11, z + 2, z + 10, '#56707f')
        c.face_quad('R', 0.2, -0.11, 0.17, z + 2, z + 10, '#56707f')
        c.box(0.11, 0.2, 0.2, 0.25, z, z + 1.6, PAL['trim'], outline=0.1)   # corner balconies
        c.box(0.2, 0.11, 0.25, 0.2, z, z + 1.6, PAL['trim'], outline=0.1)
    c.box(-0.16, -0.16, 0.16, 0.16, 126, 134, '#7a8f99')
    c.flat_roof(-0.16, -0.16, 0.16, 0.16, 134)
    c.box(-0.05, -0.05, 0.05, 0.05, 134, 140, '#a7aba9')
    c.tree(-0.3, 0.32, 0.75, 'round', 61)
    c.tree(0.32, 0.36, 0.6, 'young', 62)
    c.lamp(0.3, 0.26)


def com_corner(c: Canvas) -> None:
    _lot(c, PAL['sidewalk'])
    c.shadow(-0.36, -0.36, 0.34, 0.34, 44)
    col = PAL['brick_tan']
    c.box(-0.36, -0.36, 0.34, 0.34, 0, 40, col)
    c.face_quad('L', 0.34, -0.33, 0.31, 2, 15, '#4f6c79')
    c.face_quad('R', 0.34, -0.33, 0.31, 2, 15, '#4f6c79')
    for u in (-0.17, 0.0, 0.17):
        c.face_line('L', 0.34, u, u, 2, 15, '#d6d0c2', 1.0)
        c.face_line('R', 0.34, u, u, 2, 15, '#d6d0c2', 1.0)
    c.awning('L', 0.34, -0.33, 0.31, 18, PAL['awning_green'])
    c.awning('R', 0.34, -0.33, 0.31, 18, PAL['awning_green'])
    c.face_quad('L', 0.34, -0.3, 0.1, 20, 24, '#3d4a50')            # blank sign band
    c.windows('L', 0.34, -0.36, 0.34, 24, 40, 16, 4, '#4f6875', 0.5, 0.6, sill=PAL['trim'])
    c.windows('R', 0.34, -0.36, 0.34, 24, 40, 16, 4, '#4f6875', 0.5, 0.6, sill=PAL['trim'])
    c.box(-0.37, -0.37, 0.35, 0.35, 40, 44, shade(col, 0.78))
    c.flat_roof(-0.36, -0.36, 0.34, 0.34, 44, PAL['roof_dark'])
    _rooftop_units(c, 44, [(-0.15, -0.15, 0.05, 6)])
    c.tree(0.42, -0.2, 0.6, 'young', 71)
    c.tree(-0.2, 0.42, 0.6, 'young', 72)


def com_strip(c: Canvas) -> None:
    _lot(c, PAL['parking'])
    c.ground(-0.46, -0.46, 0.46, -0.06, PAL['sidewalk'])
    c.stalls(-0.42, 0.42, 0.06, 0.24, 6)
    c.shadow(-0.44, -0.44, 0.44, -0.12, 24)
    c.box(-0.44, -0.44, 0.44, -0.12, 0, 22, '#d9cfbd')
    c.face_quad('L', -0.12, -0.42, 0.42, 1, 13, '#4f6c79')
    for k, col in enumerate(('#6e8f7c', '#9b6a55', '#5f7b97', '#b39253')):
        u0 = -0.42 + k * 0.21
        c.face_line('L', -0.12, u0, u0, 1, 13, '#d6d0c2', 1.2)
        c.face_quad('L', -0.12, u0 + 0.03, u0 + 0.18, 17, 21, col)  # blank tenant panels
    c.windows('R', 0.44, -0.44, -0.12, 0, 22, 22, 1, '#4f6c79', 0.6, 0.5)
    c.box(-0.44, -0.12, 0.44, -0.05, 14, 16, '#e7e1d4', outline=0.2)
    for u in (-0.4, -0.13, 0.13, 0.4):
        c.line((u, -0.06, 0), (u, -0.06, 14), '#8f8a80', 1.0)
    c.flat_roof(-0.44, -0.44, 0.44, -0.12, 22, PAL['roof_membrane'])
    c.car(-0.28, 0.15, 1, '#3f5f86')
    c.car(0.0, 0.15, 3, '#c9c6bd', 'suv')
    c.car(0.28, 0.15, 1, '#913f3a')
    c.lamp(0.0, 0.38, 24)
    c.shrub(-0.4, 0.4, 0.7, 73)
    c.shrub(0.4, 0.4, 0.7, 74)


def com_small_office(c: Canvas) -> None:
    _lot(c, PAL['lawn'])
    c.surface(0.12, -0.46, 0.46, 0.46, PAL['parking'])
    c.stalls(0.14, 0.44, -0.3, 0.3, 5, 'y')
    c.shadow(-0.34, -0.28, 0.1, 0.28, 56)
    c.box(-0.34, -0.28, 0.1, 0.28, 0, 54, PAL['concrete_light'])
    c.ribbons('L', 0.28, -0.34, 0.1, 0, 54, 18, '#4f7286', 0.42)
    c.ribbons('R', 0.1, -0.28, 0.28, 0, 54, 18, '#4f7286', 0.42)
    c.box(-0.1, 0.28, 0.02, 0.36, 0, 16, '#6c8fa1')                 # glass entry
    c.flat_roof(-0.1, 0.28, 0.02, 0.36, 16)
    c.box(-0.35, -0.29, 0.11, 0.29, 54, 57, '#9da19f')
    c.flat_roof(-0.34, -0.28, 0.1, 0.28, 57)
    _rooftop_units(c, 57, [(-0.14, -0.06, 0.05, 6)])
    c.car(0.3, -0.18, 0, '#c9c6bd')
    c.car(0.3, 0.06, 2, '#506d4f', 'suv')
    c.tree(-0.38, 0.4, 0.7, 'round', 81)


def com_urban_block(c: Canvas) -> None:
    _lot(c, PAL['sidewalk'])
    col = '#9c6b55'
    c.shadow(-0.42, -0.42, 0.42, 0.42, 96)
    c.box(-0.42, -0.42, 0.42, 0.42, 0, 94, col)
    for face in ('L', 'R'):
        c.face_quad(face, 0.42, -0.4, 0.4, 2, 15, '#4f6c79')
        for u in (-0.2, 0.0, 0.2):
            c.face_line(face, 0.42, u, u, 2, 15, '#ded7c9', 1.2)
        c.face_quad(face, 0.42, -0.42, 0.42, 15, 19, PAL['stone'])
        c.windows(face, 0.42, -0.42, 0.42, 19, 90, 17.5, 6, '#4b6270', 0.48, 0.62, sill=PAL['stone'])
    c.awning('L', 0.42, -0.38, -0.06, 15, PAL['awning_red'], 0.05, 4)
    c.awning('R', 0.42, 0.06, 0.38, 15, PAL['awning_blue'], 0.05, 4)
    c.box(-0.43, -0.43, 0.43, 0.43, 90, 95, PAL['stone'])
    c.flat_roof(-0.42, -0.42, 0.42, 0.42, 95, PAL['roof_dark'])
    _rooftop_units(c, 95, [(-0.2, -0.2, 0.06, 7), (0.1, -0.25, 0.045, 5), (-0.25, 0.12, 0.045, 5)])


def com_mid_office(c: Canvas) -> None:
    _lot(c, PAL['paving'])
    c.shadow(-0.36, -0.36, 0.36, 0.36, 104)
    c.box(-0.36, -0.36, 0.36, 0.36, 0, 100, PAL['glass_blue'])
    c.curtain('L', 0.36, -0.36, 0.36, 0, 100, PAL['glass_blue'], 12.5, 8, '#3c5566')
    c.curtain('R', 0.36, -0.36, 0.36, 0, 100, PAL['glass_blue'], 12.5, 8, '#3c5566')
    c.face_quad('L', 0.36, -0.36, 0.36, 0, 11, '#2f4250', 0.6)
    c.box(-0.3, -0.3, 0.3, 0.3, 100, 108, '#93a1a8')
    c.flat_roof(-0.3, -0.3, 0.3, 0.3, 108)
    _rooftop_units(c, 108, [(-0.1, -0.1, 0.07, 8)])
    c.tree(0.42, -0.2, 0.6, 'young', 91)
    c.tree(-0.2, 0.42, 0.6, 'young', 92)
    c.tree(0.42, 0.2, 0.6, 'young', 93)


def com_mid_hotel(c: Canvas) -> None:
    _lot(c, PAL['paving'])
    c.shadow(-0.4, -0.3, 0.4, 0.12, 98)
    col = '#d7c9b0'
    c.box(-0.4, -0.3, 0.4, 0.12, 0, 96, col)
    for face, plane, a, b in (('L', 0.12, -0.4, 0.4), ('R', 0.4, -0.3, 0.12)):
        c.windows(face, plane, a, b, 14, 90, 12.6, 8 if face == 'L' else 4, '#4d6573', 0.45, 0.6)
        bays = 8 if face == 'L' else 4
        for k in range(bays + 1):
            u = a + (b - a) * k / bays
            c.face_quad(face, plane, u - 0.006, u + 0.006, 12, 90, '#efe7d6', 0.9)
    c.face_quad('L', 0.12, -0.38, 0.38, 1, 12, '#4f6c79')
    c.box(-0.41, -0.31, 0.41, 0.13, 90, 96, '#8f5d48')               # warm crown band
    c.flat_roof(-0.4, -0.3, 0.4, 0.12, 96)
    c.box(-0.16, 0.12, 0.16, 0.3, 13, 15, '#e9e3d6', outline=0.25)   # porte-cochere
    for u in (-0.14, 0.14):
        c.line((u, 0.29, 0), (u, 0.29, 13), '#b9b2a4', 1.3)
    c.car(0.0, 0.36, 0, '#2f3437')
    c.tree(-0.36, 0.36, 0.75, 'round', 101)
    c.tree(0.36, 0.36, 0.75, 'round', 102)


def com_high_office(c: Canvas) -> None:
    _lot(c, PAL['paving'])
    c.shadow(-0.3, -0.3, 0.3, 0.3, 140)
    g = '#5d8bab'
    c.box(-0.3, -0.3, 0.3, 0.3, 0, 116, g)
    c.curtain('L', 0.3, -0.3, 0.3, 0, 116, g, 9, 6)
    c.curtain('R', 0.3, -0.3, 0.3, 0, 116, g, 9, 6)
    c.face_quad('L', 0.3, -0.3, 0.3, 0, 9, '#33495a', 0.65)
    c.box(-0.24, -0.24, 0.24, 0.24, 116, 128, g)
    c.curtain('L', 0.24, -0.24, 0.24, 116, 128, g, 9, 5)
    c.curtain('R', 0.24, -0.24, 0.24, 116, 128, g, 9, 5)
    c.flat_roof(-0.24, -0.24, 0.24, 0.24, 128, '#a9b0b2')
    c.line((0.0, 0.0, 128), (0.0, 0.0, 150), '#7d8487', 1.4)
    c.box(-0.1, -0.1, 0.06, 0.06, 128, 133, '#a7aba9')


def com_high_hotel(c: Canvas) -> None:
    _lot(c, PAL['paving'])
    c.shadow(-0.42, -0.42, 0.42, 0.42, 126)
    c.box(-0.42, -0.42, 0.42, 0.42, 0, 22, PAL['stone'])
    c.face_quad('L', 0.42, -0.4, 0.4, 2, 14, '#4b6573')
    c.face_quad('R', 0.42, -0.4, 0.4, 2, 14, '#4b6573')
    c.awning('L', 0.42, -0.12, 0.12, 15, '#3f4a50', 0.08, 2, False)
    c.flat_roof(-0.42, -0.42, 0.42, 0.42, 22, '#9aa39b')
    tx0, ty0, tx1, ty1 = -0.28, -0.24, 0.22, 0.24
    c.box(tx0, ty0, tx1, ty1, 22, 124, '#e1d5c0')
    for face, plane, a, b, n in (('L', ty1, tx0, tx1, 6), ('R', tx1, ty0, ty1, 6)):
        bay = (b - a) / n
        for k in range(n):
            u0 = a + bay * k + 0.012
            c.face_quad(face, plane, u0, u0 + bay - 0.024, 24, 120, '#3e5563')
        for k in range(1, 8):
            c.face_line(face, plane, a, b, 22 + k * 12.5, 22 + k * 12.5, '#c8b99f', 1.0)
    c.box(tx0 - 0.01, ty0 - 0.01, tx1 + 0.01, ty1 + 0.01, 120, 126, '#b3895d')
    c.flat_roof(tx0, ty0, tx1, ty1, 126)
    c.box(-0.12, -0.1, 0.06, 0.08, 126, 132, '#c8beac')
    c.tree(0.32, 0.32, 0.55, 'young', 111, 22)


def com_high_corporate(c: Canvas) -> None:
    _lot(c, '#bfb8ab')
    c.shadow(-0.34, -0.34, 0.34, 0.34, 150)
    g = '#3f5a6c'
    c.box(-0.34, -0.34, 0.34, 0.34, 0, 70, g)
    c.curtain('L', 0.34, -0.34, 0.34, 0, 70, g, 10, 7, '#26343e')
    c.curtain('R', 0.34, -0.34, 0.34, 0, 70, g, 10, 7, '#26343e')
    c.flat_roof(-0.34, -0.34, 0.34, 0.34, 70, '#8c9496', 0.0)
    c.box(-0.27, -0.27, 0.27, 0.27, 70, 108, g)
    c.curtain('L', 0.27, -0.27, 0.27, 70, 108, g, 10, 6, '#26343e')
    c.curtain('R', 0.27, -0.27, 0.27, 70, 108, g, 10, 6, '#26343e')
    c.flat_roof(-0.27, -0.27, 0.27, 0.27, 108, '#8c9496', 0.0)
    c.box(-0.18, -0.18, 0.18, 0.18, 108, 128, g)
    c.curtain('L', 0.18, -0.18, 0.18, 108, 128, g, 10, 4, '#26343e')
    c.curtain('R', 0.18, -0.18, 0.18, 108, 128, g, 10, 4, '#26343e')
    c.box(-0.19, -0.19, 0.19, 0.19, 128, 131, '#c9a85a')
    c.flat_roof(-0.18, -0.18, 0.18, 0.18, 131, '#7b8285')
    c.line((0.0, 0.0, 131), (0.0, 0.0, 156), '#b8bcbd', 1.6)


def _corrugate(c: Canvas, face: str, plane: float, u0: float, u1: float, z0: float, z1: float, col: str, n: int) -> None:
    for k in range(1, n):
        u = u0 + (u1 - u0) * k / n
        c.face_line(face, plane, u, u, z0, z1, shade(col, 0.82 if face == 'L' else 0.62), 0.5, 0.7)


def ind_workshop(c: Canvas) -> None:
    _lot(c, PAL['gravel'])
    c.shadow(-0.32, -0.26, 0.2, 0.1, 34)
    col = PAL['metal_blue']
    c.box(-0.32, -0.26, 0.2, 0.1, 0, 22, col)
    _corrugate(c, 'L', 0.1, -0.32, 0.2, 0, 22, col, 14)
    _corrugate(c, 'R', 0.2, -0.26, 0.1, 0, 22, col, 9)
    c.face_quad('L', 0.1, -0.12, 0.04, 0, 15, '#c8c9c3')
    for k in range(1, 6):
        c.face_line('L', 0.1, -0.12, 0.04, k * 2.6, k * 2.6, '#9fa29d', 0.6)
    c.door('L', 0.1, 0.12, 0.04, 11, '#d6a83c')
    c.gable_x(-0.32, -0.26, 0.2, 0.1, 22, 10, '#8e9a9e', col)
    for (x, y) in ((0.28, -0.3), (0.34, -0.18), (0.28, -0.06)):
        c.box(x - 0.04, y - 0.04, x + 0.04, y + 0.04, 0, 5, '#9b7a55')
    c.car(0.22, 0.3, 0, '#d5d3cc', 'suv')
    c.fence([(-0.46, 0.46), (-0.46, -0.46), (0.46, -0.46), (0.46, 0.46)], 6, '#7d8588')


def ind_repair(c: Canvas) -> None:
    _lot(c, PAL['parking'])
    c.shadow(-0.38, -0.32, 0.22, 0.08, 28)
    col = '#cbc3b2'
    c.box(-0.38, -0.32, 0.22, 0.08, 0, 24, col)
    for u in (-0.26, -0.06):
        c.face_quad('L', 0.08, u - 0.08, u + 0.08, 0, 15, '#7b8487')
        for k in range(1, 6):
            c.face_line('L', 0.08, u - 0.08, u + 0.08, k * 2.6, k * 2.6, '#626a6d', 0.6)
    c.face_quad('L', 0.08, -0.36, 0.2, 17, 21, '#4f7a8c')            # fascia stripe
    c.flat_roof(-0.38, -0.32, 0.22, 0.08, 24)
    c.box(0.22, -0.2, 0.36, 0.08, 0, 18, '#6f93a5')                  # glass office
    c.flat_roof(0.22, -0.2, 0.36, 0.08, 18)
    c.car(-0.26, 0.22, 1, '#7d3a35')
    c.car(0.02, 0.3, 0, '#d5d3cc')
    c.line((0.34, 0.34, 0), (0.34, 0.34, 26), '#5a6164', 1.4)        # blank pylon sign
    c.box(0.31, 0.32, 0.37, 0.36, 18, 30, '#4f7a8c')


def ind_warehouse(c: Canvas) -> None:
    _lot(c, PAL['parking'])
    c.surface(-0.46, 0.24, 0.46, 0.46, '#6b7174')
    c.shadow(-0.42, -0.38, 0.38, 0.2, 32)
    col = '#c9c4b8'
    c.box(-0.42, -0.38, 0.38, 0.2, 0, 30, col)
    for k in range(1, 8):
        u = -0.42 + 0.8 * k / 8
        c.face_line('L', 0.2, u, u, 0, 30, '#a9a397', 0.7)
    for k in range(1, 6):
        u = -0.38 + 0.58 * k / 6
        c.face_line('R', 0.38, u, u, 0, 30, '#8b867c', 0.7)
    for u in (-0.26, -0.06, 0.14):
        c.face_quad('L', 0.2, u - 0.06, u + 0.06, 0, 14, '#59626a')
        c.box(u - 0.07, 0.2, u - 0.05, 0.23, 2, 6, '#2c3134', outline=0)
        c.box(u + 0.05, 0.2, u + 0.07, 0.23, 2, 6, '#2c3134', outline=0)
    c.face_quad('L', 0.2, -0.42, 0.38, 26, 30, '#7d93a0')
    c.flat_roof(-0.42, -0.38, 0.38, 0.2, 30)
    c.car(0.3, 0.36, 2, '#d5d3cc', 'box_truck')


def ind_distribution(c: Canvas) -> None:
    _lot(c, '#666c70')
    c.shadow(-0.44, -0.44, 0.44, 0.06, 40)
    col = '#d3d0c6'
    c.box(-0.44, -0.44, 0.44, 0.06, 0, 38, col)
    for k in range(7):
        u = -0.4 + k * 0.12
        c.face_quad('L', 0.06, u, u + 0.07, 0, 13, '#5a636b')
    c.face_quad('L', 0.06, -0.44, 0.44, 32, 36, '#5d8a6e')
    c.face_quad('R', 0.44, -0.44, 0.06, 32, 36, '#5d8a6e')
    c.flat_roof(-0.44, -0.44, 0.44, 0.06, 38)
    for (x, y) in ((-0.3, -0.3), (0.0, -0.3), (0.3, -0.3), (-0.15, -0.12), (0.15, -0.12)):
        c.ground(x - 0.05, y - 0.03, x + 0.05, y + 0.03, '#bcd2dc', 38)
    for k, u in enumerate((-0.365, -0.125, 0.115, 0.355)):
        c.box(u - 0.045, 0.08, u + 0.045, 0.4, 3, 18, '#e5e2da' if k % 2 == 0 else '#c9d3d8')
        c.box(u - 0.04, 0.36, u + 0.04, 0.43, 0, 3, '#2c3134', outline=0)


def ind_logistics(c: Canvas) -> None:
    _lot(c, '#6b7174')
    col = PAL['metal_blue']
    c.shadow(-0.42, -0.42, 0.18, 0.3, 46)
    c.box(-0.42, -0.42, 0.18, 0.3, 0, 44, col)
    _corrugate(c, 'L', 0.3, -0.42, 0.18, 0, 44, col, 18)
    _corrugate(c, 'R', 0.18, -0.42, 0.3, 0, 44, col, 20)
    c.face_quad('L', 0.3, -0.42, 0.18, 30, 34, '#d9a13d')
    c.face_quad('R', 0.18, -0.42, 0.3, 30, 34, '#d9a13d')
    for u in (-0.3, -0.12):
        c.face_quad('L', 0.3, u - 0.06, u + 0.06, 0, 16, '#4d555b')
    c.flat_roof(-0.42, -0.42, 0.18, 0.3, 44)
    c.box(0.18, 0.06, 0.36, 0.3, 0, 30, '#6f93a5')
    c.ribbons('L', 0.3, 0.18, 0.36, 0, 30, 15, '#3f5868', 0.5, 0.01)
    c.ribbons('R', 0.36, 0.06, 0.3, 0, 30, 15, '#3f5868', 0.5, 0.01)
    c.flat_roof(0.18, 0.06, 0.36, 0.3, 30)
    colours = ['#a5553f', '#4f7290', '#5f8a5e', '#c19a46', '#7f5f8c']
    stacks = [(0.3, -0.36, 2), (0.3, -0.22, 3), (0.3, -0.08, 1)]
    for i, (x, y, n) in enumerate(stacks):
        for lvl in range(n):
            col2 = colours[(i * 2 + lvl) % len(colours)]
            c.box(x - 0.12, y - 0.05, x + 0.12, y + 0.05, lvl * 9, lvl * 9 + 9, col2, outline=0.35)


def ind_factory(c: Canvas) -> None:
    _lot(c, PAL['gravel'])
    col = PAL['brick']
    c.cylinder(-0.32, -0.34, 0.06, 0, 112, '#8f5444', bands=[(96, 102, '#d9d3c6')])
    c.shadow(-0.4, -0.26, 0.32, 0.28, 40)
    c.box(-0.4, -0.26, 0.32, 0.28, 0, 30, col)
    c.windows('L', 0.28, -0.4, 0.32, 0, 30, 30, 6, '#4b6270', 0.55, 0.55)
    c.windows('R', 0.32, -0.26, 0.28, 0, 30, 30, 4, '#4b6270', 0.55, 0.55)
    # sawtooth roof: teeth ridges run along x, glazing faces -y (north light)
    teeth = 4
    depth = 0.54 / teeth
    for k in range(teeth):
        y0 = -0.26 + k * depth
        y1 = y0 + depth
        c.poly([(-0.4, y0, 30), (0.32, y0, 30), (0.32, y0, 42), (-0.4, y0, 42)], '#7891a0')
        c.poly([(0.32, y0, 30), (0.32, y1, 30), (0.32, y0, 42)], shade(col, SHADE))
        c.poly([(-0.4, y0, 42), (0.32, y0, 42), (0.32, y1, 30), (-0.4, y1, 30)], '#8a8f8f', None, OUTLINE, 0.6, ' stroke-opacity=".25"')
    c.box(0.18, 0.28, 0.42, 0.44, 0, 18, PAL['concrete_light'])
    c.ribbons('L', 0.44, 0.18, 0.42, 0, 18, 18, '#4b6270', 0.45, 0.02)
    c.flat_roof(0.18, 0.28, 0.42, 0.44, 18)


def ind_plant(c: Canvas) -> None:
    _lot(c, '#8f8c84')
    c.cylinder(-0.3, -0.34, 0.055, 0, 128, '#c7c3b9', bands=[(104, 112, '#b5473c'), (118, 126, '#b5473c')])
    c.cylinder(-0.14, -0.36, 0.055, 0, 120, '#c7c3b9', bands=[(100, 108, '#b5473c')])
    c.shadow(-0.42, -0.24, 0.16, 0.36, 60)
    col = '#b8b5ab'
    c.box(-0.42, -0.24, 0.16, 0.36, 0, 58, col)
    c.windows('L', 0.36, -0.42, 0.16, 30, 58, 28, 5, '#4b6270', 0.6, 0.45)
    c.face_quad('L', 0.36, -0.1, 0.06, 0, 20, '#5e676c')
    c.windows('R', 0.16, -0.24, 0.36, 30, 58, 28, 5, '#4b6270', 0.6, 0.45)
    c.flat_roof(-0.42, -0.24, 0.16, 0.36, 58)
    _rooftop_units(c, 58, [(-0.2, 0.0, 0.07, 10), (0.0, 0.14, 0.05, 7)])
    for (x, y) in ((0.3, -0.3), (0.3, -0.06)):
        c.cylinder(x, y, 0.1, 0, 40, '#d8d8d2', '#c5c5be')
    c.line((0.16, 0.1, 30), (0.3, 0.1, 30), '#8a7a5c', 3)
    c.line((0.3, 0.1, 30), (0.3, -0.06, 30), '#8a7a5c', 3)
    c.box(0.22, 0.22, 0.42, 0.42, 0, 12, '#6f7c80')
    for k in range(3):
        c.line((0.24 + k * 0.08, 0.42, 12), (0.24 + k * 0.08, 0.42, 22), '#4e575b', 1.0)


def ind_processing(c: Canvas) -> None:
    _lot(c, '#8f8c84')
    c.box(-0.42, -0.42, -0.2, -0.22, 0, 120, '#b9b3a4')                 # elevator head house
    c.windows('L', -0.22, -0.42, -0.2, 10, 116, 16, 1, '#4b6270', 0.4, 0.4)
    c.flat_roof(-0.42, -0.42, -0.2, -0.22, 120)
    for (x, y) in ((-0.08, -0.3), (0.14, -0.3), (-0.08, -0.08), (0.14, -0.08), (0.36, -0.3), (0.36, -0.08)):
        if x > 0.3 and y > -0.1:
            continue
        c.cylinder(x, y, 0.1, 0, 92, '#d2cdc0', '#c2bcae')
    c.poly([(-0.2, -0.32, 112), (0.36, -0.32, 96), (0.36, -0.28, 96), (-0.2, -0.28, 112)], '#7a6d58')
    c.shadow(-0.4, 0.06, 0.4, 0.4, 30)
    c.box(-0.4, 0.06, 0.24, 0.4, 0, 26, '#a6a99f')
    c.gable_x(-0.4, 0.06, 0.24, 0.4, 26, 10, '#8d9193', '#a6a99f')
    c.face_quad('L', 0.4, -0.2, -0.04, 0, 16, '#5e676c')
    c.car(0.36, 0.26, 3, '#4f7a5c', 'freight_truck')


def ind_manufacturing(c: Canvas) -> None:
    _lot(c, '#7c7b76')
    col = '#9fa8a8'
    c.cylinder(0.3, -0.38, 0.05, 0, 128, '#9b958a', bands=[(116, 124, '#2f3538')])
    c.shadow(-0.44, -0.36, 0.26, 0.3, 80)
    c.box(-0.44, -0.36, 0.26, 0.3, 0, 76, col)
    _corrugate(c, 'L', 0.3, -0.44, 0.26, 0, 76, col, 20)
    _corrugate(c, 'R', 0.26, -0.36, 0.3, 0, 76, col, 18)
    c.face_quad('L', 0.3, -0.44, 0.26, 56, 64, '#7fa5b6')               # clerestory band
    c.face_quad('R', 0.26, -0.36, 0.3, 56, 64, '#7fa5b6')
    for u in (-0.3, -0.08):
        c.face_quad('L', 0.3, u - 0.07, u + 0.07, 0, 28, '#535b60')
    c.gable_x(-0.44, -0.36, 0.26, 0.3, 76, 16, '#7b8487', col)
    c.box(-0.2, -0.04, 0.0, 0.04, 92, 102, '#b7bbb8')                  # roof ventilator
    c.box(0.26, 0.04, 0.44, 0.3, 0, 28, '#c9c4b5')
    c.windows('L', 0.3, 0.26, 0.44, 0, 28, 14, 2, '#4b6270', 0.6, 0.5)
    c.flat_roof(0.26, 0.04, 0.44, 0.3, 28)
    c.line((0.26, -0.2, 50), (0.4, -0.2, 50), '#7d6f55', 3)
    c.line((0.4, -0.2, 50), (0.4, -0.2, 0), '#7d6f55', 3)
    c.car(0.0, 0.4, 0, '#d1a03e', 'box_truck')


def _dress(key: str, c: Canvas) -> None:
    """Small street furniture along the two front (viewer-facing) lot edges."""
    if key.startswith('res_low'):
        c.mailbox(0.42, 0.42 if key.endswith('02') else 0.3)
        c.ac_unit(0.3, -0.24) if key.endswith('01') else c.ac_unit(-0.42, -0.1)
        if key.endswith('01'):
            c.hedge(-0.45, 0.42, -0.1, 0.46)
    elif key.startswith('res_mid'):
        c.hydrant(0.44, 0.0)
        c.bike_rack(-0.1, 0.42)
        c.dumpster(0.4, -0.4, '#3f5f7f')
    elif key.startswith('res_high'):
        c.bench(-0.05, 0.44)
        c.planter(0.44, -0.05)
        c.bike_rack(0.2, 0.42)
    elif key.startswith('com'):
        c.hydrant(0.45, 0.32)
        if key.startswith('com_low_strip'):
            c.bollards(-0.42, -0.04, 0.42, -0.04, 8)
            c.dumpster(-0.42, 0.42, '#4f6f8f')
        else:
            c.bench(0.0, 0.45)
            c.planter(0.45, -0.3)
            c.planter(-0.3, 0.45)
            c.lamp(0.45, 0.45, 22)
    elif key.startswith('ind'):
        c.dumpster(-0.4, 0.42, '#7a4a3c')
        c.barrels(0.4, -0.44, 3)
        c.pallets(0.44, 0.2, 2)
        c.bollards(0.46, 0.32, 0.46, 0.44, 3)


BUILDING_DRAWERS: dict[str, Callable[[Canvas], None]] = {
    'res_low_detached_01': res_detached_01, 'res_low_detached_02': res_detached_02, 'res_low_detached_03': res_detached_03,
    'res_mid_rowhouse_01': res_rowhouse, 'res_mid_walkup_01': res_walkup, 'res_mid_courtyard_01': res_courtyard,
    'res_high_slab_01': res_slab, 'res_high_podium_01': res_podium, 'res_high_tower_01': res_tower,
    'com_low_corner_01': com_corner, 'com_low_strip_01': com_strip, 'com_low_office_01': com_small_office,
    'com_mid_block_01': com_urban_block, 'com_mid_office_01': com_mid_office, 'com_mid_hotel_01': com_mid_hotel,
    'com_high_office_01': com_high_office, 'com_high_hotel_01': com_high_hotel, 'com_high_corporate_01': com_high_corporate,
    'ind_low_workshop_01': ind_workshop, 'ind_low_repair_01': ind_repair, 'ind_low_warehouse_01': ind_warehouse,
    'ind_mid_distribution_01': ind_distribution, 'ind_mid_logistics_01': ind_logistics, 'ind_mid_factory_01': ind_factory,
    'ind_high_plant_01': ind_plant, 'ind_high_processing_01': ind_processing, 'ind_high_manufacturing_01': ind_manufacturing,
}

# Building-like sprites share a 128x192 cell with the footprint diamond centred on (64, 160).
STRUCTURE_ANCHOR = (64, 160)


def _sprite_group(sh: Sheet, slot: int, draw: Callable[[Canvas], None]) -> None:
    x, y = slot_origin(sh.name, slot)
    sh.body.append(sh.slot(x, y, 128, 192))
    draw(Canvas(sh, x + STRUCTURE_ANCHOR[0], y + STRUCTURE_ANCHOR[1]))
    sh.body.append('</g>')


# Each recipe changes the massing, roof or facade rhythm in addition to materials.
# All dimensions stay within the existing one-cell lots and height tiers.
ARCHITECTURAL_PALETTES = (
    ('#c78e73', '#6b5350', '#668293', '#eee1cd'),
    ('#c7c5ad', '#596a62', '#66888d', '#f2e5ca'),
    ('#b9afa1', '#4e6370', '#5686a0', '#b5d1cf'),
    ('#a88067', '#704b42', '#485f6f', '#ecc298'),
    ('#d3c7b7', '#756455', '#547987', '#8f5146'),
    ('#8d9ba0', '#626870', '#608698', '#cee0e6'),
    ('#d8ba88', '#706a57', '#637b84', '#8a694b'),
    ('#b9a2a0', '#575364', '#68809b', '#e1c2b2'),
    ('#92a796', '#576c68', '#65898b', '#dcd3ae'),
)


def _front_entry(c: Canvas, x: float, y: float, width: float, height: float,
                 color: str, canopy: bool) -> None:
    c.face_quad('L', y, x - width / 2, x + width / 2, 1, height, color)
    c.ground(x - width * .55, y, x + width * .55, min(.47, y + .09), '#b5ac9b')
    if canopy:
        c.awning('L', y, x - width * .72, x + width * .72, height + 4, color, depth=.075)


def _new_home(c: Canvas, intensity: str, family: int, style: int, walls: str,
              roof: str, glass: str, trim: str) -> None:
    c.surface(-.47, -.47, .47, .47, '#8b9e72' if intensity == 'low' else PAL['paving'])
    if intensity == 'low':
        # Cottage, long ranch and two-storey streetfront families, with
        # alternating cross-gables, courtyard wings and covered porches.
        x0, y0 = -.28 - .045 * family, -.35 + .035 * (style % 3)
        x1, y1 = .22 + .025 * (style % 3), .18 + .05 * (family == 1)
        h = 24 + 8 * family + 3 * (style % 3)
        c.shadow(x0, y0, x1, y1, h)
        c.box(x0, y0, x1, y1, 0, h, walls, material='siding' if style % 3 else 'brick')
        c.windows('L', y1, x0, x1, 4, h, min(h - 4, 17), 3 + (family == 1), glass, .50, .56)
        c.windows('R', x1, y0, y1, 5, h, 18, 2, glass)
        pitch = (13, 24, 8)[style % 3] + family
        if style in (3, 7):
            c.hip(x0, y0, x1, y1, h, pitch, roof)
        else:
            (c.gable_x if style % 2 else c.gable_y)(x0, y0, x1, y1, h, pitch, roof, walls)
        if style in (1, 4, 7):
            c.box(x0 + .04, y0 + .06, x0 + .10, y0 + .12, h + pitch * .43, h + pitch + 5, trim, material='brick')
        if style in (2, 5, 8):
            c.box(-.21, y1, .09, y1 + .14, 0, h * .63, trim, material='siding')
            c.gable_y(-.21, y1, .09, y1 + .14, h * .63, 8, roof, trim, eave=.012)
            _front_entry(c, -.075, y1 + .14, .13, 13, glass, False)
        else:
            _front_entry(c, 0, y1, .105, 15, glass, True)
        if style & 1:
            c.tree(-.36, .36, .71 + family * .06, 'young', style * 7 + family)
            c.hedge(.39, .15, .44, .44)
        else:
            c.mailbox(.38, .38)
            c.shrub(.36, .25, .92, style, '#e7c483')
        return

    # Setback towers, rowhouse terraces and garden apartments share the lot,
    # with different slab widths, window bays and placement of balconies.
    x0, y0, x1, y1 = -.42, -.37, .40, .31
    podium = 18 + 4 * family
    h = (53 if intensity == 'medium' else 91) + 8 * family + 5 * (style % 4)
    c.shadow(x0, y0, x1, y1, h)
    c.box(x0, y0, x1, y1, 0, podium, shade(walls, .87), material='brick')
    _front_entry(c, 0, y1, .16 + .03 * family, 16, glass, True)
    inset = (.055, .11, .145)[(family + style) % 3]
    x0, y0, x1, y1 = x0 + inset, y0 + .05, x1 - inset, y1 - (.06 if style % 2 else .12)
    if intensity == 'high' and style in (3, 6, 9):
        # Three podium-and-point-tower designs with a planted setback.
        c.flat_roof(x0, y0, x1, y1, podium, '#7b916b')
        x0, y0, x1, y1 = x0 + .075, y0 + .025, x1 - .13 + family * .035, y1 - .08
        c.planter(.35, .35)
    step = h - 17 if intensity == 'high' and style in (2, 5, 8) else h
    c.box(x0, y0, x1, y1, podium, step, walls, material='brick' if style % 2 else 'panel')
    bays = 3 + family + style % 2
    c.windows('L', y1, x0, x1, podium, step, 14, bays, glass, .62, .58)
    c.windows('R', x1, y0, y1, podium, step, 14, 3 + style % 3, glass)
    if style in (1, 4, 7):
        for z in range(podium + 6, h - 5, 14):
            c.box(x0 + .035, y1, x1 - .035, y1 + .065, z, z + 1.9, trim, outline=.12)
            c.line((x0 + .035, y1 + .065, z + 5), (x1 - .035, y1 + .065, z + 5), '#788d95', .8)
    if step < h:
        c.flat_roof(x0, y0, x1, y1, step, '#758c6a')
        c.box(x0 + .04, y0 + .03, x1 - .10, y1 - .11, step, h, trim, material='panel')
        c.windows('L', y1 - .11, x0 + .04, x1 - .10, step, h, 15, max(2, bays - 2), glass)
    elif style in (3, 6, 9) and intensity == 'medium':
        c.gable_x(x0, y0, x1, y1, h, 13, roof, walls)
    else:
        c.flat_roof(x0, y0, x1, y1, h, roof)
        if style % 2:
            c.box(x0 + .06, y0 + .05, x0 + .19, y0 + .19, h, h + 6, trim, material='panel')
    c.planter(.39, .34)


def _new_commercial(c: Canvas, intensity: str, family: int, style: int,
                    walls: str, roof: str, glass: str, trim: str) -> None:
    c.surface(-.47, -.47, .47, .47, PAL['paving'])
    x0, y0, x1, y1 = -.42, -.40, .38, .28 + .04 * (style % 3)
    podium = 19 + family * 5 + style % 3 * 3
    h = {'low': podium, 'medium': 57 + family * 10, 'high': 91 + family * 12}[intensity]
    h += 0 if intensity == 'low' else style % 4 * 4
    c.shadow(x0, y0, x1, y1, h)
    c.box(x0, y0, x1, y1, 0, podium, shade(walls, .91), material='stone')
    c.windows('L', y1, x0, x1, 2, podium - 3, podium - 5, 3 + family, glass, .78, .65)
    c.face_quad('L', y1, x0 + .04, x1 - .04, podium - 6, podium - 2, trim)
    c.awning('L', y1, x0 + .04, x1 - .04, podium - 8, roof, depth=.065)
    if intensity == 'low':
        # Deep retail strip, corner café and small office share distinct
        # frontage depths and either a parapet, pitched roof or monitor.
        if style in (1, 5, 8):
            c.gable_x(x0, y0, x1, y1, podium, 7 + family * 3, roof, walls)
        else:
            c.flat_roof(x0, y0, x1, y1, podium, roof)
            c.box(x0 + .1, y0 + .07, x0 + .31, y0 + .16, podium, podium + 4, trim)
    elif intensity == 'high' and style in (1, 7):
        # Rounded curtain-wall towers frame a rooftop terrace.
        c.flat_roof(x0, y0, x1, y1, podium, '#899876')
        radius = .18 + .018 * family
        tower_x = .035 if style == 1 else -.065
        c.cylinder(tower_x, -.06, radius, podium, h, shade(glass, 1.05), top=trim,
                   bands=[(z, z + 2.3, shade(glass, .63)) for z in range(5, h - podium - 3, 8)])
        c.cylinder(tower_x, -.06, radius * .71, h, h + 5, walls, top=roof)
    else:
        inset = (.018, .082, .128)[(style + family) % 3]
        x0, y0, x1, y1 = x0 + inset, y0 + .04, x1 - inset, y1 - .065
        step = h - (19 if intensity == 'high' and style in (2, 5, 8) else 0)
        c.box(x0, y0, x1, y1, podium, step, walls, material='panel')
        c.windows('L', y1, x0, x1, podium, step, 12, 4 + style % 3, glass, .80, .72)
        c.windows('R', x1, y0, y1, podium, step, 12, 3 + family, glass, .72, .68)
        c.flat_roof(x0, y0, x1, y1, step, roof)
        if step < h:
            c.box(x0 + .065, y0 + .06, x1 - .09, y1 - .13, step, h, shade(walls, 1.10))
            c.windows('L', y1 - .13, x0 + .065, x1 - .09, step, h, 17, 4, glass, .8, .6)
        elif style in (4, 7, 9):
            c.box(x0 + .055, y0 + .045, x0 + .22, y0 + .13, h, h + 5, trim)
    c.lamp(.43, .38, 22)
    c.planter(-.31, .42)


def _new_industrial(c: Canvas, intensity: str, family: int, style: int,
                    walls: str, roof: str, glass: str, trim: str) -> None:
    c.surface(-.47, -.47, .47, .47, '#a3a095')
    x0, y0, x1, y1 = -.41, -.40, .34 - .025 * (style % 3), .19 + .04 * family
    h = {'low': 19, 'medium': 36, 'high': 60}[intensity] + family * 6 + style % 3 * 3
    c.shadow(x0, y0, x1, y1, h)
    c.box(x0, y0, x1, y1, 0, h, walls, material='panel')
    _corrugate(c, 'R', x1, y0, y1, 0, h, walls, 12 + style)
    pitch = 8 + style % 3 * 4
    if style in (1, 5, 9):
        c.gable_x(x0, y0, x1, y1, h, pitch, roof, walls)
    elif style in (2, 4, 8):
        middle = (x0 + x1) / 2
        for left, right in ((x0, middle), (middle, x1)):
            c.gable_y(left, y0, right, y1, h, pitch, roof, walls, eave=.012)
    else:
        c.flat_roof(x0, y0, x1, y1, h, roof)
        for k in range(2 + family):
            x = x0 + .08 + k * .13
            c.box(x, -.25, x + .08, -.13, h, h + 4, glass, top=shade(glass, 1.25))
    doors = 2 + family
    for k in range(doors):
        x = x0 + (x1 - x0) * (k + .55) / doors
        _front_entry(c, x, y1, .105, min(21, h - 2), '#4a5358', False)
        c.face_line('L', y1, x - .055, x + .055, 9, 9, '#a4abad', .9)
    if intensity == 'high' and style % 2:
        top = h + 22 + style % 3 * 4
        c.cylinder(.34, -.34, .055, 0, top, walls, bands=[(top - 7, top - 4, '#ab5549')])
        c.cylinder(.36, -.13, .08, 0, h * .70, trim)
    elif intensity == 'high' and style in (2, 6, 8):
        c.cylinder(.32, -.30, .065, 0, h * .87, trim, bands=[(9, 11, roof), (29, 31, roof)])
        c.cylinder(.36, -.09, .09, 0, h * .56, walls, top=roof)
        c.line((.32, -.30, h * .60), (.36, -.09, h * .56), '#717d7e', 2.3)
    elif intensity != 'low':
        c.box(.22, -.17, .43, .04, 0, 17 + style % 4 * 3, trim, material='panel')
    if style % 3 == 0:
        c.car(.03, .38, 0, trim, 'box_truck')
    else:
        c.pallets(-.31 + .12 * (style % 4), .39, 2 + family)


def _new_building(c: Canvas, zone: str, intensity: str, family: int, style: int) -> None:
    palette = ARCHITECTURAL_PALETTES[(style - 1 + family * 2) % len(ARCHITECTURAL_PALETTES)]
    drawer = {'residential': _new_home, 'commercial': _new_commercial, 'industrial': _new_industrial}[zone]
    drawer(c, intensity, family, style, *palette)


_BLENDER_BUILDING_NAMES = frozenset((
    'res_mid_courtyard_01', 'res_mid_rowhouse_01', 'com_low_corner_01',
    'com_low_strip_01', 'com_mid_block_01',
))


_FACADE_SLOTS = {
    'res_mid_walkup_01': {2: 'ochre_steps', 6: 'elm_court'},
    'com_low_corner_01': {2: 'corner_bakery', 6: 'green_grocer'},
    'ind_low_workshop_01': {2: 'machine_shop', 6: 'cooperage'},
}


@lru_cache(maxsize=2)
def _blender_building_frames(facades: bool = False) -> dict:
    source = Path(__file__).with_name('blender_facade_paths.json' if facades else 'blender_building_paths.json')
    payload = json.loads(source.read_text(encoding='utf-8'))
    frames = payload['frames']
    names = set(_FACADE_SLOTS) if facades else _BLENDER_BUILDING_NAMES
    if payload['format'] != 1 or payload['frame_anchor'] != [64, 160] or set(frames) != names:
        raise ValueError('Blender building projection does not match the structure atlas')
    span_re = re.compile(r'M(-?\d+),(-?\d+)h([1-9]\d*)v1h-([1-9]\d*)z')
    for key, variants in frames.items():
        if set(variants) != ({'2', '6'} if facades else {'3', '7'}):
            raise ValueError('Blender building projection has unexpected atlas variants')
        for style, image in variants.items():
            if facades and image['collection'] != _FACADE_SLOTS[key][int(style)]:
                raise ValueError('unexpected modular facade collection')
            left, top, right, bottom = image['bounds']
            if not all(type(n) is int for n in (left, top, right, bottom)) or not (-64 < left < right < 64 and -160 < top < bottom < 32):
                raise ValueError('Blender building projection leaves the structure slot')
            if not 1 <= len(image['layers']) <= 192:
                raise ValueError('Blender building projection has an invalid layer count')
            for paint, alpha, data in image['layers']:
                if not re.fullmatch(r'#[0-9a-f]{6}', paint) or type(alpha) is not int or not 1 <= alpha <= 8:
                    raise ValueError('Blender building projection has invalid paint')
                position = 0
                for span in span_re.finditer(data):
                    x, y, width, back = map(int, span.groups())
                    if span.start() != position or width != back or not (left <= x < x + width <= right and top <= y < bottom):
                        raise ValueError('Blender building span exceeds its pixel bounds')
                    position = span.end()
                if position == 0 or position != len(data):
                    raise ValueError('Blender building projection has an invalid span')
    return frames


def _draw_blender_building(c: Canvas, key: str, style: int, facades: bool = False) -> None:
    image = _blender_building_frames(facades)[key][str(style)]
    marker = f'data-modular-facade="{image["collection"]}"' if facades else f'data-blender-building="{key}"'
    c.sheet.body.append(f'<g {marker} transform="translate({_f(c.ox)},{_f(c.oy)})">')
    for paint, alpha, data in image['layers']:
        c.sheet.body.append(f'<path d="{data}" fill="{paint}" opacity="{_f(alpha / 8)}"/>')
    c.sheet.body.append('</g>')


def buildings() -> str:
    sh = Sheet('buildings')
    for style in range(STYLE_COUNT):
        for i, (key, zone, intensity) in enumerate(BUILDINGS):
            def draw(c: Canvas) -> None:
                if style in _FACADE_SLOTS.get(key, {}):
                    _draw_blender_building(c, key, style, facades=True)
                elif style in (3, 7) and key in _BLENDER_BUILDING_NAMES:
                    _draw_blender_building(c, key, style)
                elif style:
                    _new_building(c, zone, intensity, i % 3, style)
                else:
                    BUILDING_DRAWERS[key](c)
                    _dress(key, c)
            _sprite_group(sh, style * len(BUILDINGS) + i, draw)
    return sh.svg()


# ------------------------------------------------------------ construction --

@lru_cache(maxsize=1)
def _crane_art() -> dict:
    data = json.loads(Path(__file__).with_name('blender_cranes.json').read_text(encoding='utf8'))
    for height in ('102', '140'):
        if not data[height]:
            raise ValueError('Missing crane geometry')
        for color, width, *points in data[height]:
            if (not re.fullmatch(r'#[a-f0-9]{6}', color) or not 0 <= width <= 2
                    or len(points) != (2 if width else 4)
                    or not all(abs(x) + width / 2 < 64 and -159 <= y <= 31 for x, y in points)):
                raise ValueError('Invalid crane projection')
    return {'medium': data['102'], 'high': data['140']}


def _construction(c: Canvas, intensity: str, stage: str, style: int) -> None:
    height = {'low': 40, 'medium': 76, 'high': 124}[intensity]
    floor_h = {'low': 20, 'medium': 19, 'high': 15.5}[intensity]
    ext = {'low': 0.26, 'medium': 0.34, 'high': 0.3}[intensity] + (style % 3) * .018
    x0, y0, x1, y1 = -ext, -ext, ext, ext
    soil = PAL['dirt'] if style == 0 else mix(PAL['dirt'], '#80685b', style * .075)
    _lot(c, soil)
    rnd = random.Random(len(intensity) * 13 + len(stage) + style * 643)
    for _ in range(18):
        px, py = rnd.uniform(-0.44, 0.44), rnd.uniform(-0.44, 0.44)
        cx, cy = c.P(px, py)
        c.emit(f'<ellipse cx="{_f(cx)}" cy="{_f(cy)}" rx="{_f(rnd.uniform(2, 5))}" ry="{_f(rnd.uniform(1, 2.2))}" fill="#957a57" opacity=".6"/>')
    fence_back = [(-0.47, 0.47), (-0.47, -0.47), (0.47, -0.47)]
    fence_front = [(0.47, -0.47), (0.47, 0.47), (-0.47, 0.47)]
    c.fence(fence_back, 7, '#6f777a', 0.06)
    if stage == 'site':
        for (px, py, r) in ((-0.2, -0.2, 0.14), (0.18, -0.1, 0.1)):
            cx, cy = c.P(px, py)
            c.emit(f'<ellipse cx="{_f(cx + 3)}" cy="{_f(cy + 2)}" rx="{_f(r * 90)}" ry="{_f(r * 40)}" fill="#1c2529" opacity=".2" filter="url(#soft)"/>'
                   f'<path d="M{_f(cx - r * 90)},{_f(cy)}Q{_f(cx)},{_f(cy - r * 110)} {_f(cx + r * 90)},{_f(cy)}Z" fill="#9a7a52"/>'
                   f'<path d="M{_f(cx - r * 90)},{_f(cy)}Q{_f(cx - r * 20)},{_f(cy - r * 100)} {_f(cx + r * 10)},{_f(cy - r * 50)}" fill="#b69467" opacity=".8"/>')
        for (px, py) in ((x0, y0), (x1, y0), (x1, y1), (x0, y1)):
            c.line((px, py, 0), (px, py, 9), '#d9d1bf', 1.0)
            c.box(px - 0.01, py - 0.01, px + 0.01, py + 0.01, 9, 11, PAL['safety_orange'], outline=0)
        c.line((x0, y1, 1), (x1, y1, 1), '#e7e1cf', 0.7, 0.8, dash='3 2')
        c.line((x1, y0, 1), (x1, y1, 1), '#e7e1cf', 0.7, 0.8, dash='3 2')
        # compact excavator
        c.box(0.08, 0.14, 0.24, 0.26, 0, 5, '#3a3f42')
        c.box(0.1, 0.15, 0.22, 0.25, 5, 13, PAL['safety_yellow'])
        c.box(0.1, 0.15, 0.15, 0.2, 13, 19, '#3d5462')
        c.line((0.22, 0.2, 12), (0.34, 0.2, 18), PAL['safety_yellow'], 2.4)
        c.line((0.34, 0.2, 18), (0.38, 0.2, 4), PAL['safety_yellow'], 2.0)
        c.box(-0.4, 0.3, -0.33, 0.37, 0, 14, '#4f7290')                  # site toilet
    if stage in ('foundation', 'structure', 'facade'):
        c.box(x0 - 0.03, y0 - 0.03, x1 + 0.03, y1 + 0.03, 0, 4, '#a3a29b')
    if stage == 'foundation':
        for i in range(5):
            for j in range(5):
                px, py = x0 + (x1 - x0) * i / 4, y0 + (y1 - y0) * j / 4
                c.line((px, py, 4), (px, py, 12), '#7b5c45', 1.0)
                c.box(px - 0.008, py - 0.008, px + 0.008, py + 0.008, 12, 13, PAL['safety_orange'], outline=0)
        c.box(x0 + 0.05, y1 - 0.12, x0 + 0.2, y1 - 0.05, 4, 9, '#9b7a55')
        c.car(0.3, 0.36, 2, PAL['safety_yellow'], 'dump_truck')
    if stage in ('structure', 'facade'):
        floors = max(1, int(height // floor_h))
        clad_to = 0 if stage == 'structure' else max(1, floors - (1 if intensity == 'low' else 2))
        for f in range(floors):
            z0, z1 = 4 + f * floor_h, 4 + (f + 1) * floor_h
            if f < clad_to:
                col = PAL['concrete_light'] if intensity != 'low' else PAL['siding_cream']
                c.box(x0, y0, x1, y1, z0, z1, col, outline=0.2)
                c.windows('L', y1, x0, x1, z0, z1, floor_h, 4, '#55707f', 0.5, 0.55)
                c.windows('R', x1, y0, y1, z0, z1, floor_h, 4, '#55707f', 0.5, 0.55)
            else:
                cols = [(x0 + (x1 - x0) * i / 3, y0 + (y1 - y0) * j / 3) for i in range(4) for j in range(4)]
                cols.sort(key=lambda p: p[0] + p[1])
                for (px, py) in cols:
                    c.box(px - 0.012, py - 0.012, px + 0.012, py + 0.012, z0, z1, '#8f918c', outline=0)
                c.box(x0, y0, x1, y1, z1 - 2, z1, '#b3b1a9', outline=0.25)
        if stage == 'facade':
            # scaffold on the two visible faces
            zt = 4 + floors * floor_h
            for face, plane in (('L', y1 + 0.03), ('R', x1 + 0.03)):
                for k in range(int(zt // 10) + 1):
                    c.face_line(face, plane, -ext, ext, k * 10, k * 10, '#c28a44', 1.0, 0.85)
                for k in range(6):
                    u = -ext + 2 * ext * k / 5
                    c.face_line(face, plane, u, u, 0, zt, '#8a8f8f', 0.8, 0.85)
            c.box(x0 + 0.05, y0 + 0.05, x0 + 0.15, y0 + 0.15, 4 + floors * floor_h, 4 + floors * floor_h + 6, '#a7aba9')
    if intensity != 'low' and stage in ('structure', 'facade'):
        for color, width, *points in _crane_art()[intensity]:
            vertices = _pts([(c.ox + x, c.oy + y) for x, y in points])
            if width:
                c.emit(f'<polyline points="{vertices}" fill="none" stroke="{color}" stroke-width="{width}" stroke-linecap="round"/>')
            else:
                c.emit(f'<polygon points="{vertices}" fill="{color}"/>')
    if style:
        # Show different staging layouts as the same site advances.
        side = -.38 + (style % 3) * .14
        if style in (1, 4, 7):
            c.pallets(side, .38, 2 + style % 3)
        elif style in (2, 5, 8):
            c.barrels(side, .39, 2 + style % 4)
        else:
            c.box(side, .34, side + .13, .46, 0, 14, '#96a7a0', top='#ccd2c5')
    c.fence(fence_front, 7, '#6f777a', 0.06)


def construction() -> str:
    sh = Sheet('construction')
    stages = ['site', 'foundation', 'structure', 'facade']
    for style in range(STYLE_COUNT):
        for li, intensity in enumerate(('low', 'medium', 'high')):
            for si, stage in enumerate(stages):
                _sprite_group(sh, style * 12 + li * 4 + si, lambda c: _construction(c, intensity, stage, style))
    return sh.svg()


# --------------------------------------------------------------- civic --

def civic_fire(c: Canvas) -> None:
    _lot(c, PAL['paving'])
    c.surface(-0.34, 0.2, 0.2, 0.47, '#8f8d87')
    col = '#a24d3f'
    c.box(-0.34, -0.38, -0.2, -0.24, 0, 84, col)                       # hose tower
    c.windows('L', -0.24, -0.34, -0.2, 10, 78, 14, 1, '#4b6270', 0.5, 0.4)
    c.box(-0.35, -0.39, -0.19, -0.23, 80, 86, '#d8d0c0')
    c.shadow(-0.38, -0.24, 0.3, 0.2, 40)
    c.box(-0.38, -0.24, 0.3, 0.2, 0, 34, col)
    for u in (-0.27, -0.09, 0.09):
        c.face_quad('L', 0.2, u - 0.07, u + 0.07, 0, 20, '#d9d6cc')
        for k in range(1, 7):
            c.face_line('L', 0.2, u - 0.07, u + 0.07, k * 2.9, k * 2.9, '#b4b0a5', 0.6)
        c.face_quad('L', 0.2, u - 0.05, u + 0.05, 13, 17, '#5f7f92')
    c.windows('L', 0.2, -0.38, 0.3, 22, 34, 12, 4, '#4b6270', 0.5, 0.6)
    c.windows('R', 0.3, -0.24, 0.2, 0, 34, 17, 3, '#4b6270', 0.5, 0.55)
    c.box(-0.39, -0.25, 0.31, 0.21, 34, 37, '#d8d0c0')
    c.flat_roof(-0.38, -0.24, 0.3, 0.2, 37, PAL['roof_dark'])
    cx, cy = c.P(0.2, 0.2, 28)
    c.emit(f'<circle cx="{_f(cx + 6)}" cy="{_f(cy)}" r="2" fill="#e0b84a"/>')
    c.car(0.36, 0.28, 3, '#b23f37', 'fire_engine')


def civic_police(c: Canvas) -> None:
    _lot(c, PAL['paving'])
    c.surface(0.14, -0.46, 0.46, 0.1, PAL['parking'])
    c.stalls(0.16, 0.44, -0.4, 0.06, 4, 'y')
    col = '#8b9cad'
    c.shadow(-0.38, -0.3, 0.12, 0.3, 46)
    c.box(-0.38, -0.3, 0.12, 0.3, 0, 40, col)
    c.face_quad('L', 0.3, -0.38, 0.12, 0, 6, shade('#c9c2b2', LIT))
    c.face_quad('R', 0.12, -0.3, 0.3, 0, 6, shade('#c9c2b2', SHADE))
    c.ribbons('L', 0.3, -0.38, 0.12, 6, 40, 17, '#3f5868', 0.45)
    c.ribbons('R', 0.12, -0.3, 0.3, 6, 40, 17, '#3f5868', 0.45)
    c.box(-0.2, 0.3, 0.0, 0.38, 14, 16, '#dbd6ca', outline=0.25)
    c.face_quad('L', 0.3, -0.16, -0.04, 0, 13, '#55707f')
    c.box(-0.39, -0.31, 0.13, 0.31, 40, 43, '#5b6c7d')
    c.flat_roof(-0.38, -0.3, 0.12, 0.3, 43)
    c.line((0.3, 0.32, 0), (0.3, 0.32, 48), '#cfd3d4', 1.2)
    fx, fy = c.P(0.3, 0.32, 48)
    c.emit(f'<path d="M{_f(fx)},{_f(fy)}l12,2l-1,7l-11,-2z" fill="#3f6fae"/>')
    c.car(0.3, -0.28, 0, '#273a57', 'police')
    c.car(0.3, -0.06, 2, '#273a57', 'police')


def civic_clinic(c: Canvas) -> None:
    _lot(c, PAL['lawn'])
    c.surface(0.1, -0.46, 0.46, 0.46, PAL['paving'])
    col = '#e6e3dc'
    c.shadow(-0.38, -0.32, 0.22, 0.26, 46)
    c.box(-0.38, -0.32, 0.22, 0.26, 0, 42, col)
    c.ribbons('L', 0.26, -0.38, 0.22, 0, 42, 21, '#5f8a9a', 0.42)
    c.ribbons('R', 0.22, -0.32, 0.26, 0, 42, 21, '#5f8a9a', 0.42)
    c.face_quad('L', 0.26, -0.38, 0.22, 18, 20, '#5d9a7c')
    c.face_quad('R', 0.22, -0.32, 0.26, 18, 20, '#5d9a7c')
    c.box(0.22, -0.1, 0.4, 0.14, 12, 14, '#efece5', outline=0.25)    # ambulance canopy
    c.line((0.39, -0.08, 0), (0.39, -0.08, 12), '#a9a59b', 1.2)
    c.line((0.39, 0.12, 0), (0.39, 0.12, 12), '#a9a59b', 1.2)
    c.flat_roof(-0.38, -0.32, 0.22, 0.26, 42)
    # green cross on the parapet (generic health glyph, not a protected emblem)
    gx0, gx1 = -0.14, -0.02
    c.face_quad('L', 0.26, gx0 + 0.04, gx1 - 0.04, 28, 40, '#3f9a6c', out=0.002)
    c.face_quad('L', 0.26, gx0, gx1, 32, 36, '#3f9a6c', out=0.002)
    c.car(0.31, 0.02, 1, '#eceae4', 'ambulance')
    c.tree(-0.36, 0.38, 0.7, 'round', 121)
    c.shrub(-0.1, 0.36, 0.8, 122, '#e3c86a')


def civic_school(c: Canvas) -> None:
    _lot(c, PAL['lawn'])
    c.ground(0.06, 0.06, 0.46, 0.46, '#b9755d')                       # play surface
    col = PAL['brick']
    c.shadow(-0.42, -0.42, 0.42, -0.08, 40)
    c.box(-0.42, -0.42, 0.42, -0.1, 0, 36, col)
    c.ribbons('L', -0.1, -0.42, 0.42, 0, 36, 18, '#4f6c79', 0.45)
    c.ribbons('R', 0.42, -0.42, -0.1, 0, 36, 18, '#4f6c79', 0.45)
    c.flat_roof(-0.42, -0.42, 0.42, -0.1, 36, PAL['roof_dark'])
    c.box(-0.42, -0.1, -0.12, 0.42, 0, 36, col)
    c.ribbons('L', 0.42, -0.42, -0.12, 0, 36, 18, '#4f6c79', 0.45)
    c.ribbons('R', -0.12, -0.1, 0.42, 0, 36, 18, '#4f6c79', 0.45)
    c.box(-0.43, -0.11, -0.11, 0.43, 33, 37, '#d8cdb8')
    c.flat_roof(-0.42, -0.1, -0.12, 0.42, 37, PAL['roof_dark'])
    c.box(-0.12, -0.1, 0.02, 0.04, 0, 22, '#d8cdb8')                    # entry
    c.flat_roof(-0.12, -0.1, 0.02, 0.04, 22)
    # playground
    c.box(0.18, 0.18, 0.3, 0.3, 0, 14, '#d6a83c', outline=0.3)
    c.box(0.16, 0.16, 0.32, 0.32, 14, 16, '#4f7aa0', outline=0.3)
    c.poly([(0.3, 0.2, 12), (0.42, 0.2, 2), (0.42, 0.26, 2), (0.3, 0.26, 12)], '#c94f45')
    c.line((0.12, 0.4, 0), (0.12, 0.4, 14), '#5a6164', 1.0)
    c.line((0.26, 0.4, 0), (0.26, 0.4, 14), '#5a6164', 1.0)
    c.line((0.12, 0.4, 14), (0.26, 0.4, 14), '#5a6164', 1.2)
    c.line((0.08, -0.04, 0), (0.08, -0.04, 50), '#cfd3d4', 1.2)
    fx, fy = c.P(0.08, -0.04, 50)
    c.emit(f'<path d="M{_f(fx)},{_f(fy)}l11,2l-1,6l-10,-2z" fill="#4f8a5d"/>')
    c.tree(0.38, -0.02, 0.7, 'round', 131)


def _landfill(c: Canvas, flare: bool) -> None:
    _lot(c, '#8a8466')
    tiers = [(-0.42, -0.42, 0.36, 0.3, 0, 10, '#7c8a5d'), (-0.34, -0.34, 0.26, 0.2, 10, 20, '#8b9466'),
             (-0.24, -0.26, 0.14, 0.1, 20, 28, '#9a8a62')]
    for (x0, y0, x1, y1, z0, z1, col) in tiers:
        c.box(x0, y0, x1, y1, z0, z1, col, outline=0.15)
    rnd = random.Random(141 if flare else 151)
    for _ in range(34):
        px, py = rnd.uniform(-0.22, 0.12), rnd.uniform(-0.24, 0.08)
        cx, cy = c.P(px, py, 28)
        col = rnd.choice(['#c9c2b0', '#7f8c99', '#b5866a', '#d7d2c2', '#6f7f6a', '#c3a55a'])
        c.emit(f'<rect x="{_f(cx)}" y="{_f(cy)}" width="{_f(rnd.uniform(1.5, 3.5))}" height="{_f(rnd.uniform(1, 2.2))}" fill="{col}"/>')
    c.poly([(0.36, 0.0, 0), (0.46, 0.0, 0), (0.46, 0.3, 0), (0.36, 0.3, 0)], '#7d7a6f')
    c.box(0.0, 0.0, 0.1, 0.07, 28, 34, PAL['safety_yellow'])           # compactor
    c.box(0.02, 0.0, 0.06, 0.04, 34, 39, '#3d5462')
    c.box(-0.02, 0.0, 0.0, 0.08, 28, 32, '#3a3f42')
    if flare:
        c.line((0.4, 0.36, 0), (0.4, 0.36, 40), '#6f7577', 1.6)
        fx, fy = c.P(0.4, 0.36, 40)
        c.emit(f'<path d="M{_f(fx - 2.5)},{_f(fy)}q2.5,-9 5,0z" fill="#e8a33d"/><path d="M{_f(fx - 1.2)},{_f(fy)}q1.2,-5 2.4,0z" fill="#f6dc7a"/>')
        c.ground(-0.44, 0.34, -0.12, 0.46, '#5b7f86')
    else:
        c.box(-0.44, 0.34, -0.26, 0.46, 0, 12, '#8f8d84')
        c.flat_roof(-0.44, 0.34, -0.26, 0.46, 12)
    c.fence([(0.47, -0.47), (0.47, 0.47), (-0.47, 0.47)], 6, '#6f777a', 0.07)


def civic_landfill(c: Canvas) -> None:
    _landfill(c, False)


def civic_recycling(c: Canvas) -> None:
    _lot(c, '#7c8185')
    col = PAL['metal_green']
    c.shadow(-0.42, -0.42, 0.2, 0.08, 36)
    c.box(-0.42, -0.42, 0.2, 0.08, 0, 26, col)
    _corrugate(c, 'L', 0.08, -0.42, 0.2, 0, 26, col, 16)
    _corrugate(c, 'R', 0.2, -0.42, 0.08, 0, 26, col, 13)
    c.face_quad('L', 0.08, -0.3, -0.12, 0, 17, '#3f4649')
    c.face_quad('L', 0.08, 0.0, 0.14, 0, 17, '#3f4649')
    c.gable_x(-0.42, -0.42, 0.2, 0.08, 26, 12, '#8d9a8f', col)
    bins = ['#4f7aa0', '#5f8a5e', '#c9a043', '#4f7aa0', '#5f8a5e', '#c9a043']
    for i, colb in enumerate(bins):
        bx = -0.36 + (i % 3) * 0.14
        by = 0.18 + (i // 3) * 0.14
        c.box(bx, by, bx + 0.11, by + 0.1, 0, 9, colb, outline=0.35)
        c.ground(bx + 0.01, by + 0.01, bx + 0.1, by + 0.09, shade(colb, 0.6), 9)
    for (x, y, r) in ((0.32, -0.3, 0.08), (0.34, -0.1, 0.06)):
        cx, cy = c.P(x, y)
        c.emit(f'<path d="M{_f(cx - r * 90)},{_f(cy)}Q{_f(cx)},{_f(cy - r * 120)} {_f(cx + r * 90)},{_f(cy)}Z" fill="#8f8a7c"/>'
               f'<path d="M{_f(cx - r * 60)},{_f(cy - 2)}Q{_f(cx - r * 20)},{_f(cy - r * 90)} {_f(cx + r * 10)},{_f(cy - r * 50)}" fill="#b0aa98"/>')
    c.car(0.32, 0.28, 3, '#5f8a5e', 'garbage_truck')


def civic_hospital(c: Canvas) -> None:
    _lot(c, PAL['paving'])
    c.ground(-0.46, 0.22, -0.06, 0.46, PAL['lawn'])
    col = '#e9e6df'
    # low podium wing with the emergency bay
    c.shadow(-0.42, -0.42, 0.34, 0.18, 30)
    c.box(-0.42, -0.42, 0.34, 0.18, 0, 26, col)
    c.ribbons('L', 0.18, -0.42, 0.34, 4, 26, 11, '#5f8a9a', 0.45)
    c.ribbons('R', 0.34, -0.42, 0.18, 4, 26, 11, '#5f8a9a', 0.45)
    c.face_quad('L', 0.18, 0.06, 0.3, 0, 14, '#3f4a50')                # ambulance doors
    c.box(0.02, 0.18, 0.36, 0.3, 14, 16, '#f2efe8', outline=0.25)      # emergency canopy
    c.face_quad('L', 0.3, 0.02, 0.36, 14, 16, '#c8443c', out=0.002)
    c.box(-0.43, -0.43, 0.35, 0.19, 26, 28, '#cfd6d8')
    c.flat_roof(-0.42, -0.42, 0.34, 0.18, 28, PAL['roof_dark'])
    # ward tower
    c.shadow(-0.36, -0.36, 0.04, 0.06, 96)
    c.box(-0.36, -0.36, 0.04, 0.06, 28, 104, col)
    c.ribbons('L', 0.06, -0.36, 0.04, 30, 102, 12, '#4f7d90', 0.5)
    c.ribbons('R', 0.04, -0.36, 0.06, 30, 102, 12, '#4f7d90', 0.5)
    c.face_quad('L', 0.06, -0.36, 0.04, 66, 68, '#5d9a7c')
    c.face_quad('R', 0.04, -0.36, 0.06, 66, 68, '#5d9a7c')
    c.box(-0.37, -0.37, 0.05, 0.07, 104, 107, '#cfd6d8')
    c.flat_roof(-0.36, -0.36, 0.04, 0.06, 107, PAL['roof_dark'])
    # rooftop helipad: plain circle and bar, no lettering
    hx, hy = c.P(-0.16, -0.15, 107)
    c.emit(f'<ellipse cx="{_f(hx)}" cy="{_f(hy)}" rx="11" ry="5.5" fill="none" stroke="#e8c64a" stroke-width="1.2"/>'
           f'<path d="M{_f(hx - 4)},{_f(hy)}h8" stroke="#f1eee6" stroke-width="1.4"/>')
    # green cross high on the tower (generic health glyph, not a protected emblem)
    c.face_quad('L', 0.06, -0.2, -0.12, 84, 100, '#3f9a6c', out=0.002)
    c.face_quad('L', 0.06, -0.24, -0.08, 89, 95, '#3f9a6c', out=0.002)
    c.car(0.3, 0.38, 1, '#eceae4', 'ambulance')
    c.tree(-0.36, 0.38, 0.7, 'round', 171)
    c.shrub(-0.16, 0.4, 0.8, 172, '#e3c86a')


def civic_bus_depot(c: Canvas) -> None:
    _lot(c, PAL['paving'])
    c.surface(-0.46, 0.06, 0.46, 0.46, PAL['asphalt'])                 # bus apron
    c.stalls(-0.44, 0.28, 0.12, 0.44, 2, 'y')
    col = '#2f6d8c'
    c.shadow(-0.44, -0.44, 0.4, 0.0, 44)
    c.box(-0.44, -0.44, 0.4, 0.0, 0, 34, col)                           # garage hall
    _corrugate(c, 'L', 0.0, -0.44, 0.4, 0, 34, col, 22)
    _corrugate(c, 'R', 0.4, -0.44, 0.0, 0, 34, col, 12)
    for u in (-0.36, -0.14, 0.08):                                      # open bay doors
        c.face_quad('L', 0.0, u, u + 0.16, 0, 24, '#1f2a30')
        c.face_quad('L', 0.0, u, u + 0.16, 24, 26, '#e0b84a')
    c.face_quad('L', 0.0, 0.26, 0.38, 0, 26, '#d9d6cc')                # wash bay
    c.box(-0.45, -0.45, 0.41, 0.01, 34, 36, '#e0b84a')                 # signal-yellow fascia
    c.gable_x(-0.44, -0.44, 0.4, 0.0, 36, 12, '#9aa8ad', col)
    for k in range(4):                                                  # roof lights
        x0 = -0.36 + k * 0.2
        c.box(x0, -0.28, x0 + 0.08, -0.16, 46, 48, '#cfe3ea', outline=0.2)
    c.box(0.3, 0.1, 0.44, 0.2, 12, 14, '#efece5', outline=0.25)        # fuel island canopy
    c.line((0.31, 0.11, 0), (0.31, 0.11, 12), '#8f938f', 1.1)
    c.line((0.43, 0.19, 0), (0.43, 0.19, 12), '#8f938f', 1.1)
    c.box(0.35, 0.13, 0.39, 0.17, 0, 6, '#c94f45')
    c.car(-0.08, 0.2, 0, '#e0b84a', 'bus')
    c.car(-0.1, 0.36, 0, '#3a9a86', 'brt')
    c.lamp(0.44, 0.44, 22)


def civic_rail_yard(c: Canvas) -> None:
    _lot(c, '#8a8473')
    for y in (0.06, 0.24, 0.4):                                         # ballast beds and rails
        c.ground(-0.47, y - 0.06, 0.47, y + 0.06, '#7b746a')
        for k in range(12):
            x = -0.44 + k * 0.08
            c.line((x, y - 0.05, 0.2), (x, y + 0.05, 0.2), '#5a4a3c', 1.2, 1.0, 'butt')
        c.line((-0.47, y - 0.025, 0.6), (0.47, y - 0.025, 0.6), '#c3c7c8', 0.9)
        c.line((-0.47, y + 0.025, 0.6), (0.47, y + 0.025, 0.6), '#c3c7c8', 0.9)
    col = '#6b4f8c'
    c.shadow(-0.44, -0.46, 0.36, -0.06, 46)
    c.box(-0.44, -0.46, 0.36, -0.06, 0, 38, col)                        # maintenance shed
    _corrugate(c, 'R', 0.36, -0.46, -0.06, 0, 38, col, 13)
    c.ribbons('L', -0.06, -0.44, 0.36, 22, 36, 10, '#3f5868', 0.5)
    c.face_quad('L', -0.06, -0.06, 0.18, 0, 26, '#1f2a30')              # track portal
    c.face_quad('L', -0.06, -0.08, 0.2, 26, 28, '#e8c64a')
    c.box(-0.45, -0.47, 0.37, -0.05, 38, 40, '#d8d0c0')
    c.gable_x(-0.44, -0.46, 0.36, -0.06, 40, 14, '#8f8aa0', col)
    c.car(-0.04, 0.24, 0, '#b7c0c6', 'tram')                             # metro sets stabled on the roads
    c.car(0.06, 0.4, 0, '#d17a3e', 'tram')
    c.line((0.44, -0.02, 0), (0.44, -0.02, 30), '#4a5256', 1.4)         # signal mast
    for z, colr in ((28, '#d94a3d'), (24, '#e8c64a'), (20, '#4fae6d')):
        sx, sy = c.P(0.44, -0.02, z)
        c.emit(f'<circle cx="{_f(sx + 2)}" cy="{_f(sy)}" r="1.4" fill="{colr}"/>')


def _civic_variant(c: Canvas, draw: Callable[[Canvas], None], role: int, style: int) -> None:
    c.height_scale = 1.0 if not style else .86 + .035 * ((style + role) % 5)
    draw(c)
    c.height_scale = 1.0
    if not style:
        return
    x = -.39 + (style % 3) * .23
    accent = ARCHITECTURAL_PALETTES[style - 1][3]
    if role in (0, 1, 2, 6):
        # Public-safety campuses vary their parking courts and small service
        # bays while the apparatus, hose towers and medical crosses stay clear.
        c.surface(x, .34, x + .18, .46, '#a7aaa1')
        if style % 3 == 0:
            c.box(x, .35, x + .135, .45, 0, 14 + 3 * (style // 3), accent, material='panel')
        elif style % 3 == 1:
            c.car(x + .05, .39, 0, accent, 'sedan')
        else:
            c.bollards(x, .44, x + .21, .44, 4)
            c.lamp(x + .16, .37, 17 + style)
    elif role == 3:
        if style % 2:
            c.tree(x, .40, .8 + .04 * style, 'round', 45 + style)
            c.bench(x + .10, .43)
        else:
            c.fence([(x, .32), (x + .25, .32), (x + .25, .45)], 8, '#718175')
            c.planter(x + .12, .41)
    elif role in (4, 5):
        if style % 2:
            c.pallets(x, .42, 2 + style % 3)
        else:
            c.dumpster(x, .41, accent)
            c.barrels(x + .15, .38, 2)
    else:
        if style % 2:
            c.box(x, .34, x + .19, .45, 0, 15 + style, '#919f9f', top=accent)
        else:
            c.car(x, .38, 0, accent, 'delivery_van')
            c.lamp(x + .18, .41, 18)


def civic() -> str:
    sh = Sheet('civic')
    drawers = (civic_fire, civic_police, civic_clinic, civic_school, civic_landfill, civic_recycling, civic_hospital,
               civic_bus_depot, civic_rail_yard)
    for style in range(STYLE_COUNT):
        for i, draw in enumerate(drawers):
            _sprite_group(sh, style * len(drawers) + i, lambda c: _civic_variant(c, draw, i, style))
    return sh.svg()


# --------------------------------------------------------------- utilities --

def utility_power(c: Canvas) -> None:
    _lot(c, '#9c998f')
    c.cylinder(-0.34, -0.36, 0.05, 0, 130, '#c7c3b9', bands=[(108, 116, '#b5473c'), (122, 130, '#b5473c')])
    c.cylinder(-0.2, -0.38, 0.05, 0, 130, '#c7c3b9', bands=[(108, 116, '#b5473c'), (122, 130, '#b5473c')])
    c.shadow(-0.42, -0.28, 0.06, 0.1, 54)
    c.box(-0.42, -0.28, 0.06, 0.1, 0, 52, '#b4b3ab')
    c.windows('L', 0.1, -0.42, 0.06, 26, 52, 26, 5, '#4b6270', 0.6, 0.45)
    c.windows('R', 0.06, -0.28, 0.1, 26, 52, 26, 4, '#4b6270', 0.6, 0.45)
    c.gable_x(-0.42, -0.28, 0.06, 0.1, 52, 10, '#7f8587', '#b4b3ab')
    # switchyard
    c.ground(0.08, -0.44, 0.46, 0.46, '#a9a69b')
    for i in range(3):
        for j in range(3):
            x, y = 0.15 + i * 0.12, -0.3 + j * 0.25
            c.box(x - 0.03, y - 0.04, x + 0.03, y + 0.04, 0, 9, '#7c8689', outline=0.3)
            c.line((x, y, 9), (x, y, 16), '#d3d6d4', 1.0)
    for j in range(3):
        y = -0.3 + j * 0.25
        c.line((0.12, y, 22), (0.42, y, 22), '#3a3f42', 0.7)
    for (x, y) in ((0.12, -0.42), (0.42, -0.42), (0.42, 0.4)):
        c.line((x, y, 0), (x, y, 26), '#6f7577', 1.0)
    c.line((0.12, -0.42, 26), (0.42, -0.42, 26), '#6f7577', 1.0)
    c.line((0.42, -0.42, 26), (0.42, 0.4, 26), '#6f7577', 1.0)
    c.fence([(0.47, -0.47), (0.47, 0.47), (-0.47, 0.47)], 6, '#6f777a', 0.07)


def utility_water(c: Canvas) -> None:
    _lot(c, PAL['lawn'])
    c.surface(-0.46, 0.1, 0.0, 0.46, PAL['paving'])
    c.cylinder(0.24, 0.18, 0.18, 0, 22, '#b9c1c3', '#a6b0b3')            # ground reservoir
    c.shadow(-0.38, 0.16, -0.08, 0.4, 22)
    c.box(-0.38, 0.16, -0.08, 0.4, 0, 20, '#cbbfa8')                      # pump house
    c.windows('L', 0.4, -0.38, -0.08, 0, 20, 20, 2, '#4b6270', 0.5, 0.5)
    c.hip(-0.38, 0.16, -0.08, 0.4, 20, 8, PAL['roof_red'])
    # elevated tank on legs
    tx, ty = -0.06, -0.18
    for (lx, ly) in ((-0.14, -0.14), (0.14, -0.14), (-0.14, 0.14), (0.14, 0.14)):
        c.line((tx + lx * 0.7, ty + ly * 0.7, 0), (tx + lx * 0.45, ty + ly * 0.45, 84), '#6f8b97', 2.0)
    c.line((tx - 0.1, ty + 0.1, 40), (tx + 0.1, ty + 0.1, 40), '#6f8b97', 1.0)
    c.line((tx + 0.1, ty - 0.1, 40), (tx + 0.1, ty + 0.1, 40), '#6f8b97', 1.0)
    c.cylinder(tx, ty, 0.03, 0, 84, '#7f9ba7')
    c.cylinder(tx, ty, 0.15, 84, 108, '#88a7b4', '#a3bcc6')
    cx, cy = c.P(tx, ty, 108)
    c.emit(f'<path d="M{_f(cx - 19.2)},{_f(cy)}Q{_f(cx)},{_f(cy - 16)} {_f(cx + 19.2)},{_f(cy)}" fill="#7f9ba7"/>')
    c.tree(0.36, -0.36, 0.8, 'round', 161)


def utility_landfill(c: Canvas) -> None:
    _landfill(c, True)


# ------------------------------------------------------- transport (3R) --
# Overlay props drawn on top of an existing road tile: nothing here paints the
# road surface, so the autotiled pavement underneath keeps showing through.

def _cone(c: Canvas, x: float, y: float, h: float = 7.0) -> None:
    bx, by = c.P(x, y)
    tx, ty = c.P(x, y, h)
    c.emit(f'<path d="M{_f(bx - 2.6)},{_f(by)}L{_f(tx)},{_f(ty)}L{_f(bx + 2.6)},{_f(by)}Z" fill="#ef7a1f" stroke="#7a3510" stroke-width=".4"/>'
           f'<path d="M{_f(bx - 1.6)},{_f(by - h * 0.42)}L{_f(bx + 1.6)},{_f(by - h * 0.42)}" stroke="#f4f1ea" stroke-width="1.1"/>'
           f'<ellipse cx="{_f(bx)}" cy="{_f(by + 0.4)}" rx="3.4" ry="1.5" fill="#3b2a1f" opacity=".55"/>')


def _signal_mast(c: Canvas, x: float, y: float, arm_dx: float, arm_dy: float) -> None:
    # The games light the lamps at these heights.
    c.ellipse_shadow(x, y, 0.03, 0.25)
    c.line((x, y, 0), (x, y, 22), '#2f383c', 1.5)
    c.line((x, y, 21), (x + arm_dx, y + arm_dy, 21), '#2f383c', 1.1)
    hx, hy = x + arm_dx, y + arm_dy
    c.box(hx - 0.018, hy - 0.018, hx + 0.018, hy + 0.018, 11, 20.4, '#263034', outline=0.3)
    for z, colour in ((18.4, '#ff4b3e'), (15.5, '#ffc93c'), (12.6, '#3ee08f')):
        px, py = c.P(hx + 0.026, hy + 0.026, z)
        c.emit(f'<circle cx="{_f(px)}" cy="{_f(py)}" r=".95" fill="{colour}"/>')
    px, py = c.P(hx + 0.026, hy + 0.026, 12.6)
    c.emit(f'<circle cx="{_f(px)}" cy="{_f(py)}" r="2.4" fill="#3ee08f" opacity=".28"/>')


def transport_signal(c: Canvas) -> None:
    """Mast-arm traffic signals on opposite corners plus a painted stop bar."""
    for (x0, y0, x1, y1) in ((-0.4, -0.18, -0.4, 0.18), (0.4, -0.18, 0.4, 0.18), (-0.18, -0.4, 0.18, -0.4), (-0.18, 0.4, 0.18, 0.4)):
        c.line((x0, y0, 0), (x1, y1, 0), '#f4f1ea', 1.6, 0.85, 'butt')
    _signal_mast(c, -0.44, -0.44, 0.22, 0.0)
    _signal_mast(c, 0.44, 0.44, -0.22, 0.0)
    _signal_mast(c, 0.44, -0.44, 0.0, 0.22)


def _stop_sign(c: Canvas, x: float, y: float) -> None:
    c.ellipse_shadow(x, y, 0.02, 0.22)
    c.line((x, y, 0), (x, y, 11), '#8c9497', 1.0)
    cx, cy = c.P(x, y, 12.6)
    r = 2.5
    pts = ' '.join(f'{_f(cx + r * math.cos(math.pi / 8 + k * math.pi / 4))},{_f(cy + r * math.sin(math.pi / 8 + k * math.pi / 4))}'
                   for k in range(8))
    c.emit(f'<polygon points="{pts}" fill="#d22f27" stroke="#f4f1ea" stroke-width=".6"/>')


def transport_stop(c: Canvas) -> None:
    """All-way stop: stop bars and octagonal signs on each corner."""
    for (x0, y0, x1, y1) in ((-0.4, -0.18, -0.4, 0.18), (0.4, -0.18, 0.4, 0.18), (-0.18, -0.4, 0.18, -0.4), (-0.18, 0.4, 0.18, 0.4)):
        c.line((x0, y0, 0), (x1, y1, 0), '#f4f1ea', 2.0, 0.9, 'butt')
    for (x, y) in ((-0.45, -0.45), (0.45, -0.45), (0.45, 0.45), (-0.45, 0.45)):
        _stop_sign(c, x, y)


def _debris(c: Canvas, x: float, y: float, seed: int) -> None:
    rnd = random.Random(seed)
    for _ in range(9):
        px, py = c.P(x + rnd.uniform(-0.12, 0.12), y + rnd.uniform(-0.08, 0.08))
        colour = rnd.choice(('#c9d6dc', '#9aa6ab', '#e9e2cf', '#59656a'))
        c.emit(f'<rect x="{_f(px)}" y="{_f(py)}" width="{_f(rnd.uniform(0.8, 2.0))}" height="{_f(rnd.uniform(0.5, 1.2))}" '
               f'fill="{colour}" transform="rotate({rnd.randint(0, 90)} {_f(px)} {_f(py)})"/>')


def _beacon(c: Canvas, x: float, y: float, z: float, colour: str) -> None:
    px, py = c.P(x, y, z)
    c.emit(f'<circle cx="{_f(px)}" cy="{_f(py)}" r="7" fill="{colour}" opacity=".22"/>'
           f'<circle cx="{_f(px)}" cy="{_f(py)}" r="2" fill="{colour}"/>')


def transport_crash_minor(c: Canvas) -> None:
    """Fender-bender: two cars meeting at an angle, debris, cones, a patrol car."""
    c.car(-0.34, -0.36, 0, '#273a57', 'police')
    _beacon(c, -0.34, -0.36, 15, '#3b7bff')
    _beacon(c, -0.37, -0.39, 15, '#ff3b3b')
    c.ground(-0.32, -0.2, 0.22, 0.2, '#2b3134', opacity=0.18)
    c.car(-0.12, 0.02, 0, '#c8493a', 'sedan')
    c.car(0.1, -0.08, 1, '#3d6f9c', 'suv')
    _debris(c, -0.0, -0.02, 11)
    for (x, y) in ((-0.38, 0.28), (-0.24, 0.32), (0.3, 0.26), (0.36, -0.3)):
        _cone(c, x, y)


def _smoke(c: Canvas, x: float, y: float, z: float) -> None:
    px, py = c.P(x, y, z)
    for k, (dx, dy, r, o) in enumerate(((0, 0, 6, .55), (4, -8, 8, .45), (-2, -17, 10, .35), (6, -27, 12, .25), (2, -38, 13, .15))):
        tone = '#4a4f52' if k < 2 else '#7c8386'
        c.emit(f'<circle cx="{_f(px + dx)}" cy="{_f(py + dy)}" r="{r}" fill="{tone}" opacity="{o}" filter="url(#soft)"/>')


def transport_crash_severe(c: Canvas) -> None:
    """Major collision closing the road: wreck, fire, smoke, barricades and a fire engine."""
    c.car(-0.34, -0.38, 0, '#b23f37', 'fire_engine')
    _beacon(c, -0.34, -0.38, 20, '#ff3b3b')
    _beacon(c, -0.3, -0.42, 20, '#ffb02e')
    c.ground(-0.4, -0.3, 0.32, 0.3, '#1f2427', opacity=0.25)
    c.car(-0.08, -0.02, 1, '#6d6f70', 'box_truck')
    c.car(0.14, 0.06, 2, '#9b2f2a', 'sedan')
    _debris(c, 0.04, 0.0, 23)
    fx, fy = c.P(0.16, 0.06, 10)
    c.emit(f'<path d="M{_f(fx - 5)},{_f(fy)}q2,-10 5,-14q3,6 5,14z" fill="#f28b2c"/><path d="M{_f(fx - 2.5)},{_f(fy)}q1.5,-6 2.5,-8q1.5,4 2.5,8z" fill="#ffe08a"/>')
    _smoke(c, 0.12, 0.02, 22)
    for i in range(4):
        y = -0.36 + i * 0.24
        c.box(-0.46, y - 0.03, -0.42, y + 0.07, 0, 6, '#f4f1ea', outline=0.3)
        c.face_quad('L', y + 0.07, -0.46, -0.42, 2, 4, '#e2422f')
    for (x, y) in ((0.42, -0.36), (0.44, -0.1), (0.42, 0.16)):
        _cone(c, x, y, 8)


TRANSPORT_SPRITES = (transport_signal, transport_stop, transport_crash_minor, transport_crash_severe)


def _utility_variant(c: Canvas, draw: Callable[[Canvas], None], role: int, style: int) -> None:
    c.height_scale = 1.0 if not style else .80 + .035 * (style % 6)
    draw(c)
    c.height_scale = 1.0
    if not style:
        return
    x = -.32 + (style % 3) * .23
    if role < 3:
        # Distinguish tanks, service equipment and transfer yards at lot scale.
        if role == 1:
            for i in range(1 + style % 3):
                c.cylinder(x + .09 * i, .35 - .045 * i, .043, 0, 9 + style * 2, '#9db8be')
        elif role == 0:
            tint = ('#9c9a86', '#a68b73', '#718b91')[style % 3]
            c.box(x, .30, x + .13, .43, 0, 10 + style, tint)
            c.fence([(x - .05, .31), (x - .05, .46), (x + .18, .46)], 6, '#8e9189')
        else:
            c.pallets(x, .40, 1 + style % 4)
            c.dumpster(x + .16, .33, '#a79770' if style & 1 else '#72896e')
    elif role < 5:
        # Small roadside accessories preserve the control's silhouette.
        if style % 3 == 0:
            c.box(.27, .28, .42, .38, 0, 7 + style % 5, '#7a8888')
        else:
            c.bollards(.29, -.10 + style * .055, .44, -.10 + style * .055, 1 + style % 3)
    else:
        for i in range(1 + style % 3):
            _cone(c, x + i * .11, .32 + i * .045, 7 + style % 4)


def utilities() -> str:
    sh = Sheet('utilities')
    drawers = (utility_power, utility_water, utility_landfill, *TRANSPORT_SPRITES)
    for style in range(STYLE_COUNT):
        for i, draw in enumerate(drawers):
            _sprite_group(sh, style * len(drawers) + i, lambda c: _utility_variant(c, draw, i, style))
    return sh.svg()


# -------------------------------------------------------------- vegetation --

def vegetation() -> str:
    sh = Sheet('vegetation')
    specs = [('young', 0.9, 1), ('young', 1.0, 2), ('round', 1.2, 3), ('autumn', 1.2, 4),
             ('oak', 1.55, 5), ('conifer', 1.45, 6), ('oak', 1.7, 7), (None, 1.5, 8), ('flower', 1.4, 9)]
    for style in range(STYLE_COUNT):
        for i, (kind, size, seed) in enumerate(specs):
            x, y = slot_origin(sh.name, style * len(specs) + i)
            c = Canvas(sh, x + 48, y + 144)
            sh.body.append(sh.slot(x, y, 96, 160))
            seed += 13 * style
            if style:
                size *= .84 + .065 * (style % 5)
            if kind is None or kind == 'flower':
                blossom = (None, '#e3c86a', '#d78ea0', '#f0d3a6', '#aab4d0')[style % 5]
                if not style and kind == 'flower':
                    blossom = '#e3c86a'
                c.shrub(-.02, 0, size, seed, blossom)
                c.shrub(.1 - .04 * (style % 3), -.04, size * .65, seed + 10, '#d78ea0' if kind == 'flower' else blossom)
                if style in (3, 6, 9):
                    c.shrub(-.22, .08, size * .48, seed + 30, '#e7d8ae')
            else:
                if style and kind != 'young':
                    species = ('oak', 'conifer', 'autumn', 'round') if kind in ('oak', 'conifer') else ('round', 'autumn', 'oak')
                    kind = species[(i + style) % len(species)]
                c.tree(0, 0, size, kind, seed)
                if style in (1, 4, 7):
                    c.shrub(.16, .13, size * .43, seed + 12)
                if style in (3, 6, 9) and kind in ('oak', 'conifer'):
                    c.tree(-.16, -.10, size * .52, 'young', seed + 2)
            sh.body.append('</g>')
    furniture = json.loads(Path(__file__).with_name('blender_street_furniture.json').read_text())
    frames = furniture['frames']
    if furniture['format'] != 1 or furniture['names'] != ['planter', 'recycling', 'bollard'] or len(frames) != 30:
        raise ValueError('Unexpected Blender street furniture layout')
    for i, frame in enumerate(frames):
        x, y = slot_origin(sh.name, STYLE_COUNT * len(specs) + i)
        c = Canvas(sh, x + 48, y + 144)
        sh.body.append(sh.slot(x, y, 96, 160))
        family = furniture['names'][i % 3]
        c.emit(f'<g data-blender-furniture="{family}">')
        c.ellipse_shadow(0, 0, (.22, .14, .10)[i % 3], strength=.23)
        for color, coords in frame:
            if not re.fullmatch(r'#[0-9a-f]{6}', color) or len(coords) < 6 or len(coords) % 2:
                raise ValueError('Invalid Blender street furniture face')
            if any(not -65 <= v <= 45 for v in coords):
                raise ValueError('Blender street furniture face leaves its slot')
            pts = [(c.ox + px, c.oy + py) for px, py in zip(coords[::2], coords[1::2])]
            c.emit(f'<polygon points="{_pts(pts)}" fill="{color}"/>')
        sh.body.append('</g></g>')

    kit = json.loads(Path(__file__).with_name('blender_pocket_recreation.json').read_text())
    families = ['playground', 'picnic', 'court', 'fitness', 'bike-parking', 'trailhead', 'pocket-park', 'dog-run']
    if kit['format'] != 1 or kit['names'] != families or len(kit['frames']) != 40:
        raise ValueError('Unexpected Blender pocket recreation layout')
    first_recreation_slot = STYLE_COUNT * len(specs) + len(frames)
    for i, face_list in enumerate(kit['frames']):
        x, y = slot_origin(sh.name, first_recreation_slot + i)
        c = Canvas(sh, x + 48, y + 144)
        sh.body.append(sh.slot(x, y, 96, 160))
        c.emit(f'<g data-blender-recreation="{families[i % len(families)]}">')
        for color, packed in face_list:
            coords = tuple(map(float, packed.split()))
            if not re.fullmatch(r'#[0-9a-f]{6}', color) or len(coords) < 6 or len(coords) % 2:
                raise ValueError('Invalid pocket recreation face')
            if any(not -42 <= px <= 42 or not -68 <= py <= 14.7 for px, py in zip(coords[::2], coords[1::2])):
                raise ValueError('Pocket recreation face leaves its slot')
            pts = [(c.ox + px, c.oy + py) for px, py in zip(coords[::2], coords[1::2])]
            c.emit(f'<polygon points="{_pts(pts)}" fill="{color}"/>')
        sh.body.append('</g></g>')
    return sh.svg()


# ---------------------------------------------------------------- vehicles --

VEHICLE_FAMILIES = [('sedan', '#d8d8d5'), ('suv', '#6f8a6b'), ('delivery_van', '#e6e2d8'), ('box_truck', '#4f6f8f'),
                    ('freight_truck', '#9eaaad'), ('bus', '#3f6fa0'), ('brt', '#3a9a86'), ('tram', '#c2703e'),
                    ('fire_engine', '#b23f37'), ('police', '#273a57'), ('ambulance', '#eceae4'), ('garbage_truck', '#5f8a5e')]


VEHICLE_PAINT = ('#e4e1d8', '#617c90', '#546b5e', '#954f49', '#637178',
                 '#b29166', '#b9c0c2', '#6e626f', '#414b53', '#a5855f')


# q0 front projects down-right, q1 up-right, q2 up-left and q3 down-left.
# The runtime starts east, then south, west and north.
_BLENDER_HEADING_TO_QUARTER = (0, 3, 2, 1)
_BLENDER_FLEET_STYLES = {0: (1.0, 1.0, 1.0), 4: (.97, 1.04, 1.035), 8: (1.03, .975, .95)}
_BLENDER_FLEET_NAMES = frozenset(('police', 'ambulance', 'garbage_truck'))
_BLENDER_FLEET_SPAN = re.compile(r'M(-?\d+),(-?\d+)h([1-9]\d*)v1h-([1-9]\d*)z')


@lru_cache(maxsize=1)
def _blender_fleet_frames() -> dict:
    source = Path(__file__).with_name('blender_fleet_paths.json')
    payload = json.loads(source.read_text(encoding='utf-8'))
    if payload['format'] != 1 or payload['frame_anchor'] != [64, 70] or set(payload['frames']) != _BLENDER_FLEET_NAMES:
        raise ValueError('Blender fleet projection does not match the checked atlas source contract')
    validate_blender_vehicle_frames(payload['frames'])
    return payload['frames']


def validate_blender_vehicle_frames(frames_by_design: dict) -> None:
    if any(len(frames) != 4 for frames in frames_by_design.values()):
        raise ValueError('Blender fleet projection requires all four vehicle quarters')
    for frames in frames_by_design.values():
        for frame in frames:
            left, top, right, bottom = frame['bounds']
            if not all(type(n) is int for n in (left, top, right, bottom)) or not (-39 < left < right < 39 and -42 < top < bottom < 20):
                raise ValueError('Blender fleet frame bounds are invalid')
            if not 1 <= len(frame['layers']) <= 224:
                raise ValueError('Blender fleet frame has an invalid paint inventory')
            for paint, coverage, data in frame['layers']:
                if not re.fullmatch(r'#[0-9a-f]{6}', paint) or type(coverage) is not int or not 1 <= coverage <= 8:
                    raise ValueError('Blender fleet frame has invalid paint')
                position = 0
                for span in _BLENDER_FLEET_SPAN.finditer(data):
                    x, y, width, back = map(int, span.groups())
                    if span.start() != position or width != back or not (left <= x < x + width <= right and top <= y < bottom):
                        raise ValueError('Blender fleet frame run exceeds the declared pixel coverage')
                    position = span.end()
                if position == 0 or position != len(data):
                    raise ValueError('Blender fleet frame contains an invalid run')

@lru_cache(maxsize=1)
def _blender_transport_frames() -> tuple[dict, dict]:
    source = Path(__file__).with_name('blender_transport_paths.json')
    data = json.loads(source.read_text(encoding='utf-8'))
    expected = {'sedan','suv','delivery_van','box_truck','freight_truck','bus','brt','tram'}
    slots, designs = data['slots'], data['designs']
    if data['format'] != 1 or data['frame_anchor'] != [40, 43] or set(slots) != expected:
        raise ValueError('Blender transport projection does not match the runtime atlas')
    if any(len(slot) != STYLE_COUNT or any(name not in designs for name in slot) for slot in slots.values()):
        raise ValueError('Blender transport projection is missing assigned stock slots')
    if set(designs) != {name for styles in slots.values() for name in styles}:
        raise ValueError('Blender transport contains unassigned source designs')
    validate_blender_vehicle_frames(designs)
    return slots, designs


def draw_blender_fleet_frame(c: Canvas, family: str, orientation: int, style: int) -> None:
    q = _BLENDER_HEADING_TO_QUARTER[orientation]
    slots, designs = _blender_transport_frames()
    if family in slots:
        # Small production paint/ride-height differences retain the operator's
        # hue and keep existing style slots distinct at game zoom.
        sx = 1.0 - (style // 4) * .021
        sy = 1.0 + (style // 4) * .014
        tone = (1.0, .945, .89)[style // 4]
        image = designs[slots[family][style]][q]
    else:
        sx, sy, tone = _BLENDER_FLEET_STYLES[style]
        image = _blender_fleet_frames()[family][q]
    left, top, right, bottom = image['bounds']
    if not (-39 < left * sx < right * sx < 39 and -42 < top * sy < bottom * sy < 20):
        raise ValueError(f'{family} quarter {q} violates the vehicle atlas slot bounds')
    # Keep the game's canonical road-contact pivot, 40,43 in every 80x64 slot.
    c.sheet.body.append(f'<ellipse cx="{_f(c.ox + 2)}" cy="{_f(c.oy + 1)}" rx="{_f((right - left) * sx * .42)}" ry="4.5" fill="#202722" opacity=".25"/>')
    c.sheet.body.append(f'<g data-blender-vehicle="{family}" data-blender-quarter="{q}" transform="translate({_f(c.ox)},{_f(c.oy)}) scale({_f(sx)},{_f(sy)})">')
    for paint, coverage, path in image['layers']:
        c.sheet.body.append(f'<path d="{path}" fill="{shade(paint, tone)}" opacity="{_f(coverage / 8)}"/>')
    c.sheet.body.append('</g>')


def _street_actors(sh: Sheet) -> None:
    poses = json.loads(Path(__file__).with_name('blender_street_life.json').read_text(encoding='utf8'))
    colors = {'coat': '#dc4828', 'sleeve': '#ff8239', 'skin': '#e6a271', 'helmet': '#ffdc50',
              'hair': '#462936', 'trouser': '#26395a', 'shoe': '#171c30', 'wheel': '#191e2b', 'frame': '#169997'}
    palettes = (
        ('#dc4828', '#ff8239', '#277dbf', '#49c2e3', '#e6a271', '#462936', '#ffdc50'),
        ('#166853', '#30a789', '#c74433', '#ff7649', '#995634', '#261c28', '#fff1d9'),
        ('#673f9d', '#ac7bd4', '#da9721', '#ffca34', '#f0bd91', '#9b582c', '#37506a'),
    )
    for m, mode in enumerate(('walk', 'cycle') * len(palettes)):
        walk, cuff, ride, jersey, colors['skin'], colors['hair'], colors['helmet'] = palettes[m // 2]
        colors['coat'], colors['sleeve'] = (walk, cuff) if mode == 'walk' else (ride, jersey)
        if len(poses[mode]) != 10:
            raise ValueError('Incomplete street motion')
        for frame, shapes in enumerate(poses[mode]):
            for heading in range(4):
                x, y = slot_origin(sh.name, 480 + m * 40 + frame * 4 + heading)
                sh.body.append(sh.slot(x, y, 80, 64))
                sh.body.append(f'<g data-mode="{mode}" transform="translate({x+40},{y+43})"><g>')
                sh.body.append('<ellipse cx="1" cy="0" rx="5" ry="2" fill="#263043" opacity=".36"/>')
                # Orthographic 2:1 camera. Sort limbs back to front before projection.
                u, v = ((1, 1), (-1, 1), (-1, -1), (1, -1))[heading]
                def project(a, b, z):
                    return (8 * (u*a - v*b), 4 * (v*a + u*b) - 10*z)

                for kind, width, a, b, z, dx, dy, dz in sorted(shapes, key=lambda s: v*s[2] + u*s[3] + s[4]*.6):
                    if not 0 < width <= 1 or not all(abs(t) <= 2 for t in (a, b, z, dx, dy, dz)):
                        raise ValueError('Invalid street pose')
                    color = colors[kind]
                    if kind == 'wheel':
                        pts = [project(a + .34*math.cos(t*math.tau/20), b, z + .34*math.sin(t*math.tau/20)) for t in range(20)]
                        sh.body.append(f'<polygon points="{_pts(pts)}" fill="none" stroke="{color}" stroke-width="1.2"/>')
                    else:
                        p = project(a-dx, b-dy, z-dz)
                        q = project(a+dx, b+dy, z+dz)
                        sh.body.append(f'<path d="M{_pts([p])}L{_pts([q])}" stroke="{color}" stroke-width="{_f(width*11)}" stroke-linecap="round"/>')
                sh.body.append('</g></g></g>')


def vehicles() -> str:
    sh = Sheet('vehicles')
    transport_slots, _ = _blender_transport_frames()
    for style in range(STYLE_COUNT):
        for fi, (family, color) in enumerate(VEHICLE_FAMILIES):
            if style:
                paint = VEHICLE_PAINT[(style + fi * 3) % len(VEHICLE_PAINT)]
                color = paint if fi < 5 else mix(color, paint, .18 + .06 * (style % 4))
            for orientation in range(4):
                slot = (style * len(VEHICLE_FAMILIES) + fi) * 4 + orientation
                x, y = slot_origin(sh.name, slot)
                c = Canvas(sh, x + 40, y + 43)
                sh.body.append(sh.slot(x, y, 80, 64))
                if family in transport_slots or (family in _BLENDER_FLEET_NAMES and style in _BLENDER_FLEET_STYLES):
                    draw_blender_fleet_frame(c, family, orientation, style)
                else:
                    draw_vehicle(c, 0.0, 0.0, orientation, family, color, style=style)
                sh.body.append('</g>')
    _street_actors(sh)
    return sh.svg()


def build_svg_sheet(name: str) -> str:
    builders = {'terrain': terrain, 'roads': roads, 'buildings': buildings, 'construction': construction, 'civic': civic,
                'utilities': utilities, 'vegetation': vegetation, 'vehicles': vehicles}
    if name not in builders:
        raise KeyError(name)
    return builders[name]()
