"""Building in 3D: every kind of tool with the pointer, the camera, layers, saves and the way back.

The graphics card is emulated, so this says nothing about speed.
"""

from __future__ import annotations

import base64
import json
import math

from PIL import Image, ImageChops, ImageStat
from playwright.sync_api import expect

from rust_game import ROOT, Game, open_game

OUTPUT = ROOT / "test-artifacts" / "solid"
IS_SOLID = "() => JSON.parse(window.__civicApp.state()).isSolid"
IS_FLAT = "() => !JSON.parse(window.__civicApp.state()).isSolid"
STANDS = "() => !JSON.parse(window.__civicApp.state()).solid.isFlying"


def shot(game: Game, name: str) -> Image.Image:
    """What the card drew, as large as the map on the page."""
    game.settle()
    it = game.page.evaluate("window.__drawn()")
    size, order = (it["width"], it["height"]), "BGRX" if it["isBlueFirst"] else "RGBX"
    data = base64.b64decode(it["bytes"])
    image = Image.frombytes("RGB", size, data, "raw", order, it["row"], 1)
    OUTPUT.mkdir(parents=True, exist_ok=True)
    image.save(OUTPUT / f"{name}.png")
    return image


def around(game: Game, image: Image.Image, cell: tuple[int, int]) -> Image.Image:
    box = game.page.get_by_test_id("world-canvas").bounding_box()
    x, y = game.on_page(*cell)
    x, y = x - box["x"], y - box["y"]
    return image.crop((int(x) - 6, int(y) - 4, int(x) + 6, int(y) + 4))


def difference(a: Image.Image, b: Image.Image) -> float:
    return max(ImageStat.Stat(ImageChops.difference(a, b)).mean)


def camera(game: Game) -> dict:
    return game.state()["solid"]


def drag(game: Game, start: tuple[int, int], end: tuple[int, int]) -> None:
    mouse = game.page.mouse
    mouse.move(*game.on_page(*start))
    mouse.down()
    mouse.move(*game.on_page(*end), steps=6)


def open_solid(game: Game) -> None:
    button = game.page.get_by_test_id("solid")
    button.click()
    game.page.wait_for_function(IS_SOLID, timeout=60_000)
    expect(button).to_have_attribute("aria-pressed", "true")
    expect(game.page.get_by_test_id("solid-canvas")).to_be_visible()
    game.settle()


def check_building(game: Game) -> None:
    """Roads, zones, buildings and the bulldozer do what they do on the flat map."""
    page = game.page
    plain = shot(game, "plain")
    page.get_by_test_id("tool-road-local").click()
    drag(game, (10, 12), (18, 12))
    marked = shot(game, "road-planned")
    assert difference(around(game, plain, (14, 12)), around(game, marked, (14, 12))) > 15
    assert not game.save()["roads"]["cells"], "nothing is built before the button is let go"
    page.keyboard.press("Escape")
    page.mouse.up()
    assert not game.save()["roads"]["cells"], "Escape cancels"

    funds = game.state()["funds"]
    drag(game, (10, 12), (18, 12))
    page.mouse.up()
    roads = {(it["x"], it["y"]) for it in game.save()["roads"]["cells"]}
    assert roads == {(x, 12) for x in range(10, 19)}, roads
    assert game.state()["funds"] < funds

    page.get_by_test_id("tool-zone-residential").click()
    drag(game, (11, 11), (14, 11))
    expect(page.locator("[data-tool-hint]")).to_contain_text("4 to zone")
    page.mouse.up()
    zones = {(it["x"], it["y"]) for it in game.save()["zoning"]["cells"]}
    assert zones == {(x, 11) for x in range(11, 15)}, zones
    page.mouse.move(5, 5)
    zoned = shot(game, "zoned")
    assert difference(around(game, plain, (12, 11)), around(game, zoned, (12, 11))) > 6

    page.get_by_test_id("tool-power").click()
    page.mouse.click(*game.on_page(12, 13))
    assert len(game.save()["utilities"]["facilities"]) == 1, game.notice()
    page.mouse.move(*game.on_page(16, 14))
    pointed = shot(game, "pointed")
    assert difference(around(game, zoned, (16, 14)), around(game, pointed, (16, 14))) > 3

    page.get_by_test_id("tool-inspect").click()
    page.mouse.click(*game.on_page(12, 13))
    assert game.state()["selected"] == {"x": 12, "y": 13}, game.state()["selected"]

    page.get_by_test_id("tool-bulldoze").click()
    page.mouse.click(*game.on_page(18, 12))
    page.mouse.click(*game.on_page(14, 11))
    save = game.save()
    assert (18, 12) not in {(it["x"], it["y"]) for it in save["roads"]["cells"]}, game.notice()
    assert (14, 11) not in {(it["x"], it["y"]) for it in save["zoning"]["cells"]}, game.notice()


