"""The 3D view: opens cities, draws them, finds what is clicked and says when it cannot run.

`npm run build:view` makes the page. The graphics card is emulated, so this says nothing about speed.
"""

from __future__ import annotations

import base64
import io
import json
import mimetypes
import os
from pathlib import Path
from urllib.parse import urlparse

from PIL import Image, ImageChops, ImageStat
from playwright.sync_api import expect, sync_playwright

from rust_game import CARD, OFF_SCREEN, WITHOUT_SWIZZLE
from rust_game import CARD_ORIGIN as ORIGIN

ROOT = Path(__file__).resolve().parents[2]
GAME = Path(os.environ.get("CIVIC_FOUNDRY_GAME", ROOT / "dist")).resolve()
OUTPUT = ROOT / "test-artifacts" / "view"
SIZE = {"width": 640, "height": 360}
# Read back, so that it does not depend on how the browser shows the page.
PICTURE = """async (seconds) => {
  const pixels = new Uint8ClampedArray(await window.__cityView.picture(seconds));
  const { width, height } = document.querySelector("canvas");
  const canvas = new OffscreenCanvas(width, height);
  canvas.getContext("2d").putImageData(new ImageData(pixels, width, height), 0, 0);
  const bytes = new Uint8Array(await (await canvas.convertToBlob()).arrayBuffer());
  let text = "";
  for (const it of bytes) text += String.fromCharCode(it);
  return btoa(text);
}"""


def serve(route) -> None:
    path = GAME / urlparse(route.request.url).path.lstrip("/")
    path = (path / "index.html" if path.is_dir() else path).resolve()
    if GAME not in path.parents or not path.is_file():
        route.fulfill(status=404, body="not found")
        return
    kind = "application/wasm" if path.suffix == ".wasm" else mimetypes.guess_type(path.name)[0]
    route.fulfill(
        status=200, body=path.read_bytes(), content_type=kind or "application/octet-stream",
    )


class View:
    """The page and `window.__cityView` on it."""

    def __init__(self, page) -> None:
        self.page = page

    def call(self, method: str, *values):
        result = self.page.evaluate(
            """([method, values]) => {
              const it = window.__cityView[method](...values);
              return ArrayBuffer.isView(it) ? [...it] : it;
            }""",
            [method, list(values)],
        )
        return result

    def picture(self, name: str, seconds: float = 3) -> Image.Image:
        data = base64.b64decode(self.page.evaluate(PICTURE, seconds))
        image = Image.open(io.BytesIO(data)).convert("RGB")
        image.save(OUTPUT / f"{name}.png")
        return image


def brightness(image: Image.Image) -> float:
    return ImageStat.Stat(image.convert("L")).mean[0]


def difference(a: Image.Image, b: Image.Image) -> float:
    return ImageStat.Stat(ImageChops.difference(a, b).convert("L")).mean[0]


def share(image: Image.Image, is_it) -> float:
    data = image.tobytes()
    pixels = list(zip(data[0::3], data[1::3], data[2::3]))
    return sum(map(is_it, pixels)) / len(pixels)


def town() -> str:
    lines = (ROOT / "engine/prism/game/tests/saves/towns.jsonl").read_text("utf-8").splitlines()
    return json.dumps(json.loads(lines[1])["save"])


def check_cells(view: View, columns: range, rows: range) -> None:
    """A click finds the cell that is drawn there."""
    found = 0
    for column in columns:
        for row in rows:
            place = view.call("find", column, row)
            if place and max(map(abs, place)) < 0.95:
                assert view.call("pick", *place) == [column, row], (column, row, place)
                found += 1
    assert found > 20, found


def check_pixels(view: View) -> None:
    """What is drawn at a cell is what the city has there: streets are gray and meadows green."""
    save = json.loads(town())
    streets = {(it["x"], it["y"]): it["type"] for it in save["roads"]["cells"]}
    used = {(it["x"], it["y"]) for it in save["zoning"]["cells"]}
    view.call("open_save", town())
    view.call("set_hour", 12)
    view.call("turn", 0, 2)
    image = view.picture("town-above")
    gray, green = [], []
    for column in range(save["terrain"]["width"]):
        for row in range(save["terrain"]["height"]):
            place = view.call("find", column, row)
            if not place or max(map(abs, place)) > 0.95 or (column, row) in used:
                continue
            at = ((place[0] + 1) / 2 * image.width, (1 - place[1]) / 2 * image.height)
            red, middle, blue = image.getpixel((int(at[0]), int(at[1])))
            kind = streets.get((column, row))
            if kind == "local":
                gray.append(max(red, middle, blue) - min(red, middle, blue) < 40)
            elif kind is None:
                # Also in the shade of a building.
                green.append(middle > blue * 1.15)
    assert len(gray) > 10 and len(green) > 10, (len(gray), len(green))
    assert sum(gray) / len(gray) > 0.8, f"{sum(gray)} of {len(gray)} streets are gray"
    assert sum(green) / len(green) > 0.8, f"{sum(green)} of {len(green)} meadows are green"


