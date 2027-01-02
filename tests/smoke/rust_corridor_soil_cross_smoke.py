"""Actual combined ENV04/BLD03 cross-regression; controlled existing Soil spill fixture.

The only fixture adjustment is the same documented, valid saved Soil stock
used by the independent ENV04 packaged smoke. Both surveyed parcels and all
rights, payments, quotes, mutations and undo/redo/reload come from the actual
game. The source parcel remains a real surveyed zoned parcel after relocation.
"""
from playwright.sync_api import expect
from rust_game import open_game


def check(width: int, height: int) -> None:
    with open_game(width, height) as game:
        page = game.page
        page.emulate_media(reduced_motion="reduce")
        game.open_plain(24, 16, seed=42, funds=250_000)
        game.use("road-local", (2, 8), (12, 8))
        game.use("zone-residential", (4, 7), (5, 7))
        game.use("zone-residential", (8, 7), (9, 7))

        # Pre-existing valid sewage spill. Never construct a parcel or easement
        # through save manipulation, and never set a simulated treatment result.
        initial = game.save()
        initial["soil"] = {"cells": [
            {"x": 3, "y": 3, "dirt": 0.65},
            {"x": 4, "y": 7, "dirt": 0.3},
            {"x": 8, "y": 7, "dirt": 0.2},
        ]}
        game.load(initial)
        initial = game.save()
        ground = page.get_by_test_id("soil-treatment")
        treatment = page.get_by_test_id("treat-soil")
        corridor = page.get_by_test_id("utility-corridor")
        game.call("inspect", 4, 7)
        expect(ground).to_contain_text("occupied or zoned")
        expect(treatment).not_to_be_visible()
        page.get_by_test_id("reserve-utility-corridor").press("Enter")
        expect(corridor).to_contain_text("Reserved for utilities")
        reserved = game.save()
        assert reserved["soil"] == initial["soil"]
        assert reserved["treasury"] == initial["treasury"]
        old = reserved["urbanFabric"]["easements"]
        assert len(old) == 1

        # Treatment operates on a distinct, genuinely eligible open tile.
        game.call("inspect", 3, 3)
        expect(ground).to_contain_text("65.0%")
        expect(ground).to_contain_text("40.0%")
        treatment.press("Enter")
        treated = game.save()
        assert treated["soil"]["cells"][0]["dirt"] == 0.4
        assert treated["soil"]["cells"][1:] == reserved["soil"]["cells"][1:]
        assert treated["treasury"]["balance"] == reserved["treasury"]["balance"] - 100
        assert treated["urbanFabric"] == reserved["urbanFabric"]

        # Atomic relocation does not reimburse treatment or remap dirt.
        game.call("inspect", 4, 7)
        page.get_by_test_id("utility-corridor-relocation-target").select_option(label="Tile (8, 7)")
        page.get_by_test_id("relocate-utility-corridor").press("Enter")
        expect(corridor).to_contain_text("No municipal corridor")
        relocated = game.save()
        assert relocated["treasury"] == treated["treasury"]
        assert relocated["soil"] == treated["soil"]
        new = relocated["urbanFabric"]["easements"]
        assert len(new) == 1 and new[0]["parcelIds"] != old[0]["parcelIds"]
        surveyed = {parcel["id"] for parcel in relocated["urbanFabric"]["parcels"]}
        assert set(old[0]["parcelIds"] + new[0]["parcelIds"]).issubset(surveyed)
        for tile in [(4, 7), (8, 7)]:
            game.call("inspect", *tile)
            expect(ground).to_contain_text("occupied or zoned")
            expect(treatment).not_to_be_visible()
            expect(corridor).to_contain_text(
                "No municipal corridor" if tile == (4, 7) else "Reserved for utilities"
            )
            assert game.save() == relocated

        # Distinct independent commands undo and redo in reverse/forward order.
        page.get_by_test_id("undo").press("Enter")
        assert game.save() == treated
        page.get_by_test_id("undo").press("Enter")
        assert game.save() == reserved
        page.get_by_test_id("redo").press("Enter")
        assert game.save() == treated
        page.get_by_test_id("redo").press("Enter")
        assert game.save() == relocated
        game.load(relocated)
        assert game.save() == relocated
        game.call("inspect", 3, 3)
        expect(ground).to_contain_text("40.0%")
        game.call("inspect", 8, 7)
        expect(corridor).to_contain_text("Reserved for utilities")
        expect(treatment).not_to_be_visible()
    print(f"ENV04_BLD03_INDEPENDENT_PASS {width}x{height}")


if __name__ == "__main__":
    for viewport in [(1600, 1000), (1024, 650)]:
        check(*viewport)