def check_keyboard(game: Game) -> None:
    """Zones without a mouse go the way that the arrows point, also after a turn."""
    page = game.page
    page.get_by_test_id("tool-inspect").click()
    page.mouse.click(*game.on_page(16, 11))
    page.get_by_test_id("tool-zone-commercial").focus()
    page.keyboard.press("Enter")
    page.evaluate("document.querySelector('#world').focus()")
    page.keyboard.press("Shift+ArrowRight")
    page.keyboard.press("Enter")
    zones = {(it["x"], it["y"]): it["zone"] for it in game.save()["zoning"]["cells"]}
    assert zones.get((16, 11)) == zones.get((17, 11)) == "commercial", zones
    # Every other tool marks a cell, too.
    page.evaluate("document.querySelector('#world').focus()")
    page.keyboard.press("i")
    page.keyboard.press("Shift+ArrowRight")
    x, y = game.state()["marked"]
    page.keyboard.press("Enter")
    assert game.state()["selected"] == {"x": x, "y": y} != {"x": 17, "y": 11}
    page.keyboard.press("Escape")
    assert game.state()["marked"] is None


def check_camera(game: Game) -> None:
    page = game.page
    page.get_by_test_id("tool-inspect").click()
    page.evaluate("document.querySelector('#world').focus()")
    first = camera(game)
    page.keyboard.press("e")
    page.wait_for_function(STANDS)
    turned = camera(game)
    assert abs((turned["turn"] - first["turn"]) % 6.28319 - 1.5708) < 0.01, (first, turned)
    page.keyboard.press("q")
    page.wait_for_function(STANDS)
    assert abs(camera(game)["turn"] - first["turn"]) < 0.01
    page.keyboard.press("PageDown")
    assert camera(game)["tilt"] < first["tilt"]
    page.keyboard.press("ArrowRight")
    assert camera(game)["focus"] != first["focus"]

    at = game.on_page(14, 12)
    page.mouse.move(*at)
    page.mouse.wheel(0, -100)
    game.settle()
    assert camera(game)["distance"] < first["distance"]
    held = game.on_page(14, 12)
    assert abs(held[0] - at[0]) + abs(held[1] - at[1]) < 3, "zooming keeps what is pointed at"

    page.mouse.down(button="right")
    page.mouse.move(at[0] + 60, at[1] + 30, steps=4)
    page.mouse.up(button="right")
    held = game.on_page(14, 12)
    assert abs(held[0] - at[0] - 60) + abs(held[1] - at[1] - 30) < 4, (at, held)

    before = camera(game)
    page.keyboard.down("Shift")
    page.mouse.down(button="right")
    page.mouse.move(at[0], at[1], steps=4)
    page.mouse.up(button="right")
    page.keyboard.up("Shift")
    after = camera(game)
    assert after["turn"] != before["turn"] and after["focus"] == before["focus"], (before, after)
    page.keyboard.press("Home")
    page.wait_for_function(STANDS)
    assert camera(game)["focus"] == [16.0, 12.0], camera(game)


def check_frames(game: Game) -> None:
    """A city that stands still costs nothing."""
    game.settle()
    before = game.state()["frames"]
    game.settle()
    game.settle()
    assert game.state()["frames"] == before