def check_starter(view: View) -> None:
    standing, _, models, *_ = view.call("numbers")
    assert standing > 1000 and 20 < models < 300, (standing, models)
    view.call("set_hour", 14)
    day = view.picture("starter")
    grass = share(day, lambda it: it[1] > it[0] > it[2])
    assert grass > 0.4, f"only {grass:.0%} looks like land"
    assert difference(day, view.picture("starter-again")) == 0, "the same city looks different"
    view.call("turn", 0.8, 0.9)
    assert difference(day, view.picture("starter-turned")) > 5
    view.call("look_at", 12, 40)
    check_cells(view, range(8, 17), range(36, 45))
    view.call("set_hour", 23)
    night = view.picture("starter-night")
    view.call("set_hour", 14)
    assert brightness(night) < 0.5 * brightness(view.picture("starter-later"))


def check_water(view: View) -> None:
    """Waves move while the hills rest, and water has the color of the sky."""
    view.call("open_valley")
    for method, *values in (
        ("set_hour", 15), ("zoom", 0.4, 0, 0), ("look_at", 4, 40), ("turn", 1.2, -0.15),
    ):
        view.call(method, *values)

    def parts(name: str, seconds: float = 3) -> list[Image.Image]:
        image = view.picture(name, seconds)
        boxes = [(0.58, 0.6, 0.68, 0.85), (0.08, 0.2, 0.25, 0.4)]
        width, height = image.size
        return [
            image.crop((int(a * width), int(b * height), int(c * width), int(d * height)))
            for a, b, c, d in boxes
        ]

    (river, hills), (later, same) = parts("river"), parts("river-later", 5)
    red, green, blue = ImageStat.Stat(river).mean
    assert blue > 1.3 * red, (red, green, blue)
    assert difference(river, later) > 4 * difference(hills, same), "the water stands still"
    view.call("set_hour", 18)
    evening = ImageStat.Stat(parts("river-evening")[0]).mean
    assert evening[2] / evening[0] < 0.85 * blue / red, "the evening is not on the water"


def check_bridge(view: View) -> None:
    """The river of the valley is on both sides of the street that crosses it."""
    view.call("open_valley")
    for method, *values in (
        ("set_hour", 14), ("zoom", 0.45, 0, 0), ("look_at", 45, 46), ("turn", 1.2, -0.15),
    ):
        view.call(method, *values)
    image = view.picture("bridge")

    def is_blue(x: float, y: float) -> bool:
        box = (x - 0.02, y - 0.015, x + 0.02, y + 0.015)
        part = image.crop(tuple(int(at * size) for at, size in zip(box, image.size * 2)))
        red, _, blue = ImageStat.Stat(part).mean
        return blue > 1.25 * red

    assert [is_blue(0.38, 0.73), is_blue(0.54, 0.51), is_blue(0.61, 0.43)] == [True, False, True]


def check_grass(view: View) -> None:
    """Near the camera, blades of grass stand on meadows and move in the wind, not on streets."""
    view.call("open_starter")
    view.call("set_hour", 15)
    view.call("zoom", 0.05, 0, 0)
    view.call("turn", 0, -0.25)

    def parts(name: str, seconds: float = 3) -> list[Image.Image]:
        image = view.picture(name, seconds)
        width, height = image.size
        boxes = [(0.75, 0.3, 0.98, 0.42), (0.55, 0.7, 0.75, 0.95)]
        return [
            image.crop((int(a * width), int(b * height), int(c * width), int(d * height)))
            for a, b, c, d in boxes
        ]

    (meadow, street), (later, same) = parts("grass"), parts("grass-later", 4)
    red, green, blue = ImageStat.Stat(meadow).mean
    assert green > 1.1 * red and green > 1.5 * blue, (red, green, blue)
    assert difference(meadow, later) > 3, difference(meadow, later)
    assert difference(meadow, later) > 5 * difference(street, same), "the street moves"


