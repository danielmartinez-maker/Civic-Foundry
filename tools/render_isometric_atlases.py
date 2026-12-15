#!/usr/bin/env python3
from __future__ import annotations

import argparse
import os
import re
import sys
from io import BytesIO
from pathlib import Path
from xml.etree import ElementTree

from isometric_art import ATLAS_LAYOUT, DIMS as SHEETS, STYLE_COUNT, build_svg_sheet

ROOT = Path(__file__).resolve().parents[1]
SOURCE = ROOT / 'assets' / 'source'
OUTPUT = ROOT / 'dist' / 'assets' / 'atlases'
SVG_NS = 'http://www.w3.org/2000/svg'
ElementTree.register_namespace('', SVG_NS)
DIMENSION_RE = re.compile(r'<svg\b[^>]*\bwidth=["\'](\d+)["\'][^>]*\bheight=["\'](\d+)["\']', re.IGNORECASE)


def check_sources() -> list[str]:
    errors: list[str] = []
    for name, expected in SHEETS.items():
        path = SOURCE / f'{name}.svg'
        if not path.is_file():
            errors.append(f'missing source atlas contract: {path.relative_to(ROOT)}')
            continue
        text = path.read_text(encoding='utf-8')
        match = DIMENSION_RE.search(text)
        if not match:
            errors.append(f'{path.relative_to(ROOT)} must declare numeric root width and height')
            continue
        actual = (int(match.group(1)), int(match.group(2)))
        if actual != expected:
            errors.append(f'{path.relative_to(ROOT)} dimensions {actual} != expected {expected}')
        if 'https://' in text or 'http://' in text.replace('http://www.w3.org/2000/svg', ''):
            errors.append(f'{path.relative_to(ROOT)} may not reference remote resources')
        generated = build_svg_sheet(name)
        gmatch = DIMENSION_RE.search(generated)
        if not gmatch or (int(gmatch.group(1)), int(gmatch.group(2))) != expected:
            errors.append(f'generated {name} atlas dimensions do not match {expected}')
    return errors


def raster_band(page, svg: str, width: int, height: int) -> bytes:
    page.set_viewport_size({'width': width, 'height': height})
    page.set_content(
        '<!doctype html><html><head><style>'
        'html,body{margin:0;padding:0;background:transparent;overflow:hidden}svg{display:block}'
        '</style></head><body>' + svg + '</body></html>',
        wait_until='load',
    )
    box = page.locator('svg').bounding_box()
    if not box or round(box['width']) != width or round(box['height']) != height:
        raise RuntimeError(f'raster dimensions do not match {width}x{height}')
    return page.screenshot(omit_background=True, timeout=90_000)


def render() -> None:
    try:
        from PIL import Image
        from playwright.sync_api import sync_playwright
    except ImportError as exc:
        raise SystemExit('Pillow and Python Playwright are required for atlas rasterization.') from exc

    OUTPUT.mkdir(parents=True, exist_ok=True)
    with sync_playwright() as playwright:
        executable = os.environ.get('CIVIC_FOUNDRY_CHROMIUM')
        browser = playwright.chromium.launch(headless=True, **({'executable_path': executable} if executable else {}))
        try:
            page = browser.new_page()
            for name, (width, height) in SHEETS.items():
                columns, _, tile_height, frames = ATLAS_LAYOUT[name]
                root = ElementTree.fromstring(build_svg_sheet(name))
                defs, *sprites = root
                if len(sprites) != frames * STYLE_COUNT or defs.tag != f'{{{SVG_NS}}}defs':
                    raise RuntimeError(f'{name}: expected one SVG group per atlas frame')
                shared_defs = ElementTree.tostring(defs, encoding='unicode')
                packed = Image.new('RGBA', (width, height))
                # Render two rows at a time so a 4K sheet of vector structures
                # stays within Chromium's practical frame/screenshot budget.
                rows_per_band = 2
                for row in range(0, height // tile_height, rows_per_band):
                    y = row * tile_height
                    band_height = min(rows_per_band * tile_height, height - y)
                    body = ''.join(ElementTree.tostring(sprite, encoding='unicode')
                                   for sprite in sprites[row * columns:(row + rows_per_band) * columns])
                    svg = (f'<svg xmlns="{SVG_NS}" width="{width}" height="{band_height}" '
                           f'viewBox="0 {y} {width} {band_height}">{shared_defs}{body}</svg>')
                    with Image.open(BytesIO(raster_band(page, svg, width, band_height))) as band:
                        packed.paste(band, (0, y))
                packed.save(OUTPUT / f'{name}.png')
        finally:
            browser.close()


def main() -> int:
    parser = argparse.ArgumentParser(description='Validate or rasterize Civic Foundry isometric atlas sources.')
    parser.add_argument('--check', action='store_true', help='validate source contracts without launching Chromium')
    args = parser.parse_args()
    errors = check_sources()
    if errors:
        for error in errors:
            print(f'ERROR: {error}', file=sys.stderr)
        return 1
    if args.check:
        print(f'validated {len(SHEETS)} isometric atlas contracts and procedural source sheets')
        return 0
    render()
    print(f'rendered {len(SHEETS)} PNG atlases to {OUTPUT.relative_to(ROOT)}')
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