def has_labels(game: Game) -> bool:
    return game.page.get_by_test_id("land-housing-overlay-canvas").evaluate(
        "it => it.width > 0 && it.getContext('2d').getImageData(0, 0, it.width, it.height)"
        ".data.some(Boolean)",
    )


def check_layers(game: Game) -> None:
    """Layers lie over the city in 3D, and nothing of them stays behind."""
    page = game.page
    towns = ROOT / "engine/prism/game/tests/saves/towns.jsonl"
    town = max(towns.read_text().splitlines(), key=len)
    game.load(json.loads(town)["save"])
    game.call("setSpeed", 0)
    # Layers always have this light, so that only they make a difference.
    page.get_by_test_id("daylight").select_option("always-day")
    page.evaluate("document.querySelector('#world').focus()")
    page.keyboard.press("Home")
    page.wait_for_function(STANDS)
    page.mouse.move(5, 5)
    buildings = game.save()["buildings"]["items"]
    # Those under construction have no values yet.
    lots = [(it["x"], it["y"]) for it in buildings if it["status"] != "construction"]
    before, plain = camera(game), shot(game, "layer-none")
    assert before["layerCells"] == before["layerCorners"] == 0, before

    def choose(layer: str, view: str) -> tuple[dict, Image.Image]:
        page.get_by_test_id(f"{layer}-overlay").select_option(view)
        image = shot(game, f"layer-{view}")
        now = camera(game)
        assert game.state()["isSolid"], view
        assert [now[it] for it in ("focus", "distance", "turn")] == [
            before[it] for it in ("focus", "distance", "turn")
        ], (view, before, now)
        return now, image

    for layer, view in (("traffic", "congestion"), ("transit", "routes")):
        numbers, image = choose(layer, view)
        assert numbers["layerCorners"] > 100 and not numbers["layerCells"], (view, numbers)
        assert difference(plain, image) > 0.2, view
    numbers, image = choose("service", "fire")
    assert numbers["layerCells"] > 5 and not numbers["layerCorners"], numbers
    assert difference(around(game, plain, lots[0]), around(game, image, lots[0])) > 30
    assert not has_labels(game)

    # Other colors, and stripes over the worst cells.
    page.get_by_test_id("layer-colors").select_option("clear")
    clear = shot(game, "layer-fire-clear")
    assert camera(game)["layerCorners"] > 0, "no stripes"
    assert difference(around(game, image, lots[0]), around(game, clear, lots[0])) > 10
    assert "Orange with stripes is worst" in page.locator("#overlay-legend").text_content()
    page.get_by_test_id("layer-colors").select_option("red-to-green")
    game.settle()
    assert not camera(game)["layerCorners"], "the stripes stayed"

    choose("land-housing", "occupancy")
    page.mouse.move(*game.on_page(*lots[0]))
    for _ in range(4):
        page.mouse.wheel(0, -100)
    game.settle()
    assert has_labels(game), "homes have no labels"
    page.locator(".clear-layer").click()
    game.settle()
    assert not has_labels(game), "the labels stayed"
    assert camera(game)["layerCells"] == camera(game)["layerCorners"] == 0

    page.get_by_test_id("urban-fabric-overlay").select_option("cadastre")
    page.get_by_test_id("tool-inspect").click()
    page.mouse.click(*game.on_page(*lots[0]))
    game.settle()
    assert camera(game)["layerCorners"] > 0, "the parcel has no edge"
    page.locator(".clear-layer").click()
    game.settle()
    assert camera(game)["layerCorners"] == 0
    page.get_by_test_id("daylight").select_option("day-and-night")


