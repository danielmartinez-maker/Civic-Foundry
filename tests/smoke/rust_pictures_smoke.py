"""The sprite sheets, pictures of all parts of a town, and signals that change."""

from __future__ import annotations

import hashlib
import json
import re
from io import BytesIO

from PIL import Image, ImageChops

from rust_game import GAME, ROOT, SHEETS, open_game

OUTPUT = ROOT / "test-artifacts" / "rust-pictures"
SCENES = {
    "coast": (30, 20), "homes": (49, 32), "center": (56, 36), "shops": (59, 35),
    "industry": (59, 42), "services": (54, 42), "utilities": (57, 30), "edge": (56, 1),
}


def check_sheets(game) -> None:
    pictures: dict[str, list[dict]] = {}
    for it in json.loads(game.call("pictures")):
        pictures.setdefault(it["sheet"], []).append(it)
    assert len(pictures) == SHEETS, list(pictures)
    for sheet, entries in pictures.items():
        with Image.open(GAME / "assets" / "atlases" / f"{sheet}.png") as source:
            image = source.convert("RGBA")
        assert image.width == max(it["x"] + it["width"] for it in entries), (sheet, image.size)
        assert image.height == max(it["y"] + it["height"] for it in entries), (sheet, image.size)
        looks: dict[bytes, str] = {}
        # Colors of a building share one picture of its yard and shadow.
        places = {(it["x"], it["y"]): it for it in reversed(entries)}
        for it in places.values():
            left, top = it["x"], it["y"]
            tile = image.crop((left, top, left + it["width"], top + it["height"]))
            assert tile.getchannel("A").getbbox(), (it["name"], "is empty")
            side = re.search(r"_o(\d+)$", it["name"])
            if side and int(side[1]):
                continue
            # As players see it, on the same ground, so that hidden colors do not count.
            tile = tile.resize((tile.width // 2, tile.height // 2), Image.Resampling.LANCZOS)
            seen = Image.new("RGBA", tile.size, "#778766")
            seen.alpha_composite(tile)
            look = hashlib.sha256(seen.tobytes()).digest()
            # Two landfills may lie on the same earth, and two shops on the same pavement:
            # what stands on it tells them apart.
            assert sheet in ("yards", "morelots") or look not in looks, (it["name"], "looks like", looks[look])
            looks[look] = it["name"]


def picture(game) -> Image.Image:
    png = game.page.get_by_test_id("world-canvas").screenshot(type="png")
    return Image.open(BytesIO(png)).convert("RGB")


def capture(game, name: str, cell: tuple[int, int]) -> None:
    game.call("lookAt", *cell)
    game.settle()
    image = picture(game)
    image.save(OUTPUT / f"{name}.png")
    small = image.resize((80, 50), Image.Resampling.NEAREST)
    points = [small.getpixel((x, y)) for x in range(80) for y in range(50)]
    colors = set(points)
    lights = [sum(it) / 3 for it in points]
    assert max(lights) - min(lights) > 30, (name, "has little contrast")
    assert len(colors) > 20, (name, "has few colors", len(colors))


def at_crossing(game, cell: tuple[int, int]) -> Image.Image:
    """A cell without what is around it."""
    game.settle()
    x, y = game.page.evaluate("([x, y]) => [...window.__civicApp.point(x, y)]", list(cell))
    return picture(game).crop((int(x) - 40, int(y) - 60, int(x) + 40, int(y) + 30))


def check_signals(game) -> None:
    game.open_plain(40, 24, seed=5150, funds=5_000_000)
    game.use("road-local", (6, 10), (18, 10))
    game.use("road-collector", (12, 6), (12, 18))
    cell = (12, 10)
    game.call("lookAt", *cell)
    without = at_crossing(game, cell)
    game.use("traffic-signal", cell)
    save = game.save()
    looks = []
    for tick in (0, 30, 40):
        save["clock"]["tick"] = tick
        game.load(save)
        game.call("lookAt", *cell)
        looks.append(at_crossing(game, cell))
    for at, look in enumerate(looks):
        others = [without, *looks[:at]]
        for other in others:
            assert ImageChops.difference(look, other).getbbox(), ("a signal did not change", at)


def check_renovation(game) -> None:
    """A building that is renovated has a scaffold until the work is done."""
    save = game.save()
    tick, building = save["clock"]["tick"], save["buildingsV2"][0]
    x, y = (int(it) for it in building["id"].rsplit(":", 1)[-1].split(","))
    looks = []
    for is_renovated in (False, True):
        if is_renovated:
            building["status"] = "renovation"
            building["project"] = {
                "phase": "fit-out", "startedTick": tick - 50, "completionTick": tick + 50,
                "progress": 0.5, "kind": "renovation", "renovationScope": "major",
            }
        game.load(save)
        capture(game, "renovation", (x, y))
        looks.append(at_crossing(game, (x, y)))
    assert ImageChops.difference(*looks).getbbox(), "a renovation looks like nothing"


def check_nights(game) -> None:
    """Runs last, as it loads the page again."""
    page = game.page
    light = page.get_by_test_id("daylight")
    # An earlier check left it on, and layers are always shown by day.
    page.get_by_test_id("service-overlay").select_option("none")

    def brightness() -> float:
        page.wait_for_timeout(200)
        game.settle()
        image = picture(game).crop((400, 300, 1100, 800)).resize((1, 1), Image.Resampling.BOX)
        return sum(image.getpixel((0, 0))) / 3

    save = game.save()
    save["clock"]["tick"] = 0
    game.load(save)
    game.call("lookAt", 12, 10)
    day = brightness()
    save["clock"]["tick"] = 1500
    game.load(save)
    game.call("lookAt", 12, 10)
    assert game.state()["hour"] > 21, game.state()["hour"]
    night = brightness()
    picture(game).save(OUTPUT / "night.png")
    assert night < day * 0.7, (night, day)
    layer = page.get_by_test_id("traffic-overlay")
    layer.select_option("congestion")
    assert brightness() > day * 0.8, "a layer is hard to read at night"
    layer.select_option("none")
    assert abs(brightness() - night) < 3
    light.select_option("always-day")
    assert abs(brightness() - day) < 5, "it is not day"
    colors = page.get_by_test_id("layer-colors")
    colors.select_option("clear")
    page.reload()
    page.wait_for_function("() => window.__civicApp")
    assert game.state()["isAlwaysDay"], "the choice was forgotten"
    assert light.input_value() == "always-day"
    assert colors.input_value() == "clear", "the colors were forgotten"
    assert game.save()["clock"].keys() == save["clock"].keys(), "light is not part of a city"


def main() -> None:
    OUTPUT.mkdir(parents=True, exist_ok=True)
    with open_game(1720, 1080, start="play-living") as game:
        page = game.page
        check_sheets(game)
        game.call("setSpeed", 0)
        for name, cell in SCENES.items():
            capture(game, name, cell)
        check_renovation(game)
        game.use("zone-residential", (57, 22), (57, 28))
        while not any(it["status"] == "construction" for it in game.save()["buildings"]["items"]):
            assert game.state()["tick"] < 3000, "nothing is being built"
            game.step(25)
        site = next(it for it in game.save()["buildings"]["items"] if it["status"] == "construction")
        capture(game, "construction", (site["x"], site["y"]))
        plain = picture(game)
        for layer, view in [("traffic-overlay", "volume"), ("service-overlay", "quality")]:
            page.get_by_test_id(layer).select_option(view)
            capture(game, layer, (site["x"], site["y"]))
            assert ImageChops.difference(plain, picture(game)).getbbox(), layer
        check_signals(game)
        check_nights(game)
    print("RUST_PICTURES_SMOKE_PASS", {"output": str(OUTPUT)})


if __name__ == "__main__":
    main()
