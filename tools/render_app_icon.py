#!/usr/bin/env python3
"""Render the desktop application icon (build-resources/icon.png, 512x512) from original vector art.

The icon reuses the isometric toolkit in isometric_art.py so it matches the in-game style.
The PNG is a generated build input for electron-builder and is not committed.
"""
from __future__ import annotations

import argparse
import os
from pathlib import Path

import isometric_art as art

ROOT = Path(__file__).resolve().parents[1]
OUTPUT = ROOT / 'build-resources' / 'icon.png'
SIZE = 512
LOGICAL = 256


class IconSheet(art.Sheet):
    def svg(self) -> str:  # type: ignore[override]
        scale = SIZE / LOGICAL
        return (f'<svg xmlns="http://www.w3.org/2000/svg" width="{SIZE}" height="{SIZE}" viewBox="0 0 {SIZE} {SIZE}">'
                f'<defs>{"".join(self.defs.values())}'
                '<linearGradient id="iconbg" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#2b4f63"/>'
                '<stop offset="1" stop-color="#14232c"/></linearGradient></defs>'
                f'<rect x="16" y="16" width="{SIZE - 32}" height="{SIZE - 32}" rx="96" fill="url(#iconbg)"/>'
                f'<g transform="scale({scale})">' + ''.join(self.body) + '</g></svg>')


def build_icon_svg() -> str:
    sheet = IconSheet('buildings')
    c = art.Canvas(sheet, 128, 150)
    pal = art.PAL
    # ground plate
    c.box(-0.85, -0.85, 0.85, 0.85, -10, 0, '#6f8a5e', top='#86a272', outline=0.3, material='none')
    c.ground(-0.85, 0.12, 0.85, 0.36, pal['asphalt'])
    c.line((-0.85, 0.24, 0), (0.85, 0.24, 0), pal['lane_yellow'], 1.6, 0.9, dash='6 5')
    # back tower (glass)
    c.shadow(-0.62, -0.62, -0.12, -0.12, 150)
    c.box(-0.62, -0.62, -0.12, -0.12, 0, 150, pal['glass_blue'])
    c.curtain('L', -0.12, -0.62, -0.12, 0, 150, pal['glass_blue'], 15, 5, '#3c5566')
    c.curtain('R', -0.12, -0.62, -0.12, 0, 150, pal['glass_blue'], 15, 5, '#3c5566')
    c.flat_roof(-0.62, -0.62, -0.12, -0.12, 150, '#b9c0c2', 0.0)
    c.line((-0.37, -0.37, 150), (-0.37, -0.37, 172), '#d9dddd', 2.2)
    # brick mid-rise
    c.box(0.0, -0.68, 0.56, -0.12, 0, 92, pal['brick'])
    c.windows('L', -0.12, 0.0, 0.56, 0, 92, 18.4, 4, '#4f6875', 0.5, 0.55, sill=pal['trim'])
    c.windows('R', 0.56, -0.68, -0.12, 0, 92, 18.4, 4, '#4f6875', 0.5, 0.55, sill=pal['trim'])
    c.box(-0.01, -0.69, 0.57, -0.11, 88, 94, pal['stone'], material='none')
    c.flat_roof(0.0, -0.68, 0.56, -0.12, 94, pal['roof_dark'], 0.0)
    # house and tree in front
    c.box(-0.66, 0.48, -0.2, 0.8, 0, 26, pal['siding_cream'])
    c.windows('L', 0.8, -0.66, -0.2, 0, 26, 26, 2, hfrac=0.45, sill=pal['trim'])
    c.gable_x(-0.66, 0.48, -0.2, 0.8, 26, 20, pal['roof_red'], pal['siding_cream'])
    c.tree(0.45, 0.62, 1.6, 'oak', 4)
    return sheet.svg()


def main() -> int:
    parser = argparse.ArgumentParser(description='Render the Civic Foundry desktop icon.')
    parser.add_argument('--svg', action='store_true', help='print the icon SVG instead of rendering the PNG')
    args = parser.parse_args()
    svg = build_icon_svg()
    if args.svg:
        print(svg)
        return 0
    from playwright.sync_api import sync_playwright

    OUTPUT.parent.mkdir(parents=True, exist_ok=True)
    executable = os.environ.get('CIVIC_FOUNDRY_CHROMIUM')
    with sync_playwright() as playwright:
        browser = playwright.chromium.launch(headless=True, **({'executable_path': executable} if executable else {}))
        try:
            page = browser.new_page(viewport={'width': SIZE, 'height': SIZE})
            page.set_content('<!doctype html><html><head><style>html,body{margin:0;background:transparent}svg{display:block}'
                             '</style></head><body>' + svg + '</body></html>', wait_until='load')
            page.locator('svg').screenshot(path=str(OUTPUT), omit_background=True)
        finally:
            browser.close()
    print(f'rendered {OUTPUT.relative_to(ROOT)}')
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