def check_sky(view: View) -> None:
    """There is a sun, and at night a moon on the other side and stars."""
    view.call("open_starter")
    view.call("set_hour", 17.3)
    view.call("turn", 1.2, -2)

    def sky(name: str) -> Image.Image:
        image = view.picture(name)
        return image.crop((0, 0, image.width, image.height // 5))

    def is_white(it) -> bool:
        return min(it) > 235

    evening = sky("sky-evening")
    assert 0.0005 < share(evening, is_white) < 0.05, share(evening, is_white)
    view.call("set_hour", 21)
    night = sky("sky-night")
    middle = ImageStat.Stat(night).median
    stars = share(night, lambda it: it[2] > middle[2] + 50)
    assert 0.0002 < stars < 0.05 and brightness(night) < 80, (stars, brightness(night))
    # Little is left of the evening on the side where the moon rises.
    view.call("set_hour", 18.55)
    west = ImageStat.Stat(sky("sky-west")).mean
    view.call("turn", 2.6, 0)
    east = ImageStat.Stat(sky("sky-east")).mean
    assert west[0] > 1.1 * east[0], (west, east)
    view.call("set_hour", 14)


def check_page(view: View) -> None:
    page = view.page
    say = page.locator("#say")
    view.call("open_starter")
    starter = view.picture("starter-anew")
    page.get_by_role("button", name="Mountain Valley").click()
    expect(say).to_contain_text("Drag to move")
    valley = view.picture("valley")
    assert difference(starter, valley) > 5, "the button opened nothing"
    assert ImageStat.Stat(valley.convert("L")).stddev[0] > 10, "the picture is empty"

    page.get_by_role("button", name="My saved city").click()
    expect(say).to_contain_text("no saved city")
    page.locator("#file").set_input_files(
        {"name": "city.json", "mimeType": "application/json", "buffer": town().encode()},
    )
    expect(say).to_contain_text("Drag to move")
    before = view.call("numbers")
    assert before[0] < 200, before
    view.call("zoom", 0.4, 0, 0)
    first = view.picture("town")
    page.locator("#file").set_input_files(
        {"name": "city.json", "mimeType": "application/json", "buffer": b'{"version": 1}'},
    )
    expect(say).to_contain_text("cannot be opened")
    assert difference(first, view.picture("town-after")) == 0, "a bad file changed the city"
    # New buildings are added to those on the card. That must look like a city opened with them.
    models = view.call("numbers")[2]
    for _ in range(12):
        view.call("run", 25)
    assert view.call("numbers")[5] == before[5] + 300
    assert view.call("numbers")[2] > models, "nothing new was built"
    grown = view.picture("town-grown")
    assert difference(first, grown) > 0.1, "nothing new is drawn"
    view.call("open_save", town())
    view.call("run", 300)
    view.call("zoom", 0.4, 0, 0)
    assert difference(grown, view.picture("town-at-once")) < 0.01

    # Dragging moves the city with the pointer. This cell is beside the panel, not under it.
    cell = (9, 7)
    x, y = view.call("find", *cell)
    start = ((x + 1) / 2 * SIZE["width"], (1 - y) / 2 * SIZE["height"])
    page.mouse.move(*start)
    page.mouse.down()
    page.mouse.move(start[0] + 64, start[1], steps=4)
    page.mouse.up()
    now = view.call("find", *cell)
    assert abs(now[0] - x - 0.2) < 0.01 and abs(now[1] - y) < 0.01, ((x, y), now)


def main() -> None:
    assert (GAME / "view" / "index.html").is_file(), "run npm run build:view first"
    OUTPUT.mkdir(parents=True, exist_ok=True)
    chromium = os.environ.get("CIVIC_FOUNDRY_CHROMIUM")
    with sync_playwright() as playwright:
        browser = playwright.chromium.launch(executable_path=chromium, args=CARD)
        errors: list[str] = []

        def open_page(query: str):
            page = browser.new_page(viewport=SIZE)
            page.add_init_script(WITHOUT_SWIZZLE + OFF_SCREEN)
            page.route("**/*", serve)
            page.on("pageerror", lambda it: errors.append(str(it)))
            page.on("console", lambda it: errors.append(it.text) if it.type == "error" else None)
            return page, f"{ORIGIN}/view/{query}"

        page, address = open_page("?still")
        page.goto(address)
        expect(page.locator("#say")).not_to_contain_text("Building", timeout=60_000)
        expect(page.locator("#say")).to_contain_text("Drag to move")
        view = View(page)
        check_starter(view)
        check_water(view)
        check_bridge(view)
        check_grass(view)
        check_sky(view)
        check_page(view)
        check_pixels(view)
        page.close()

        # The page draws by itself, and says how fast.
        page, address = open_page("")
        page.goto(address)
        expect(page.locator("#say")).to_contain_text("Drag to move", timeout=60_000)
        page.wait_for_function("window.__cityView?.numbers()[4] > 0", timeout=60_000)
        # Keys work right after a control was used, too.
        page.locator("#own-hour").check()
        view = View(page)
        before = view.call("find", 60, 36)
        page.keyboard.down("d")
        page.wait_for_function(
            "x => Math.abs(window.__cityView.find(60, 36)[0] - x) > 0.05", arg=before[0],
        )
        page.keyboard.up("d")
        assert not view.call("is_lost")
        page.close()

        page, address = open_page("")
        page.add_init_script("Object.defineProperty(navigator, 'gpu', { value: undefined })")
        page.goto(address)
        expect(page.locator("#say")).to_contain_text("needs WebGPU")
        expect(page.locator("#tools")).to_be_hidden()
        browser.close()
        assert not errors, errors
    print("RUST_VIEW_SMOKE_PASS")


if __name__ == "__main__":
    main()
