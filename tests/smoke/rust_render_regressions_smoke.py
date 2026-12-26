"""Regressions for selected fabric overlays, live transit legends and idle 3D poses."""

from __future__ import annotations

import io
import json

from PIL import Image, ImageChops
from playwright.sync_api import expect

from rust_game import ROOT, open_game
from rust_solid_smoke import IS_FLAT, camera, open_solid, shot


def town(name):
    path = ROOT / "engine" / "prism" / "game" / "tests" / "saves" / "towns.jsonl"
    return next(row["save"] for row in map(json.loads, path.read_text().splitlines())
                if row["name"] == name)


def load_paused(game, name):
    game.page.evaluate("""save => {
        window.__civicApp.load(JSON.stringify(save));
        window.__civicApp.setSpeed(0);
    }""", town(name))
    game.settle()


def live_legend(game):
    load_paused(game, "transit 1")
    assert game.state()["tick"] == 53, game.state()["tick"]
    page = game.page
    view = page.get_by_test_id("transit-overlay")
    legend = page.locator("#overlay-legend")
    view.select_option("wait")
    expect(legend).to_contain_text("Passenger wait")
    initial = legend.text_content()
    game.step(30)
    assert game.state()["tick"] == 83, game.state()["tick"]
    expect(view).to_have_value("wait")
    updated = legend.text_content()
    # Reselecting is the reference calculation; the visible legend must already match it.
    view.select_option("routes")
    view.select_option("wait")
    expected = legend.text_content()
    assert expected != initial, (initial, expected)
    assert updated == expected, (initial, updated, expected)
    print("wait legend:", initial, "→", updated)


def fabric(game, is_solid):
    page = game.page
    load_paused(game, "builders 1")
    game.call("lookAt", 0, 2)
    game.call("inspect", 0, 2)
    page.get_by_test_id("daylight").select_option("always-day")
    if is_solid:
        open_solid(game)
    game.settle()
    before = game.save()
    layer = page.get_by_test_id("urban-fabric-overlay")
    legend = page.locator("#overlay-legend")
    pictures = []
    for mode, label in [
        ("cadastre", "Cadastre"),
        ("zoning-envelope", "Zoning envelope"),
        ("redevelopment", "Redevelopment"),
    ]:
        layer.select_option(mode)
        expect(legend).to_contain_text(label)
        game.settle()
        assert game.state()["parcel"] == "parcel:0,2", game.state()["parcel"]
        if is_solid:
            pictures.append(shot(game, f"fabric-{mode}"))
            assert camera(game)["layerCorners"] > 0
        else:
            canvas = page.get_by_test_id("world-canvas")
            box = canvas.bounding_box()
            x, y = game.on_page(0, 2)
            x, y = round(x - box["x"]), round(y - box["y"])
            image = Image.open(io.BytesIO(canvas.screenshot())).convert("RGB")
            pictures.append(image.crop((x - 40, y - 40, x + 40, y + 40)))
    for i, a in enumerate(pictures):
        for b in pictures[i + 1:]:
            assert ImageChops.difference(a, b).getbbox() is not None, "identical views"
    page.locator(".clear-layer").click()
    game.settle()
    expect(layer).to_have_value("none")
    assert game.state()["parcel"] is None
    assert game.save() == before, "overlays changed the city"
    print("distinct fabric views and save unchanged:", "3D" if is_solid else "flat")
    if is_solid:
        assert camera(game)["layerCorners"] == 0
        page.get_by_test_id("solid").click()
        page.wait_for_function(IS_FLAT)


def paused_poses(game):
    load_paused(game, "transit 1")
    game.step(10)
    open_solid(game)
    before = camera(game)
    assert before["vehicles"], "traffic fixture needs visible vehicles"
    game.page.evaluate("""() => new Promise(done => {
        let frames = 10;
        function next() { if (--frames === 0) done(); else requestAnimationFrame(next); }
        requestAnimationFrame(next);
    })""")
    assert camera(game)["poseBuilds"] == before["poseBuilds"]
    game.page.evaluate("document.querySelector('#world').focus()")
    game.page.keyboard.press("ArrowRight")
    game.settle()
    assert camera(game)["focus"] != before["focus"], "the camera did not move"
    assert camera(game)["vehicles"] == before["vehicles"]
    assert camera(game)["poseBuilds"] == before["poseBuilds"], "camera-only redraw"
    game.step(1)
    after = camera(game)
    assert after["poseBuilds"] > before["poseBuilds"], "stepping must invalidate"
    print("paused poses:", len(before["vehicles"]), "vehicles;",
          before["poseBuilds"], "rebuilds kept through idle and camera move; after step", after["poseBuilds"])


def main():
    with open_game(1200, 800) as game:
        live_legend(game)
        fabric(game, False)
    with open_game(1000, 680, has_card=True) as game:
        fabric(game, True)
        paused_poses(game)
    print("live transit legend, three fabric modes on each map, and paused 3D pose reuse passed")


if __name__ == "__main__":
    main()