def check_traffic(game: Game) -> None:
    """Vehicles go on between two ticks, and stay where they are during a pause."""
    game.call("setSpeed", 0)
    # An emulated card needs long for a large picture.
    game.page.set_viewport_size({"width": 800, "height": 500})
    game.step(20)
    # Only after one more tick is it known where vehicles come from.
    game.step(1)
    # A tick takes a second, and at least four pictures.
    game.call("setSpeed", 0.1)
    samples = game.page.evaluate(
        """async () => {
          const samples = [];
          const start = performance.now();
          const passed = () => performance.now() - start;
          // Some pairs of pictures are of two ticks. A slow machine needs longer than seven
          // seconds for enough others.
          while (passed() < 7000 || (samples.length < 10 && passed() < 60000)) {
            await new Promise(done => requestAnimationFrame(done));
            const state = JSON.parse(window.__civicApp.state());
            samples.push([state.tick, state.solid.vehicles]);
          }
          return samples;
        }"""
    )
    # The city can be heard here too.
    game.page.get_by_test_id("volume").select_option("quiet")
    game.page.wait_for_function(
        "() => JSON.parse(window.__civicApp.state()).sound.voices.traffic.volume > 0"
    )
    game.page.get_by_test_id("volume").select_option("off")
    game.call("setSpeed", 0)
    assert len(samples) >= 10, f"only {len(samples)} pictures in a minute"
    between, longest = 0, 0.0
    for (tick, before), (next_tick, after) in zip(samples, samples[1:]):
        for name in before.keys() & after.keys():
            (x, y), (next_x, next_y) = before[name], after[name]
            step = math.hypot(next_x - x, next_y - y)
            between += tick == next_tick and step > 0
            # Farther away, it is on another trip.
            longest = max(longest, step if step < 1.5 else 0.0)
    assert between > 10, (between, len(samples))
    print(f"vehicles: {len(samples)} pictures, {between} steps, longest {longest:.2f}")
    game.settle()
    stands = camera(game)["vehicles"]
    game.settle()
    assert stands and camera(game)["vehicles"] == stands, "vehicles go on during a pause"


def check_saves(game: Game) -> None:
    page = game.page
    page.get_by_test_id("save").click()
    expect(page.locator("#notification")).to_contain_text("City saved")
    saved = game.save()
    game.open_plain(48, 24, seed=9, funds=1_000)
    assert game.state()["isSolid"] and game.on_page(24, 12)
    page.get_by_test_id("load").click()
    expect(page.locator("#notification")).to_contain_text("City loaded")
    loaded = game.save()
    assert loaded["roads"] == saved["roads"] and loaded["zoning"] == saved["zoning"]


def check_return(game: Game) -> None:
    """Both maps show the same place from the same side."""
    page = game.page
    game.call("lookAt", 20, 8)
    page.evaluate("document.querySelector('#world').focus()")
    page.keyboard.press("e")
    page.wait_for_function(STANDS)
    page.get_by_test_id("solid").click()
    page.wait_for_function(IS_FLAT)
    game.settle()
    assert game.state()["turn"] == 1, game.state()["turn"]
    box = page.get_by_test_id("world-canvas").bounding_box()
    middle = (box["x"] + box["width"] / 2, box["y"] + box["height"] / 2)
    at = game.on_page(20, 8)
    assert abs(at[0] - middle[0]) + abs(at[1] - middle[1]) < 40, (at, middle)
    distance = camera(game)["distance"]
    open_solid(game)
    assert abs(camera(game)["distance"] / distance - 1) < 0.02
    assert abs(camera(game)["focus"][0] - 20) + abs(camera(game)["focus"][1] - 8) < 1.1


def check_edge(game: Game) -> None:
    """Also the last cell of the map is the same place on both maps."""
    page = game.page
    page.evaluate("document.querySelector('#world').focus()")
    for _ in range(40):
        page.keyboard.press("ArrowRight")
    focus = camera(game)["focus"]
    page.get_by_test_id("solid").click()
    page.wait_for_function(IS_FLAT)
    box = page.get_by_test_id("world-canvas").bounding_box()
    at = game.on_page(round(focus[0]), round(focus[1]))
    middle = (box["x"] + box["width"] / 2, box["y"] + box["height"] / 2)
    assert abs(at[0] - middle[0]) + abs(at[1] - middle[1]) < 60, (focus, at, middle)
    open_solid(game)


