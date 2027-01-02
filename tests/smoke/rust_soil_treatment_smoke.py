"""Treat existing sewage dirt through the actual Inspector and preserve the save."""

from playwright.sync_api import expect
from readable import low_contrast
from rust_game import open_game


def check(width, height):
    with open_game(width, height) as game:
        page = game.page
        page.emulate_media(reduced_motion="reduce")
        game.open_plain(24, 16, seed=42, funds=250_000)
        game.use("road-local", (3, 5), (6, 5))
        game.use("zone-residential", (3, 4))
        # Use the real persisted Soil stock as a reproducible pre-existing spill.
        # No mock simulation or authority is installed.
        save = game.save()
        save["soil"] = {
            "cells": [
                {"x": 3, "y": 3, "dirt": 0.65},
                {"x": 4, "y": 3, "dirt": 0.1},
                {"x": 3, "y": 4, "dirt": 0.2},
                {"x": 3, "y": 5, "dirt": 0.3},
            ]
        }
        game.load(save)
        before = game.save()
        panel = page.get_by_test_id("soil-treatment")
        button = page.get_by_test_id("treat-soil")
        game.call("inspect", 3, 3)
        expect(panel).to_contain_text("65.0%")
        expect(panel).to_contain_text("40.0%")
        expect(panel).to_contain_text("$100")
        for strength, limits in (("standard", (4.5, 3)), ("strong", (7, 4.5))):
            page.get_by_test_id("contrast").select_option(strength)
            faint = [line for line in low_contrast(page, *limits) if "soil-treatment" in line]
            assert not faint, f"{strength} treatment contrast: {faint}"
        page.get_by_test_id("contrast").select_option("standard")
        assert game.save() == before
        button.press("Enter")
        expect(panel).to_contain_text("40.0%")
        treated = game.save()
        assert treated["soil"]["cells"][0]["dirt"] == 0.4
        assert treated["soil"]["cells"][1:] == before["soil"]["cells"][1:]
        assert treated["treasury"]["balance"] == before["treasury"]["balance"] - 100
        page.get_by_test_id("undo").press("Enter")
        assert game.save() == before
        page.get_by_test_id("redo").press("Enter")
        assert game.save() == treated
        game.load(treated)
        assert game.save() == treated
        game.call("inspect", 4, 3)
        button.press("Enter")
        expect(panel).not_to_be_visible()
        cleared = game.save()
        assert len(cleared["soil"]["cells"]) == 3
        assert cleared["treasury"]["balance"] == treated["treasury"]["balance"] - 100
        for cell in [(3, 4), (3, 5)]:
            game.call("inspect", *cell)
            expect(panel).to_contain_text("occupied or zoned")
            expect(button).not_to_be_visible()
            assert game.save() == cleared
    print(f"ENV04_SOIL_TREATMENT_PASS {width}x{height}")


if __name__ == "__main__":
    for size in [(1600, 1000), (1024, 650)]:
        check(*size)
