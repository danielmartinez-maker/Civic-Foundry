#!/usr/bin/env python3
from __future__ import annotations

import argparse
import os
import sys
from io import BytesIO
from pathlib import Path
from xml.etree import ElementTree

from isometric_art import ATLAS_LAYOUT, DIMS as SHEETS, STYLE_COUNT, build_svg_sheet

ROOT = Path(__file__).resolve().parents[1]
SOURCE = ROOT / 'assets' / 'source'
OUTPUT = ROOT / 'dist' / 'assets' / 'atlases'
# Rendered sheets in assets/rendered took their place in the game, so builds leave them out.
RETIRED = frozenset({'buildings', 'construction', 'civic', 'vegetation'})
SVG_NS = 'http://www.w3.org/2000/svg'
ElementTree.register_namespace('', SVG_NS)


def _parse_svg(name: str, svg: str, kind: str) -> tuple[ElementTree.Element | None, list[str]]:
    errors: list[str] = []
    if '<!doctype' in svg.lower() or '<!entity' in svg.lower():
        errors.append(f'{kind} {name} must not contain DTD or entity declarations')
    try:
        root = ElementTree.fromstring(svg)
    except ElementTree.ParseError as exc:
        return None, [*errors, f'{kind} {name} is not valid SVG XML: {exc}']
    if root.tag != f'{{{SVG_NS}}}svg':
        errors.append(f'{kind} {name} must have a namespaced SVG root')
        return root, errors

    expected = SHEETS[name]
    dimensions = (root.get('width'), root.get('height'))
    if dimensions != tuple(str(value) for value in expected):
        errors.append(f'{kind} {name} dimensions {dimensions} != expected {expected}')
    if root.get('viewBox') != f'0 0 {expected[0]} {expected[1]}':
        errors.append(f'{kind} {name} viewBox must match 0 0 {expected[0]} {expected[1]}')

    forbidden = {'script', 'foreignObject', 'image', 'use', 'animate', 'animateMotion',
                 'animateTransform', 'set'}
    for element in root.iter():
        tag = element.tag.rsplit('}', 1)[-1]
        if tag in forbidden:
            errors.append(f'{kind} {name} contains forbidden SVG element {tag}')
        for value in (element.text, element.tail):
            if value:
                normal_text = ''.join(value.lower().split())
                if ('http://' in normal_text or 'https://' in normal_text
                        or any(f'url({scheme}' in normal_text for scheme in ('data:', 'javascript:', '//'))):
                    errors.append(f'{kind} {name} contains external or linked SVG content')
        for key, value in element.attrib.items():
            attr = key.rsplit('}', 1)[-1]
            normal = ''.join(value.lower().split())
            if (attr in ('href', 'src')
                    or normal.startswith(('http:', 'https:', 'data:', 'javascript:', '//'))
                    or 'http://' in normal or 'https://' in normal
                    or any(f'url({scheme}' in normal for scheme in ('data:', 'javascript:', '//'))):
                errors.append(f'{kind} {name} contains external or linked SVG content')
    return root, errors


def validate_source_svg(name: str, svg: str) -> list[str]:
    """Validate checked-in contract documents without loading external resources."""
    _, errors = _parse_svg(name, svg, 'source')
    return errors