def check_beyond(game: Game) -> None:
    """There is land around the map, and nobody can build there."""
    page = game.page
    game.call("setSpeed", 0)
    page.get_by_test_id("daylight").select_option("always-day")
    image = shot(game, "beyond")
    # The corner of the map is in the middle of the picture, and the map to the left of it.
    column, row = camera(game)["focus"]
    assert column < 0 and row < 0, (column, row)
    box = page.get_by_test_id("world-canvas").bounding_box()
    middle = (int(box["width"] / 2), int(box["height"] / 2))
    places = [(middle[0] + 90, middle[1] - 20), (middle[0] + 180, middle[1] - 30)]
    for x, y in places:
        patch = image.crop((x - 6, y - 4, x + 6, y + 4))
        red, green, blue = ImageStat.Stat(patch).mean[:3]
        assert green > 60 and green > blue, (x, y, red, green, blue)
    before = game.save()
    page.get_by_test_id("tool-road-local").click()
    (x, y), end = [(box["x"] + x, box["y"] + y) for x, y in places]
    page.mouse.move(x, y)
    page.mouse.down()
    page.mouse.move(*end, steps=4)
    page.mouse.up()
    game.settle()
    assert camera(game)["pointed"] is None, camera(game)
    assert game.save() == before, "something was built beyond the map"
    page.get_by_test_id("tool-inspect").click()
    page.get_by_test_id("daylight").select_option("day-and-night")
    page.evaluate("document.querySelector('#world').focus()")


def check_resting_pointer(game: Game) -> None:
    """What is marked is what a click would use, also after the camera moved."""
    page = game.page
    page.keyboard.press("Home")
    page.wait_for_function(STANDS)
    page.get_by_test_id("tool-road-local").click()
    at = game.on_page(16, 12)
    page.mouse.move(*at)
    page.evaluate("document.querySelector('#world').focus()")
    before = shot(game, "rest")
    for _ in range(12):
        page.keyboard.press("ArrowUp")
    assert difference(before, shot(game, "rest-moved")) > 1
    pointed = tuple(camera(game)["pointed"])
    assert pointed != (16, 12), "the mark stayed behind"
    page.mouse.down()
    page.mouse.up()
    assert pointed in {(it["x"], it["y"]) for it in game.save()["roads"]["cells"]}, pointed


def check_lost_card(game: Game) -> None:
    """The flat map goes on at the same place when the card stops, and 3D can start again."""
    page = game.page
    game.call("lookAt", 8, 6)
    game.settle()
    page.evaluate("window.__stopCard()")
    page.wait_for_function(IS_FLAT)
    assert "graphics card stopped" in game.notice(), game.notice()
    box = page.get_by_test_id("world-canvas").bounding_box()
    at = game.on_page(8, 6)
    middle = (box["x"] + box["width"] / 2, box["y"] + box["height"] / 2)
    assert abs(at[0] - middle[0]) + abs(at[1] - middle[1]) < 40, (at, middle)
    open_solid(game)


def check_without_card() -> None:
    """The flat map goes on where a browser has no WebGPU."""
    with open_game(1280, 800) as game:
        page = game.page
        page.get_by_test_id("solid").click()
        expect(page.locator("#notification")).to_contain_text("3D needs WebGPU")
        expect(page.get_by_test_id("solid")).to_have_attribute("aria-pressed", "false")
        assert not game.state()["isSolid"]


def main() -> None:
    check_without_card()
    with open_game(1280, 800, has_card=True) as game:
        game.open_plain(32, 24, seed=1, funds=5_000_000)
        open_solid(game)
        check_building(game)
        check_keyboard(game)
        check_frames(game)
        check_camera(game)
        check_saves(game)
        check_return(game)
        check_edge(game)
        check_beyond(game)
        check_resting_pointer(game)
        check_lost_card(game)
        check_layers(game)
        check_traffic(game)
    print("RUST_SOLID_SMOKE_PASS")


if __name__ == "__main__":
    main()
