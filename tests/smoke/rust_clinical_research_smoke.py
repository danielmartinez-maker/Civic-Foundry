"""EDU-05 paid review on the actual game, both supported viewport sizes."""
from math import isclose
import re

from playwright.sync_api import Error, expect

from rust_game import open_game


def run(game):
    page = game.page
    game.call("setSpeed", 0)
    college, hospital = (50, 40), (58, 42)
    game.use("college", college)
    game.use("service-hospital", hospital)
    game.call("inspect", *hospital)
    inspector = page.locator("#inspector-content")
    form = inspector.get_by_test_id("clinical-study")
    button = form.get_by_role("button", name="Commission clinical review")
    heading = form.get_by_role("heading", name="Clinical research review")
    expect(form).to_contain_text("No occupied inpatient beds")
    expect(button).to_have_count(0)
    snapshot = game.save()
    facility = next(entry for entry in snapshot["services"]["facilities"] if entry["type"] == "hospital")
    beds = int(re.search(r"of (\d+) staffed beds", inspector.get_by_text(re.compile(r"^Beds:")).inner_text()).group(1))
    assert beds >= 12, beds
    tick = snapshot["clock"]["tick"]
    snapshot["research"] = {"effort": "leading", "knowledge": 0.2}
    snapshot["civicInstitutions"]["healthcare"].update({
        "stays": [{"facilityId": facility["id"], "patients": 12, "releaseTick": tick + 100}],
        "waiting": [], "admitted": 12, "turnedAway": 0, "recentWaitTicks": 0,
    })
    game.load(snapshot)
    game.call("inspect", *hospital)
    expect(button).to_be_visible()
    expect(form).to_contain_text("12 anonymous inpatient cases")
    expect(form).to_contain_text("$1,100")
    before = game.save()
    button.focus()
    page.keyboard.press("Enter")
    expect(heading).to_be_focused()
    expect(button).to_have_count(0)
    expect(form).to_contain_text("already commissioned")
    after = game.save()
    assert after["clock"] == before["clock"]
    assert after["research"]["clinicalStudy"] == {"tick": tick, "cases": 12}
    assert isclose(after["research"]["knowledge"], 0.2048, abs_tol=1e-12)
    assert after["treasury"]["balance"] == before["treasury"]["balance"] - 1100
    assert after["treasury"]["transactions"][-1]["amount"] == -1100
    assert after["treasury"]["transactions"][-1]["reason"] == "Clinical research review"
    assert after["civicInstitutions"]["healthcare"] == before["civicInstitutions"]["healthcare"]
    assert after["services"] == before["services"]
    page.get_by_test_id("undo").click()
    assert game.save() == before
    page.get_by_test_id("redo").click()
    assert game.save() == after
    game.load(after)
    assert game.save() == after
    # Service facilities are not supported by the existing bulldoze tool. The
    # actual refusal must preserve the entire city, including the completed review.
    try:
        game.use("bulldoze", hospital)
    except Error as error:
        assert "nothing to bulldoze" in str(error), error
    else:
        raise AssertionError("unexpected service facility bulldoze behavior")
    assert game.save() == after
    game.use("bulldoze", college)
    closed = game.save()
    assert closed["research"]["clinicalStudy"] == after["research"]["clinicalStudy"]
    assert "effort" not in closed["research"]
    assert any(entry["id"] == facility["id"] for entry in closed["services"]["facilities"])
    page.get_by_test_id("tab-economy").click()
    expect(page.locator("#dock-economy").get_by_test_id("clinical-study-history")).to_contain_text("12 anonymous cases")
    game.load(closed)
    assert game.save() == closed
    game.step(50)
    future = game.save()
    assert future["research"]["knowledge"] < closed["research"]["knowledge"]
    game.load(closed)
    game.step(50)
    assert game.save() == future

    # Live selected hospital quote changes when its last cohort is discharged.
    releases = snapshot.copy()
    releases["civicInstitutions"]["healthcare"]["stays"][0]["releaseTick"] = tick + 1
    game.load(releases)
    game.call("inspect", *hospital)
    expect(button).to_be_visible()
    button.focus()
    game.step(10)
    current = game.save()
    assert not any(stay["facilityId"] == facility["id"] for stay in current["civicInstitutions"]["healthcare"]["stays"])
    expect(button).to_have_count(0)
    expect(heading).to_be_focused()
    assert "clinicalStudy" not in current["research"]
    assert not game.errors, game.errors
    print("CLINICAL_RESEARCH_PASS", tick, -1100, after["research"]["knowledge"], "history and live quote")


if __name__ == "__main__":
    for width, height in ((1600, 1000), (1024, 650)):
        with open_game(width, height, start="play-living") as game:
            run(game)
        print(f"VIEWPORT {width}x{height}")
