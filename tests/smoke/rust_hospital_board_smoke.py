"""Current hospital queues, releases and deadlines, on the packaged game."""

from __future__ import annotations

import re

from playwright.sync_api import expect

from rust_game import open_game


def main() -> None:
    for width, height in [(1600, 1000), (1024, 650)]:
        with open_game(width, height) as game:
            game.open_plain(24, 16, seed=108, funds=500_000)
            game.use("road-local", (7, 7), (13, 7))
            game.use("service-hospital", (9, 6))
            game.use("service-clinic", (12, 6))
            game.click_cell(9, 6)
            inspector = game.page.locator("#inspector-content")
            expect(inspector).to_contain_text("Beds:")
            board = game.page.get_by_test_id("hospital-board")
            summary = board.locator("summary")

            def open_board() -> None:
                expect(summary).to_be_visible()
                expect(board.locator("p")).to_have_count(0)
                summary.focus()
                summary.press("Enter")
                expect(board.get_by_text(re.compile("^Hospital board: next intake"))).to_be_visible()
                expect(summary).to_be_focused()

            clock = game.save()["clock"]
            open_board()
            summary.press("Space")
            expect(board.get_by_text(re.compile("^Hospital board: next intake"))).to_be_hidden()
            before = game.save()
            assert before["clock"] == clock
            hospital, clinic = [entry["id"] for entry in before["services"]["facilities"]]
            capacity_text = inspector.get_by_text(re.compile(r"^Beds:")).inner_text()
            beds = int(re.search(r"of (\d+) staffed beds", capacity_text).group(1))
            assert beds > 1
            before["clock"]["tick"] = 248
            before["civicInstitutions"]["lastShiftTick"] = 248
            healthcare = before["civicInstitutions"]["healthcare"]
            healthcare.update({
                "stays": [{"facilityId": hospital, "patients": beds - 1, "releaseTick": 275},
                          {"facilityId": hospital, "patients": 1, "releaseTick": 249}],
                "waiting": [{"facilityId": hospital, "patients": 2, "arrivedTick": 9, "stayTicks": 50},
                            {"facilityId": clinic, "patients": 4, "arrivedTick": 220, "stayTicks": 50},
                            {"facilityId": hospital, "patients": 3, "arrivedTick": 248, "stayTicks": 50}],
                "admitted": beds, "turnedAway": 0, "recentWaitTicks": 0,
            })
            game.load(before)
            snapshot = game.save()
            game.click_cell(9, 6)
            open_board()
            expected = "1 can enter, 1 would leave without a bed, 3 would keep waiting."
            expect(inspector).to_contain_text(expected)
            expect(inspector).to_contain_text("Next scheduled discharge: 1 at tick 249.")
            expect(inspector).to_contain_text("First waiting deadline: tick 249.")
            game.click_cell(12, 6)
            open_board()
            expect(inspector).to_contain_text("4 can enter, 0 would leave without a bed")
            assert game.save() == snapshot
            game.step(1)
            after = game.save()
            result = after["civicInstitutions"]["healthcare"]
            assert (result["admitted"] - beds, result["turnedAway"]) == (5, 1)
            assert sum(row["patients"] for row in result["waiting"]) == 3
            game.load(snapshot)
            game.click_cell(9, 6)
            open_board()
            expect(inspector).to_contain_text(expected)
            game.step(1)
            assert game.save() == after
            print("HOSPITAL_BOARD_PASS", width, height, beds, "staffed beds")


if __name__ == "__main__":
    main()