def validate_generated_svg(name: str, svg: str) -> list[str]:
    """Verify every procedural frame is in its intended, clip-bound atlas cell."""
    root, errors = _parse_svg(name, svg, 'generated')
    if root is None or root.tag != f'{{{SVG_NS}}}svg':
        return errors

    columns, frame_width, frame_height, frames = ATLAS_LAYOUT[name]
    expected_count = frames * STYLE_COUNT
    children = list(root)
    if not children or children[0].tag != f'{{{SVG_NS}}}defs':
        errors.append(f'generated {name} must begin with SVG defs')
        return errors
    defs, sprites = children[0], children[1:]
    if len(sprites) != expected_count:
        errors.append(f'generated {name}: expected {expected_count} sprite groups, got {len(sprites)}')

    # Terrain uses one shared diamond clip, translated into each logical frame.
    # Other sheets use one pixel-aligned rectangular clip for each sprite slot.
    if name == 'terrain':
        terrain_clip = defs.find(f'{{{SVG_NS}}}clipPath[@id="tile"]')
        diamond = terrain_clip.find(f'{{{SVG_NS}}}polygon') if terrain_clip is not None else None
        if diamond is None or diamond.get('points') != '64,0 128,32 64,64 0,32':
            errors.append('generated terrain: shared diamond clip has invalid geometry')
        for index, sprite in enumerate(sprites):
            x = index % columns * frame_width
            y = index // columns * frame_height
            children = list(sprite)
            if (sprite.tag != f'{{{SVG_NS}}}g'
                    or sprite.get('transform') != f'translate({x},{y})'
                    or len(children) != 1
                    or children[0].tag != f'{{{SVG_NS}}}g'
                    or children[0].get('clip-path') != 'url(#tile)'):
                errors.append(f'generated terrain: slot {index} must use translated diamond clip')
        return errors

    clip_by_id: dict[str, ElementTree.Element] = {}
    for clip in defs.findall(f'{{{SVG_NS}}}clipPath'):
        clip_id = clip.get('id', '')
        if clip_id.startswith('slot'):
            if clip_id in clip_by_id:
                errors.append(f'generated {name}: duplicate clip region {clip_id}')
            clip_by_id[clip_id] = clip

    for index, sprite in enumerate(sprites):
        x = index % columns * frame_width
        y = index // columns * frame_height
        clip_id = f'slot{x}_{y}'
        if sprite.tag != f'{{{SVG_NS}}}g' or sprite.get('clip-path') != f'url(#{clip_id})':
            errors.append(f'generated {name}: slot {index} must use clip {clip_id}')
        clip = clip_by_id.get(clip_id)
        rect = clip.find(f'{{{SVG_NS}}}rect') if clip is not None else None
        if rect is None:
            errors.append(f'generated {name}: missing rectangular clip {clip_id}')
        elif (rect.get('x'), rect.get('y'), rect.get('width'), rect.get('height')) != (
                str(x), str(y), str(frame_width), str(frame_height)):
            errors.append(f'generated {name}: invalid geometry for clip {clip_id}')

    if len(clip_by_id) != expected_count:
        errors.append(f'generated {name}: expected {expected_count} slot clips, got {len(clip_by_id)}')
    return errors


def check_sources() -> list[str]:
    errors: list[str] = []
    for name in SHEETS:
        path = SOURCE / f'{name}.svg'
        if not path.is_file():
            errors.append(f'missing source atlas contract: {path.relative_to(ROOT)}')
            continue
        errors.extend(validate_source_svg(name, path.read_text(encoding='utf-8')))
        generated = build_svg_sheet(name)
        errors.extend(validate_generated_svg(name, generated))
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


def render(output: Path = OUTPUT) -> None:
    try:
        from PIL import Image
        from playwright.sync_api import sync_playwright
    except ImportError as exc:
        raise SystemExit('Pillow and Python Playwright are required for atlas rasterization.') from exc

    output.mkdir(parents=True, exist_ok=True)
    with sync_playwright() as playwright:
        executable = os.environ.get('CIVIC_FOUNDRY_CHROMIUM')
        browser = playwright.chromium.launch(headless=True, **({'executable_path': executable} if executable else {}))
        try:
            page = browser.new_page()
            for name, (width, height) in SHEETS.items():
                if name in RETIRED:
                    continue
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
                packed.save(output / f'{name}.png')
        finally:
            browser.close()


def main() -> int:
    parser = argparse.ArgumentParser(description='Validate or rasterize Civic Foundry isometric atlas sources.')
    parser.add_argument('--check', action='store_true', help='validate source contracts without launching Chromium')
    parser.add_argument('--output-dir', type=Path, default=OUTPUT, help='directory for the rendered PNG atlases')
    args = parser.parse_args()
    errors = check_sources()
    if errors:
        for error in errors:
            print(f'ERROR: {error}', file=sys.stderr)
        return 1
    if args.check:
        print(f'validated {len(SHEETS)} isometric atlas contracts and procedural source sheets')
        return 0
    render(args.output_dir)
    print(f'rendered {len(SHEETS) - len(RETIRED)} PNG atlases to {args.output_dir}')
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
