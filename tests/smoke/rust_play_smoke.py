"""The first city, help with tools, keys, businesses and saves."""

from __future__ import annotations

import csv
import gzip
import json
import re
from pathlib import Path

from playwright.sync_api import Error as PlaywrightError
from playwright.sync_api import expect

from readable import PANELS, covers_close, low_contrast, out_of_reach
from rust_action_history_smoke import check as check_action_history
from rust_cluster_history_smoke import check as check_cluster_history
from rust_construction_openings_smoke import check as check_construction_openings
from rust_detention_smoke import check as check_detention
from rust_history_chronicle_smoke import check as check_history_chronicle
from rust_history_fares_covenant_smoke import check as check_history_fares_covenant
from rust_history_patent_smoke import check as check_history_patent
from rust_history_weather_smoke import check as check_history_weather
from rust_timed_metro_connection_smoke import run as check_timed_metro_connection
from rust_game import ROOT, open_game
from rust_appeal_continuance_smoke import check as check_appeal_continuance
from rust_service_reach_smoke import main as check_service_reach
from rust_stress_relocation_smoke import check as check_stress_relocation
from rust_service_appeal_independence_smoke import check as check_service_appeal_independence
from rust_council_bond_vote_smoke import check as check_council_bond_vote
from rust_specialist_referrals_smoke import main as check_specialist_referrals
from rust_road_appropriation_smoke import check as check_road_appropriation

ROAD = '[data-testid="tool-road-local"]'
SAVE_KEY = "civic-foundry-save-v7"


def style(page, name: str, part: str | None = None) -> str:
    return page.evaluate(
        "([tool, part, name]) => getComputedStyle(document.querySelector(tool), part)[name]",
        [ROAD, part, name],
    )


def check_starter(game) -> None:
    page = game.page
    state = game.state()
    assert (state["width"], state["height"]) == (120, 72), state
    assert len(game.save()["roads"]["cells"]) == 145
    for y in (0, 71):
        page.get_by_test_id("outside-road").click()
        assert game.state()["selected"] == {"x": 56, "y": y}
        expect(page.locator("#inspector-content")).to_contain_text("regional freight gateway")


def check_help(game) -> None:
    page = game.page
    tool = page.locator(ROAD)
    assert tool.inner_text().strip() == "R"
    assert page.get_by_test_id("tab-city").inner_text().strip() == "City"
    assert page.get_by_test_id("speed-0").inner_text().strip() == ""
    assert tool.get_attribute("aria-describedby") == "tool-help-road-local"
    assert "Drag across the map" in tool.get_attribute("data-tooltip")
    assert "Drag across the map" in page.locator("#tool-help-road-local").text_content()
    tool.hover()
    assert style(page, "visibility", "::after") == "visible"
    tool.focus()
    assert style(page, "visibility", "::after") == "visible"

    game.call("setSpeed", 0)
    page.keyboard.press("Space")
    assert game.state()["speed"] == 0, "Space on a button must not start the city"
    page.evaluate("() => document.activeElement.blur()")
    page.keyboard.press("Space")
    assert game.state()["speed"] == 1, "Space elsewhere must start the city"
    game.call("setSpeed", 0)

    page.emulate_media(reduced_motion="reduce")
    tool.hover()
    assert style(page, "transform") == "none"
    durations = [float(it.strip().removesuffix("s")) for it in style(page, "transitionDuration").split(",")]
    assert durations and all(0 <= it <= 0.00002 for it in durations), durations
    page.emulate_media(reduced_motion="no-preference")

    assert page.locator("h1").inner_text().upper() == "CIVIC FOUNDRY"
    assert page.locator(".eyebrow").inner_text() == "Mobility & Transit"
    panel = page.get_by_test_id("economy-panel")
    expect(panel).to_be_hidden()
    page.get_by_test_id("tab-economy").click()
    expect(panel).to_be_visible()
    expect(page.get_by_test_id("region-trade")).to_have_text("The region buys as much as usual.")
    expect(page.get_by_test_id("region-prices")).to_have_text(
        "Goods from the region cost as much as usual."
    )
    page.get_by_test_id("tab-economy").click()
    expect(panel).to_be_hidden()


def businesses(save: dict) -> tuple[list[dict], list[dict]]:
    economy = save["economyDomain"]
    firms = [it for it in economy["firms"]["firms"] if it["status"] in ("operating", "distressed")]
    return firms, economy["freightVehicles"]["vehicles"]


def population(save: dict) -> int:
    return sum(len(it["people"]) for it in save["residents"]["households"])


def grow_town(game) -> dict:
    game.open_plain(40, 24, seed=6060, funds=2_000_000)
    game.use("road-collector", (0, 12), (39, 12))
    game.use("zone-residential", (4, 11), (14, 11))
    game.use("zone-commercial", (20, 11), (27, 11))
    game.use("zone-industrial", (28, 11), (36, 11))
    for tool, places in {"power": (6, 10, 14), "water": (18, 22, 26), "landfill": (30, 33, 36)}.items():
        for x in places:
            game.use(tool, (x, 13))
    for _ in range(140):
        game.step(25)
        save = game.save()
        if all(businesses(save)):
            return save
    raise AssertionError("no business with goods on the way")


def check_businesses(game, save: dict) -> None:
    page = game.page
    firm = businesses(save)[0][0]
    building = next(it for it in save["buildings"]["items"] if it["id"] == firm["buildingId"])
    game.call("inspect", building["x"], building["y"])
    inspector = page.locator("#inspector-content")
    for text in (firm["id"], "Firm jobs:", "Cash health:", "Inventory"):
        expect(inspector).to_contain_text(text)
    worth = page.get_by_test_id("land-worth")
    worth.locator("summary").click()
    for text in ("usually costs $", "Getting there:", "Worth now: $"):
        expect(worth).to_contain_text(text)

    households = save["residents"]["households"]
    home = next(it["buildingId"] for it in households if "buildingId" in it)
    x, y = (int(it) for it in home.removeprefix("building:lot:").split(","))
    game.call("inspect", x, y)
    months = page.get_by_test_id("household-months")
    months.locator("summary").first.click()
    household = months.locator("[data-household]").first
    household.locator("summary").click()
    for text in ("Food, clothes and the like: ", "Savings $"):
        expect(household).to_contain_text(text)

    page.get_by_test_id("tab-economy").click()
    panel = page.get_by_test_id("economy-panel")
    expect(panel).to_contain_text("Active firms")
    expect(panel).to_contain_text("Freight in transit")
    page.get_by_test_id("economy-overlay").select_option("freight-routes")
    expect(page.locator("#overlay-legend")).to_contain_text("Freight routes")

    page.get_by_test_id("tab-housing").click()
    housing = page.get_by_test_id("land-housing-panel")
    expect(housing).to_be_visible()
    expect(housing).to_contain_text(re.compile(r"Housing units\s*\d+ units"))
    expect(housing).to_contain_text("Property transfers")


def check_parks(game) -> None:
    page = game.page
    size = page.viewport_size
    for width in (1280, 1366, 1500, size["width"]):
        page.set_viewport_size({"width": width, "height": size["height"]})
        rows = page.evaluate(
            "() => new Set([...document.querySelectorAll('.tool-group')].map(it => it.offsetTop)).size"
        )
        assert rows == 1, f"the tools take {rows} rows at {width} pixels"
    inspector = page.locator("#inspector-content")
    layer = page.get_by_test_id("service-overlay")
    layer.select_option("parks", force=True)
    expect(page.locator("#overlay-legend")).to_contain_text("No parks.")
    cash = game.save()["treasury"]["balance"]
    page.evaluate("() => document.activeElement.blur()")
    page.keyboard.press("k")
    game.click_cell(8, 13)
    expect(page.locator("#notification")).to_contain_text("Pocket park placed.")
    save = game.save()
    assert save["parks"] == [{"x": 8, "y": 13, "kind": "pocket-park"}]
    assert save["treasury"]["balance"] == cash - 4_000
    game.call("inspect", 8, 13)
    expect(inspector).to_contain_text("Pocket Park")
    expect(inspector).to_contain_text("Upkeep: $30 each month")
    expect(page.locator("#overlay-legend")).to_contain_text("residents can walk to one")
    layer.select_option("none", force=True)

    page.evaluate("() => document.activeElement.blur()")
    page.keyboard.press("b")
    game.click_cell(8, 13)
    assert "parks" not in game.save()
    page.keyboard.press("i")


def check_roundabouts(game) -> None:
    """A player builds a roundabout, reads about it and removes it."""
    game.open_plain(40, 24, seed=6060, funds=100_000)
    game.use("road-local", (6, 10), (18, 10))
    game.use("road-local", (12, 6), (12, 14))
    page, inspector = game.page, game.page.locator("#inspector-content")
    message = page.locator("#notification")
    cash = game.save()["treasury"]["balance"]
    page.evaluate("() => document.activeElement.blur()")
    page.keyboard.press("u")
    game.click_cell(12, 10)
    expect(message).to_contain_text("Roundabout placed.")
    save = game.save()
    crossings = save["transportation3R"]["intersections"]
    assert len(crossings["roundabouts"]) == 1 and not crossings["controls"], crossings
    assert save["treasury"]["balance"] == cash - 2_500
    game.load(save)
    assert game.save()["transportation3R"]["intersections"] == crossings
    game.call("inspect", 12, 10)
    expect(inspector).to_contain_text("Intersection: roundabout")
    page.evaluate("() => document.activeElement.blur()")
    page.keyboard.press("s")
    game.click_cell(12, 10)
    expect(message).to_contain_text("remove the roundabout first")
    page.keyboard.press("u")
    game.click_cell(12, 10)
    expect(message).to_contain_text("Roundabout removed.")
    assert "roundabouts" not in game.save()["transportation3R"]["intersections"]
    page.keyboard.press("i")


def check_undo(game) -> None:
    """Edits go back one after another, with the button and with the keyboard."""
    page = game.page
    notice = page.locator("#notification")
    button = page.get_by_test_id("undo")
    game.load(game.save())
    expect(button).to_be_disabled()
    start = game.save()
    page.evaluate("() => document.activeElement.blur()")
    page.keyboard.press("k")
    game.click_cell(8, 13)
    game.step(60)
    page.keyboard.press("j")
    game.click_cell(9, 13)
    assert len(game.save()["parks"]) == 2, game.notice()
    camera = game.on_page(9, 13)

    expect(button).to_have_attribute("aria-label", re.compile("^Undo Playground "))
    button.click()
    expect(notice).to_contain_text("Playground undone.")
    assert [it["kind"] for it in game.save()["parks"]] == ["pocket-park"]
    assert game.on_page(9, 13) == camera, "the map moved"
    expect(button).to_have_attribute("aria-label", re.compile("Pocket park, and go back 2 months"))

    # Fields keep the shortcut to themselves.
    page.get_by_test_id("service-overlay").focus()
    page.keyboard.press("Control+z")
    assert "parks" in game.save()
    page.evaluate("() => document.activeElement.blur()")
    page.keyboard.press("Control+z")
    expect(notice).to_contain_text("Pocket park undone.")
    assert game.save() == start
    expect(button).to_be_disabled()
    page.keyboard.press("Control+z")
    expect(notice).to_contain_text("there is nothing to undo")

    # Both can be done again, until there is another edit.
    redo = page.get_by_test_id("redo")
    expect(redo).to_have_attribute("aria-label", "Redo Pocket park (Ctrl+Y)")
    page.keyboard.press("Control+y")
    expect(notice).to_contain_text("Pocket park done again.")
    assert [it["kind"] for it in game.save()["parks"]] == ["pocket-park"]
    page.keyboard.press("Control+Shift+Z")
    expect(notice).to_contain_text("Playground done again.")
    assert len(game.save()["parks"]) == 2
    expect(redo).to_be_disabled()
    button.click()
    redo.click()
    assert len(game.save()["parks"]) == 2
    button.click()
    page.keyboard.press("k")
    game.click_cell(9, 13)
    expect(redo).to_be_disabled()
    button.click()
    button.click()
    assert game.save() == start
    page.keyboard.press("i")


def check_undo_choices(game) -> None:
    """What players choose in the panels and in the Inspector goes back like an edit on the map."""
    page = game.page
    undo, redo = page.get_by_test_id("undo"), page.get_by_test_id("redo")
    game.load(game.save())
    start = game.save()

    def offers(button, text: str) -> None:
        expect(button).to_have_attribute("aria-label", re.compile(f"^{text}"))

    page.get_by_test_id("tab-budget").click()
    tax = page.locator('[data-tax="residential"]')
    usual = tax.input_value()
    # Two tries at one moment are one step.
    for rate in ("15", "20"):
        tax.fill(rate)
        tax.press("Tab")
    offers(undo, "Undo Tax on homes")
    taxed = game.save()
    page.locator("[data-bond-amount]").scroll_into_view_if_needed()
    page.locator('[data-action="issue-bond"]').click()
    offers(undo, "Undo New bond")
    undo.click()
    assert game.save() == taxed, "undo did not take the bond back"
    offers(redo, "Redo New bond")
    undo.click()
    assert game.save() == start, "undo did not bring the old tax back"
    expect(undo).to_be_disabled()
    expect(tax).to_have_value(usual)
    redo.click()
    assert game.save() == taxed
    undo.click()

    # What the city refuses is no step, nor is only looking.
    page.locator('[data-action="refresh-cash-audit"]').click()
    expect(undo).to_be_disabled()

    page.get_by_test_id("tab-transit").click()
    page.locator('[data-action="create-transit-line"]').click()
    offers(undo, "Undo New line")
    undo.click()
    assert game.save() == start
    redo.click()
    with_line = game.save()
    lines = with_line["transit"]["network"]["lines"]
    page.get_by_test_id("transit-line").select_option(lines[-1]["id"])
    page.get_by_test_id("delete-transit-line").click()
    offers(undo, "Undo Deleted line")
    assert len(game.save()["transit"]["network"]["lines"]) == len(lines) - 1
    undo.click()
    assert game.save() == with_line
    undo.click()
    assert game.save() == start

    road = next(
        it for it in start["roads"]["cells"]
        if game.call("inspect", it["x"], it["y"]) is None
        and page.locator('[data-action="apply-curb-regulation"]').count()
    )
    page.locator('[data-curb-regulation-field="regulation"]').select_option(index=1)
    page.locator('[data-action="apply-curb-regulation"]').click()
    offers(undo, "Undo Curb rule")
    assert game.save() != start, road
    undo.click()
    assert game.save() == start
    page.keyboard.press("Escape")


def check_preview(game) -> None:
    """The note beside the pointer says the price or what is in the way, and builds nothing."""
    page = game.page
    note = page.get_by_test_id("edit-preview")
    page.evaluate("() => document.activeElement.blur()")
    game.call("lookAt", 8, 13)
    game.settle()
    before = game.save()

    page.keyboard.press("k")
    page.mouse.move(*game.on_page(8, 13))
    expect(note).to_have_text(re.compile(r"^Pocket park: \$[\d,]+$"))
    price = int(re.sub(r"\D", "", note.text_content()))
    road = next(it for it in before["roads"]["cells"] if abs(it["x"] - 8) + abs(it["y"] - 13) < 3)
    page.mouse.move(*game.on_page(road["x"], road["y"]))
    expect(note).to_have_text("Road occupies cell")
    expect(note).to_have_class(re.compile("refused"))

    # Also in the middle of a drag, which can still be given up.
    page.keyboard.press("1")
    page.mouse.move(*game.on_page(8, 13))
    page.mouse.down()
    page.mouse.move(*game.on_page(9, 13))
    expect(note).to_have_text(re.compile(r"^Residential zone, \d cells?.*: free$"))
    page.keyboard.press("Escape")
    page.mouse.up()
    assert game.save() == before, "a preview changed the city"

    # What was just built is not in its own way.
    page.keyboard.press("k")
    page.mouse.move(*game.on_page(8, 13))
    expect(note).to_be_visible()
    page.mouse.click(*game.on_page(8, 13))
    expect(note).to_be_hidden()
    page.wait_for_timeout(400)
    expect(note).to_be_hidden()
    after = game.save()
    assert before["treasury"]["balance"] - after["treasury"]["balance"] == price
    page.get_by_test_id("undo").click()
    assert game.save() == before
    page.keyboard.press("i")
    page.mouse.move(*game.on_page(8, 13))
    page.wait_for_timeout(400)
    expect(note).to_be_hidden()


def check_tolls(game) -> None:
    """A toll point between homes and work brings in money, and is saved."""
    page = game.page
    game.call("setSpeed", 0)
    page.get_by_test_id("tab-city").click()
    status = page.get_by_test_id("toll-status")
    expect(status).to_contain_text("No toll points.")
    page.get_by_test_id("toll-rate").select_option("5")
    assert "tolls" in game.save()["transportation3R"]
    game.use("toll-point", (17, 12))
    for _ in range(40):
        game.step(25)
        settled = game.save()["economy"]["lastSettlement"].get("tollRevenue", 0)
        if settled > 0:
            break
    assert settled > 0, "nobody paid the toll"
    tolls = game.save()["transportation3R"]["tolls"]
    assert (tolls["points"], tolls["rate"]) == (["17,12"], 5), tolls
    expect(status).to_contain_text("1 toll point.")
    game.call("inspect", 17, 12)
    expect(page.locator("#inspector-content")).to_contain_text("each traveler in a car pays $5")
    assert "followsTraffic" not in tolls, tolls
    mode = page.get_by_test_id("toll-mode")
    mode.select_option("traffic")
    expect(page.locator("#notification")).to_contain_text("half on quiet streets")
    expect(status).to_contain_text("Cars pay $2.50 on quiet streets, $5 on others and $10 on busy ones.")
    assert game.save()["transportation3R"]["tolls"]["followsTraffic"] is True
    mode.select_option("fixed")
    page.get_by_test_id("tab-city").click()
    expect(status).to_be_hidden()


def check_opinion(game) -> None:
    """Residents say what they think of the city."""
    page = game.page
    game.call("setSpeed", 0)
    page.get_by_test_id("tab-city").click()
    opinion = page.get_by_test_id("public-opinion")
    for text in ["Whole city", "District 1", "main concern", "Taxes and charges"]:
        expect(opinion).to_contain_text(text)
    page.get_by_test_id("tab-city").click()
    expect(opinion).to_be_hidden()


def check_elections() -> None:
    """Residents vote, and after a defeat the council refuses higher taxes and bonds."""
    with open_game(start="play-living") as game:
        page = game.page
        game.call("setSpeed", 0)
        page.get_by_test_id("tab-budget").click()
        tax = page.locator('[data-tax="residential"]')
        tax.fill("20")
        tax.press("Enter")
        game.step(1200 - game.save()["clock"]["tick"])
        result = game.save()["elections"][0]
        assert result["votesFor"] < result["votesAgainst"], result
        assert result["taxLimit"]["residential"] == 0.2, result
        expect(page.get_by_test_id("bond-offer")).to_contain_text("council allows no new debt")
        tax.fill("25")
        tax.press("Enter")
        expect(page.locator("#notification")).to_contain_text("at most 20% for homes")
        expect(tax).to_have_value("20")
        game.load(game.save())
        assert game.save()["elections"] == [result]
        page.get_by_test_id("tab-city").click()
        opinion = page.get_by_test_id("public-opinion")
        expect(opinion).to_contain_text("The mayor lost the last election.")


def check_grants() -> None:
    """The region offers a grant, and the mayor takes it but fails."""
    with open_game(start="play-living") as game:
        page = game.page
        game.call("setSpeed", 0)
        page.get_by_test_id("tab-city").click()
        status = page.get_by_test_id("grants")
        accept = page.locator('[data-action="accept-grant"]')
        expect(status).to_contain_text("The region offers nothing now.")
        expect(accept).to_be_hidden()
        game.step(300 - game.save()["clock"]["tick"])
        expect(status).to_contain_text("The region offers $17,000 for parks nearby")
        bargain = page.get_by_test_id("bargain")
        expect(bargain).to_contain_text("If you ask for more money, it pays $22,000")
        offered = game.save()
        page.locator('[data-action="ask-money"]').click()
        expect(page.locator("#notification")).to_contain_text("The region now offers $22,000")
        expect(status).to_contain_text("The region offers $22,000")
        expect(page.locator('[data-action="ask-time"]')).to_be_hidden()
        assert game.save()["grants"]["offer"]["asked"] == "money"
        game.load(offered)
        cash = game.save()["treasury"]["balance"]
        accept.click()
        expect(page.locator("#notification")).to_contain_text("The city got $8,500 for parks.")
        expect(status).to_contain_text("$8,500 more comes when it is done")
        expect(accept).to_be_hidden()
        save = game.save()
        assert save["treasury"]["balance"] == cash + 8_500
        assert save["grants"]["accepted"]["until"] == 900, save["grants"]
        game.load(save)
        assert game.save()["grants"] == save["grants"]
        game.step(600)
        grants = game.save()["grants"]
        assert grants["last"] == {"project": "parks", "tick": 900, "isDone": False}, grants
        assert "accepted" not in grants


def check_carbon() -> None:
    """The city measures what it emits, buys clean power and joins the agreement."""
    with open_game(start="play-living") as game:
        page = game.page
        game.call("setSpeed", 0)
        page.get_by_test_id("tab-city").click()
        footprint = page.get_by_test_id("carbon")
        agreement = page.get_by_test_id("climate-agreement")
        notice = page.locator("#notification")
        join = page.locator('[data-action="join-agreement"]')
        leave = page.locator('[data-action="leave-agreement"]')
        game.step(150 - game.save()["clock"]["tick"])
        expect(footprint).to_contain_text("269 t from power stations")
        expect(agreement).to_contain_text("Last month it would have")
        page.get_by_test_id("clean-power").select_option("0.5")
        expect(notice).to_contain_text("50% of the power is clean now.")
        page.get_by_test_id("power-sales").select_option("sell")
        expect(page.get_by_test_id("power-sales-status")).to_contain_text("It owes the city $0")
        join.click()
        expect(notice).to_contain_text("The city joined the agreement.")
        expect(join).to_be_hidden()
        leave.click()
        expect(notice).to_contain_text("The city can leave the agreement in 12 months.")
        game.step(50)
        expect(footprint).to_contain_text("134 t from power stations")
        expect(agreement).to_contain_text("The region paid $")
        save = game.save()
        assert save["carbon"]["cleanShare"] == 0.5 and save["carbon"]["joined"] == 150, save
        assert save["carbon"]["sellsPower"]
        assert save["economy"]["lastSettlement"]["climateRevenue"] > 0
        game.load(save)
        expect(page.get_by_test_id("clean-power")).to_have_value("0.5")
        expect(leave).to_be_visible()
        assert game.save() == save


def check_petitions() -> None:
    """Residents ask for parks. The mayor promises them, and breaks the promise."""
    with open_game(start="play-living") as game:
        page = game.page
        game.call("setSpeed", 0)
        page.get_by_test_id("tab-city").click()
        status = page.get_by_test_id("petitions")
        promise = page.locator('[data-action="promise-petition"]')
        decline = page.locator('[data-action="decline-petition"]')
        expect(status).to_contain_text("Nobody asks for anything now.")
        expect(promise).to_be_hidden()
        game.step(200 - game.save()["clock"]["tick"])
        expect(status).to_contain_text("residents of district 1 signed a petition")
        expect(decline).to_be_visible()
        promise.click()
        expect(page.locator("#notification")).to_contain_text(
            "You promised district 1 to do something about parks."
        )
        expect(status).to_contain_text("You have 8 months left.")
        expect(promise).to_be_hidden()
        save = game.save()
        petition = save["petitions"]["open"]
        assert petition["until"] == 600 and petition["isPromised"], petition
        game.load(save)
        assert game.save()["petitions"] == save["petitions"]
        game.step(400)
        [memory] = game.save()["petitions"]["remembered"]
        assert memory == {
            "district": 1, "about": "parks", "tick": 600, "ending": "broken",
        }, memory
        page.get_by_test_id("tab-city").click()
        if not page.get_by_test_id("past-petitions").is_visible():
            page.get_by_test_id("tab-city").click()
        expect(page.get_by_test_id("past-petitions")).to_contain_text("promise broken")


def check_protests() -> None:
    """After a broken promise people close a street, until the mayor talks with them."""
    with open_game(start="play-living") as game:
        page = game.page
        game.call("setSpeed", 0)
        page.get_by_test_id("tab-city").click()
        status = page.get_by_test_id("protests")
        talk = page.locator('[data-action="talk-with-protesters"]')
        police = page.locator('[data-action="clear-protest"]')
        expect(status).to_contain_text("Nobody marches now.")
        expect(talk).to_be_hidden()
        game.step(200 - game.save()["clock"]["tick"])
        page.locator('[data-action="promise-petition"]').click()
        # People who are content would forgive the mayor.
        page.get_by_test_id("tab-budget").click()
        tax = page.locator('[data-tax="residential"]')
        tax.fill("25")
        tax.press("Enter")
        page.get_by_test_id("tab-city").click()
        game.step(400)
        expect(status).to_contain_text("of district 1 march for")
        expect(page.get_by_test_id("protest-votes")).to_contain_text("If you wait")
        incidents = lambda: game.save()["transportation3R"]["incidents"]["incidents"]
        closed = lambda: [it for it in incidents() if it["id"].startswith("march:")]
        assert len(closed()) == 1, closed()
        police.click()
        expect(page.locator("#notification")).to_contain_text("There is no police station")
        save = game.save()
        game.load(save)
        assert game.save()["protests"] == save["protests"]
        talk.click()
        expect(page.locator("#notification")).to_contain_text("You talked with")
        expect(status).to_contain_text("After talks, district 1 expects")
        expect(talk).to_be_hidden()
        assert closed() == []


def cell_width(game) -> float:
    return game.on_page(10, 9)[0] - game.on_page(9, 9)[0]


def check_keys() -> None:
    """Players without a mouse build, look around and find out what each key does."""
    with open_game(1100, 700, start="play-living") as game:
        page = game.page
        page.emulate_media(reduced_motion="reduce")
        game.call("setSpeed", 0)
        page.evaluate("() => document.activeElement.blur()")
        name, hint = page.locator("[data-tool-name]"), page.locator("[data-tool-hint]")
        note = page.get_by_test_id("edit-preview")
        roads = lambda save: {(it["x"], it["y"]) for it in save["roads"]["cells"]}

        def mark(cell: tuple[int, int]) -> None:
            """Goes there with the arrows."""
            page.keyboard.press("Shift+ArrowRight")
            for _ in range(200):
                x, y = game.state()["marked"]
                if (x, y) == cell:
                    return
                if x != cell[0]:
                    key = "ArrowRight" if x < cell[0] else "ArrowLeft"
                else:
                    key = "ArrowDown" if y < cell[1] else "ArrowUp"
                page.keyboard.press(f"Shift+{key}")
            raise AssertionError(f"{cell} is out of reach")

        # A building: the note says what will come of it, and nothing is built before Enter.
        before = game.save()
        page.keyboard.press("h")
        mark((50, 40))
        expect(name).to_have_text("Hotel at 50, 40")
        expect(note).to_contain_text("$45,000")
        expect(hint).to_contain_text("Enter to go on, Esc to stop.")
        assert game.save() == before, "marking a cell must not change the city"
        x, y = game.call("point", 50, 40)
        box = page.locator("#world").bounding_box()
        assert 0 < x < box["width"] and 0 < y < box["height"], "the marked cell left the picture"
        page.keyboard.press("Enter")
        expect(page.locator("#notification")).to_contain_text("Hotel placed.")
        assert game.save()["hotels"]["buildings"][0]["x"] == 50
        page.keyboard.press("Control+z")
        assert "hotels" not in game.save()

        # A road needs a start and an end. Esc forgets the start first.
        page.keyboard.press("r")
        mark((50, 38))
        old = roads(game.save())
        page.keyboard.press("Enter")
        page.keyboard.press("Shift+ArrowRight")
        page.keyboard.press("Escape")
        assert game.state()["marked"] == [51, 38]
        assert roads(game.save()) == old
        page.keyboard.press("Enter")
        page.keyboard.press("Shift+ArrowRight")
        page.keyboard.press("Shift+ArrowRight")
        expect(hint).to_contain_text("Enter")
        page.keyboard.press("Enter")
        assert roads(game.save()) - old == {(51, 38), (52, 38), (53, 38)}, game.notice()
        page.keyboard.press("Escape")
        assert game.state()["marked"] is None
        expect(name).to_have_text("Local road")

        # The Inspector, and the mouse takes over when it moves.
        page.keyboard.press("i")
        mark((50, 41))
        page.keyboard.press("Enter")
        assert game.state()["selected"] == {"x": 50, "y": 41}
        page.mouse.move(500, 300)
        page.mouse.move(520, 310)
        assert game.state()["marked"] is None

        # Panels, time and the map.
        page.keyboard.press("Shift+Digit5")
        expect(page.locator("#dock-budget")).to_be_visible()
        page.keyboard.press("Shift+Digit5")
        expect(page.locator("#dock-budget")).to_be_hidden()
        for key, speed in ((".", 1), (".", 2), (".", 4), (".", 4), (",", 2), (",", 1), (",", 0)):
            page.keyboard.press(key)
            assert game.state()["speed"] == speed, (key, speed)
        zoom = game.state()["zoom"]
        page.keyboard.press("+")
        assert game.state()["zoom"] > zoom
        page.keyboard.press("-")
        assert abs(game.state()["zoom"] - zoom) < 0.01
        page.keyboard.press("Control+s")
        expect(page.locator("#notification")).to_contain_text("aved")

        # Fields keep their keys.
        page.keyboard.press("/")
        page.keyboard.type("r.+?")
        expect(page.locator("#search")).to_have_value("r.+?")
        assert game.state()["speed"] == 0 and game.state()["tool"] == "inspect"
        page.evaluate("() => document.activeElement.blur()")

        # The list shows every key at any size, and can be read and closed without a mouse.
        for percent in ("100", "150"):
            for strength, limits in (("standard", (4.5, 3)), ("strong", (7, 4.5))):
                page.get_by_test_id("text-size").select_option(percent)
                page.get_by_test_id("contrast").select_option(strength)
                page.evaluate("() => document.activeElement.blur()")
                page.keyboard.press("?")
                keys = page.locator("#keys")
                expect(keys).to_be_visible()
                box = keys.bounding_box()
                assert box["x"] >= 0 and box["y"] >= 0, box
                assert box["x"] + box["width"] <= 1100 and box["y"] + box["height"] <= 700, box
                assert not low_contrast(page, *limits)
                listed = page.get_by_test_id("key-list")
                assert listed.evaluate("it => it.scrollWidth <= it.clientWidth"), percent
                expect(listed.locator("dt")).to_have_count(66)
                expect(page.get_by_test_id("close-keys")).to_be_in_viewport()
                page.keyboard.press("r")
                assert game.state()["tool"] == "inspect", "keys for the map work in the list"
                page.keyboard.press("Escape")
                expect(keys).to_be_hidden()


def check_key_preferences() -> None:
    """Change a shortcut with a keyboard, keep it outside the save, reject conflicts and reset it."""
    with open_game(1024, 650, start="play-living") as game:
        page = game.page
        game.call("setSpeed", 0)
        original = game.save()

        def editor():
            page.locator("#world").focus()
            page.keyboard.press("?")
            expect(page.locator("#keys")).to_be_visible()
            summary = page.locator("#keys summary")
            if not page.locator("#binding-action").is_visible():
                summary.focus()
                page.keyboard.press("Enter")

        editor()
        page.get_by_label("Action", exact=True).select_option("road-local")
        shortcut = page.get_by_label("Shortcut", exact=True)
        apply = page.get_by_role("button", name="Apply shortcut")
        shortcut.select_option("I")
        apply.focus()
        page.keyboard.press("Enter")
        expect(page.locator("#binding-result")).to_contain_text("already uses")
        shortcut.select_option("Shift+I")
        apply.focus()
        page.keyboard.press("Enter")
        expect(page.locator("#binding-result")).to_contain_text("Shortcut saved")
        expect(page.get_by_test_id("key-list")).to_contain_text("Shift+I")
        page.keyboard.press("Escape")
        page.locator("#world").focus()
        page.keyboard.press("r")
        assert game.state()["tool"] == "inspect"
        page.keyboard.press("Shift+i")
        assert game.state()["tool"] == "road-local"
        assert game.save() == original, "changing a shortcut edited a paused city"
        page.reload()
        page.locator('[data-do="play"]').click()
        page.locator("#world").focus()
        page.keyboard.press("Shift+i")
        assert game.state()["tool"] == "road-local"
        expect(page.get_by_test_id("tool-road-local")).to_have_attribute("aria-label", "Local road (Shift+I)")
        page.keyboard.press("/")
        page.keyboard.type("r")
        expect(page.locator("#search")).to_have_value("r")
        assert game.state()["tool"] == "road-local", "typing fired a game shortcut"
        editor()
        page.get_by_role("button", name="Restore all defaults").focus()
        page.keyboard.press("Enter")
        expect(page.locator("#binding-result")).to_contain_text("Default shortcuts restored")
        page.keyboard.press("Escape")
        page.locator("#world").focus()
        page.keyboard.press("i")
        page.keyboard.press("r")
        assert game.state()["tool"] == "road-local"
        assert page.evaluate("localStorage.getItem('civic-foundry-keybindings-v1')") is None


def check_reading() -> None:
    """Players enlarge the texts and make them stand out. Nothing gets out of reach."""
    with open_game(1100, 700, start="play-living") as game:
        page = game.page
        # Messages that fade are faint on purpose.
        page.emulate_media(reduced_motion="reduce")
        game.call("setSpeed", 0)
        root, size = page.locator("html"), page.get_by_test_id("text-size")
        contrast = page.get_by_test_id("contrast")
        tab = page.get_by_test_id("tab-city")
        cell = cell_width(game)
        saved = game.save()
        for strength, limits in (("standard", (4.5, 3)), ("strong", (7, 4.5))):
            contrast.select_option(strength)
            for percent in ("100", "115", "130", "150"):
                size.select_option(percent)
                expect(root).to_have_attribute("style", f"--size: {int(percent) / 100:g};")
                where = f"at {percent}% with {strength} contrast"
                for panel in PANELS:
                    page.get_by_test_id(f"tab-{panel}").click()
                    expect(page.locator(f"#dock-{panel}")).to_be_visible()
                    faint, lost = low_contrast(page, *limits), out_of_reach(page)
                    assert not faint, f"{panel} {where}: {faint}"
                    assert not lost, f"{panel} {where}: {lost}"
                    covers = covers_close(page)
                    assert not covers, f"{panel} {where}: {covers} over Close"
                for group in page.locator(".tool-filters button").all():
                    group.click()
                    name, lost = group.text_content(), out_of_reach(page)
                    faint = low_contrast(page, *limits)
                    assert not faint, f"{name} {where}: {faint}"
                    assert not lost, f"{name} {where}: {lost}"
        assert game.save() == saved
        assert tab.locator("svg").bounding_box()["width"] > 24, "the panels did not grow"
        assert abs(cell_width(game) - cell) < 0.01, "the map got another size"

        page.reload()
        expect(root).to_have_attribute("data-contrast", "strong")
        expect(size).to_have_value("150")
        expect(contrast).to_have_value("strong")
    with open_game(start=None) as game:
        page = game.page
        assert not low_contrast(page, 4.5, 3)
        page.emulate_media(contrast="more")
        page.reload()
        expect(page.locator("html")).to_have_attribute("data-contrast", "strong")
        assert not low_contrast(page, 7, 4.5)


def check_inspector_reading() -> None:
    """Players can read all that the Inspector says of each kind of place."""
    with open_game(start="play-living") as game:
        page = game.page
        page.emulate_media(reduced_motion="reduce")
        game.call("setSpeed", 0)
        save = game.save()
        kinds = {}
        for it in save["buildings"]["items"]:
            place = it["id"].removeprefix("building:lot:").split(",")
            kinds.setdefault(it["definitionId"].split("_")[0], tuple(map(int, place)))
        assert len(kinds) == 3, kinds
        x, y = kinds["residential"]
        road = min(save["roads"]["cells"], key=lambda it: (it["y"], it["x"]))
        kinds |= {"land": (x, 20), "power": (49, 30), "road": (road["x"], road["y"])}
        for strength, limits in (("standard", (4.5, 3)), ("strong", (7, 4.5))):
            page.get_by_test_id("contrast").select_option(strength)
            for kind, (x, y) in kinds.items():
                game.call("inspect", x, y)
                expect(page.locator("#inspector-content")).to_be_visible()
                page.evaluate("""() => {
                    const all = document.querySelectorAll("#inspector-content details");
                    all.forEach((it) => { it.open = true; });
                }""")
                faint = low_contrast(page, *limits)
                assert not faint, f"{kind} with {strength} contrast: {faint}"


def check_term_charter() -> None:
    """Opt in through the city panel. After a win, the outgoing mayor cannot campaign."""
    with open_game(start="play-living") as game:
        page = game.page
        game.call("setSpeed", 0)
        page.get_by_test_id("tab-city").click()
        charter = page.get_by_role("button", name="Adopt permanent two-term limit")
        status = page.locator("[data-term-charter]")
        expect(status).to_contain_text("No term limit.")
        charter.click()
        expect(charter).to_be_disabled()
        expect(status).to_contain_text("First term.")
        saved = game.save()
        assert saved["charterAdopted"] == saved["clock"]["tick"]
        # Advance a real city, then set only the ballot outcome: unrelated saved state
        # stays at its actual date, without relying on city balance to win reelection.
        game.step(1200 - saved["clock"]["tick"])
        saved = game.save()
        saved["elections"][-1].update(votesFor=60, votesAgainst=30)
        saved["elections"][-1].pop("taxLimit", None)
        saved.pop("councilLeader", None)
        game.load(saved)
        game.step(900)
        expect(status).to_contain_text("Second and final term.")
        expect(page.locator('[data-action="start-campaign"]')).to_be_disabled()
        expect(page.get_by_test_id("campaign-offer")).to_contain_text("open election")
        expect(page.locator('[data-action="give-promise"]')).to_be_disabled()


def check_campaign() -> None:
    """Before an election, the mayor pays to talk about one topic."""
    with open_game(start="play-living") as game:
        page = game.page
        game.call("setSpeed", 0)
        page.get_by_test_id("tab-city").click()
        offer = page.get_by_test_id("campaign-offer")
        start = page.locator('[data-action="start-campaign"]')
        expect(offer).to_contain_text("Campaigns start 6 months before an election.")
        expect(start).to_be_disabled()
        game.step(900 - game.save()["clock"]["tick"])
        opponent = game.save()["opponent"]
        assert opponent["tick"] == 900, opponent
        opinion = page.get_by_test_id("public-opinion")
        expect(opinion).to_contain_text("stands against you and calls for")
        expect(opinion).to_contain_text("If nobody stood against you")
        topic = page.get_by_test_id("campaign-topic")
        for name in topic.locator("option").evaluate_all("all => all.map(it => it.value)"):
            topic.select_option(name)
            expect(offer).to_contain_text("for you with this campaign")
        promise = page.locator('[data-action="give-promise"]')
        promised = page.get_by_test_id("promise-offer")
        topic.select_option("homes")
        expect(promised).to_contain_text("A promise wins 3 of 100 votes")
        promise.click()
        expect(page.locator("#notification")).to_contain_text("You promised to improve the cost of homes")
        expect(promised).to_contain_text("You promised to improve the cost of homes")
        expect(promise).to_be_disabled()
        given = game.save()["promise"]
        assert given["tick"] == 900 and given["topic"] == "homes", given
        topic.select_option("supply")
        cash = game.save()["treasury"]["balance"]
        start.click()
        expect(page.locator("#notification")).to_contain_text("campaign about power and water")
        expect(offer).to_contain_text("You campaign about power and water")
        expect(start).to_be_disabled()
        save = game.save()
        assert save["campaign"] == {"tick": 900, "topic": "supply"}, save["campaign"]
        assert save["treasury"]["balance"] < cash
        game.load(save)
        assert game.save()["campaign"] == save["campaign"]
        assert game.save()["opponent"] == opponent
        game.step(300)
        assert "campaign" not in game.save()
        assert "opponent" not in game.save()
        assert game.save()["promise"]["topic"] == "homes"
        assert len(game.save()["elections"]) == 1


def check_referendum() -> None:
    """After a lost election, the mayor asks voters to allow higher taxes."""
    with open_game(start="play-living") as game:
        page = game.page
        game.call("setSpeed", 0)
        page.get_by_test_id("tab-city").click()
        offer = page.get_by_test_id("referendum-offer")
        call = page.locator('[data-action="call-referendum"]')
        expect(offer).to_contain_text("The council forbids nothing now")
        expect(call).to_be_disabled()
        game.step(1_200 - game.save()["clock"]["tick"])
        save = game.save()
        rates = {"residential": 0.1, "commercial": 0.1, "industrial": 0.1}
        save["elections"][0] |= {"votesFor": 0, "taxLimit": rates}
        # Without a leader, the council does not stop to watch the money when the city gets better.
        save.pop("councilLeader", None)
        game.load(save)
        question = page.get_by_test_id("referendum-question")
        for name in question.locator("option").evaluate_all("all => all.map(it => it.value)"):
            question.select_option(name)
            expect(offer).to_contain_text("The vote is in 3 months. If they voted today:")
        question.select_option("taxes-5")
        cash = game.save()["treasury"]["balance"]
        call.click()
        told = page.locator("#notification")
        expect(told).to_contain_text("Residents will vote on taxes up to 5 points higher at tick 1,350.")
        expect(offer).to_contain_text("Residents vote on taxes up to 5 points higher in 3 months.")
        expect(call).to_be_disabled()
        save = game.save()
        assert save["referendums"] == [{"tick": 1_200, "question": {"taxes": {"points": 5}}}]
        assert save["treasury"]["balance"] < cash
        game.load(save)
        assert game.save()["referendums"] == save["referendums"]
        game.step(150)
        expect(page.get_by_test_id("referendum-answers")).to_contain_text("Residents said")
        save = game.save()
        save["referendums"][0]["result"] = {"eligible": 122, "yes": 40, "no": 20}
        game.load(save)
        expect(page.get_by_test_id("public-opinion")).to_contain_text("at most 15% for homes")
        page.get_by_test_id("tab-news").click()
        expect(page.get_by_test_id("news")).to_contain_text("Residents said yes")
        game.step(1_050)
        assert "referendums" not in game.save()


def check_sounds() -> None:
    """The city sounds like what is on the screen, once the player wants to hear it."""
    with open_game(start="play-living") as game:
        page = game.page
        sound = lambda: game.state()["sound"]
        volumes = lambda: {name: it["volume"] for name, it in sound()["voices"].items()}
        choice = page.get_by_test_id("volume")
        assert choice.input_value() == "off" and not sound()["isPlaying"], sound()
        game.call("setSpeed", 0)
        game.step(100)
        choice.select_option("medium")
        page.locator("#world").click(position={"x": 600, "y": 400})
        page.wait_for_function("() => JSON.parse(window.__civicApp.state()).sound.isPlaying")
        page.wait_for_timeout(400)
        assert not any(volumes().values()), "it is loud while the city stands still"
        game.call("setSpeed", 1)
        page.wait_for_function(
            "() => JSON.parse(window.__civicApp.state()).sound.voices.traffic.volume > 0"
        )
        near = volumes()["traffic"]
        # Each kind of sound has a volume of its own.
        page.get_by_test_id("sound-groups").click()
        page.get_by_test_id("volume-weather").select_option("quiet")
        page.get_by_test_id("volume-traffic").select_option("off")
        page.wait_for_function(
            "() => JSON.parse(window.__civicApp.state()).sound.voices.traffic.volume === 0"
        )
        assert sound()["isPlaying"], "only one kind of sound is off"
        page.get_by_test_id("volume-traffic").select_option("loud")
        page.wait_for_function(
            "() => JSON.parse(window.__civicApp.state()).sound.voices.traffic.volume > 0"
        )
        game.call("lookAt", 1, 1)
        page.wait_for_timeout(500)
        far = volumes()["traffic"]
        assert far < near, (near, far)
        page.reload()
        page.wait_for_function("() => window.__civicApp")
        assert choice.input_value() == "medium", "the volume was forgotten"
        kinds = page.locator("[data-sound-group]")
        kept = {it.get_attribute("data-sound-group"): it.input_value() for it in kinds.all()}
        assert kept == {
            "traffic": "loud",
            "works": "loud",
            "people": "loud",
            "weather": "quiet",
        }, kept
        choice.select_option("off")
        assert not sound()["isPlaying"] and not any(volumes().values()), sound()
        assert "sound" not in game.save()


def check_sound_captions() -> None:
    """Players read what could be heard, also without sound, and the browser keeps the choice."""
    with open_game(start="play-living") as game:
        page = game.page
        line, choice = page.get_by_test_id("sound-caption"), page.get_by_test_id("sound-captions")
        assert page.get_by_test_id("volume").input_value() == "off"
        expect(line).to_be_hidden()
        game.call("setSpeed", 0)
        game.step(100)
        choice.select_option("on")
        expect(line).to_have_text("Quiet")
        game.call("setSpeed", 1)
        expect(line).to_contain_text("Traffic")
        assert not game.state()["sound"]["isPlaying"], "captions play sounds"
        # What players turned off is not in the captions.
        page.get_by_test_id("sound-groups").click()
        page.get_by_test_id("volume-traffic").select_option("off")
        expect(line).not_to_contain_text("Traffic")
        page.reload()
        page.wait_for_function("() => window.__civicApp")
        assert choice.input_value() == "on", "the choice was forgotten"
        choice.select_option("off")
        expect(line).to_be_hidden()


def check_hotels() -> None:
    """Visitors come to a hotel, and players see them and what they pay."""
    with open_game(start="play-living") as game:
        page = game.page
        inspector = page.locator("#inspector-content")
        game.call("setSpeed", 0)
        cash = game.save()["treasury"]["balance"]
        page.evaluate("() => document.activeElement.blur()")
        page.keyboard.press("h")
        game.call("lookAt", 50, 40)
        game.click_cell(50, 40)
        expect(page.locator("#notification")).to_contain_text("Hotel placed.")
        save = game.save()
        assert save["hotels"]["buildings"] == [
            {"x": 50, "y": 40, "kind": "hotel", "guests": [0, 0]}
        ]
        assert save["treasury"]["balance"] == cash - 45_000
        residents = population(game.save())
        game.step(100)
        save = game.save()
        guests = sum(save["hotels"]["buildings"][0]["guests"])
        assert 0 < guests <= 40, guests
        assert population(save) - residents <= 4, "visitors count as residents"
        game.call("inspect", 50, 40)
        expect(inspector).to_contain_text(f"Guests: {guests} of 40")
        page.get_by_test_id("tab-budget").click()
        statement = page.locator("[data-municipal-cash-statement]")
        expect(statement).to_contain_text(f"1 hotel: {guests} of 40 guests.")
        page.evaluate("() => document.activeElement.blur()")
        page.keyboard.press("b")
        game.call("lookAt", 50, 40)
        game.click_cell(50, 40)
        assert not game.save().get("hotels", {}).get("buildings")


def check_festivals() -> None:
    """A player plans a festival in a park, and people come and pay."""
    with open_game(start="play-living") as game:
        page = game.page
        inspector = page.locator("#inspector-content")
        message = page.locator("#notification")
        game.call("setSpeed", 0)
        page.evaluate("() => document.activeElement.blur()")
        page.keyboard.press("k")
        game.call("lookAt", 50, 40)
        game.click_cell(50, 40)
        expect(message).to_contain_text("Pocket park placed.")
        cash = game.save()["treasury"]["balance"]
        game.call("inspect", 50, 40)
        expect(inspector).to_contain_text("There is room for 120 people.")
        is_inside = inspector.evaluate("it => it.scrollWidth <= it.clientWidth")
        assert is_inside, "the form is wider than the Inspector"
        page.get_by_test_id("festival-date").select_option("300")
        page.get_by_test_id("festival-price").select_option("10")
        page.get_by_test_id("festival-plan").click()
        expect(message).to_contain_text("Festival planned for $740.")
        expect(inspector).to_contain_text("A ticket costs $10.")
        save = game.save()
        assert save["festivals"] == {"planned": {"x": 50, "y": 40, "tick": 300, "price": 10}}
        assert save["treasury"]["balance"] == cash - 740
        page.get_by_test_id("festival-yearly").click()
        expect(inspector).to_contain_text("It is held again each year.")
        assert game.save()["festivals"]["yearly"]["tick"] == 900
        page.get_by_test_id("festival-off").click()
        expect(message).to_contain_text("The festival is off. $370 came back.")
        page.get_by_test_id("festival-date").select_option("300")
        page.get_by_test_id("festival-price").select_option("10")
        page.get_by_test_id("festival-plan").click()
        page.get_by_test_id("festival-once").click()
        expect(message).to_contain_text("no longer held each year")
        assert "yearly" not in game.save()["festivals"]
        game.step(300 - save["clock"]["tick"])
        last = game.save()["festivals"]["last"]
        assert last["tick"] == 300 and 0 < last["people"] <= 120, last
        expect(message).to_contain_text(f"{last['people']} people came to the festival")
        game.call("inspect", 50, 40)
        expect(inspector).to_contain_text("The last one: ")
        expect(page.get_by_test_id("festival-plan")).to_be_enabled()


def check_stadium() -> None:
    """A player builds a stadium, sets the price, and people pay for a match."""
    with open_game(start="play-living") as game:
        page = game.page
        inspector = page.locator("#inspector-content")
        message = page.locator("#notification")
        game.call("setSpeed", 0)
        page.evaluate("() => document.activeElement.blur()")
        page.keyboard.press("f")
        game.call("lookAt", 50, 40)
        game.click_cell(50, 40)
        expect(message).to_contain_text("Stadium placed.")
        game.call("inspect", 50, 40)
        expect(inspector).to_contain_text("Room for 1,200 people")
        is_inside = inspector.evaluate("it => it.scrollWidth <= it.clientWidth")
        assert is_inside, "the form is wider than the Inspector"
        page.get_by_test_id("stadium-price").select_option("10")
        page.get_by_test_id("stadium-set-price").click()
        expect(message).to_contain_text("A ticket costs $10 now.")
        save = game.save()
        assert save["stadium"] == {"x": 50, "y": 40, "price": 10}, save["stadium"]
        game.step(200 - save["clock"]["tick"])
        [match] = game.save()["stadium"]["matches"]
        assert match["tick"] == 200 and 0 < match["people"] <= 1200, match
        game.call("inspect", 50, 40)
        expect(inspector).to_contain_text(f"with {match['people']} people")
        expect(page.get_by_test_id("stadium-price")).to_have_value("10")


def check_college() -> None:
    """A player builds a college, plans its courses, and workers come to learn."""
    with open_game(start="play-living") as game:
        page = game.page
        inspector = page.locator("#inspector-content")
        message = page.locator("#notification")
        game.call("setSpeed", 0)
        page.evaluate("() => document.activeElement.blur()")
        page.keyboard.press("x")
        game.call("lookAt", 50, 40)
        game.click_cell(50, 40)
        expect(message).to_contain_text("College placed.")
        game.call("inspect", 50, 40)
        expect(inspector).to_contain_text("Teaches: trades, with 20 places")
        is_inside = inspector.evaluate("it => it.scrollWidth <= it.clientWidth")
        assert is_inside, "the form is wider than the Inspector"
        page.get_by_test_id("college-course").select_option("Degrees")
        page.get_by_test_id("college-places").select_option("40")
        page.get_by_test_id("college-set-courses").click()
        expect(message).to_contain_text("The college teaches degrees now, with 40 places.")
        page.get_by_test_id("tuition-fee").select_option("10")
        page.get_by_test_id("scholarships").select_option("yes")
        page.get_by_test_id("tuition-set").click()
        expect(message).to_contain_text("Students pay $10 a month.")
        page.get_by_test_id("research-effort").select_option("Large")
        page.get_by_test_id("research-fund").click()
        expect(message).to_contain_text("The city pays $4,000 each month for research.")
        assert game.save()["research"] == {"effort": "large", "knowledge": 0}, game.save()["research"]
        save = game.save()
        college = save["training"]["college"]
        assert college == {
            "x": 50, "y": 40, "course": "degrees", "places": 40, "students": 0, "tuition": 10,
            "scholarships": True,
        }, college
        game.step(200 - save["clock"]["tick"])
        training = game.save()["training"]
        assert 0 < training["college"]["students"] <= 40, training
        trades, degrees = training["graduates"]
        assert trades == 0 and degrees > 0, training
        expect(page.get_by_test_id("college-course")).to_have_value("Degrees")
        expect(page.get_by_test_id("tuition-fee")).to_have_value("10")
        expect(page.get_by_test_id("scholarships")).to_have_value("yes")
        assert 0 < game.save()["research"]["knowledge"] < 0.1
        expect(page.get_by_test_id("research-effort")).to_have_value("Large")


def check_shelters() -> None:
    """A player builds a shelter, chooses its beds, and those without a home stay."""
    with open_game(start="play-living") as game:
        page = game.page
        inspector = page.locator("#inspector-content")
        message = page.locator("#notification")
        game.call("setSpeed", 0)
        page.evaluate("() => document.activeElement.blur()")
        page.keyboard.press("z")
        game.call("lookAt", 50, 40)
        game.click_cell(50, 40)
        expect(message).to_contain_text("Shelter placed.")
        game.call("inspect", 50, 40)
        expect(inspector).to_contain_text("20 beds and 2 staff")
        is_inside = inspector.evaluate("it => it.scrollWidth <= it.clientWidth")
        assert is_inside, "the form is wider than the Inspector"
        page.get_by_test_id("shelter-beds").select_option("40")
        page.get_by_test_id("shelter-set-beds").click()
        expect(message).to_contain_text("The shelter has 40 beds now.")
        save = game.save()
        assert save["shelters"] == [{"x": 50, "y": 40, "beds": 40}], save["shelters"]
        game.call("inspect", 50, 40)
        expect(page.get_by_test_id("shelter-beds")).to_have_value("40")


def check_city_homes() -> None:
    """A player clears a lot, builds homes for the city there, and people move in."""
    with open_game(start="play-living") as game:
        page = game.page
        inspector = page.locator("#inspector-content")
        message = page.locator("#notification")
        game.call("setSpeed", 0)
        homes = [
            it["id"].removeprefix("building:lot:")
            for it in game.save()["buildings"]["items"]
            if it["definitionId"].startswith("residential_")
        ]
        x, y = (int(it) for it in homes[0].split(","))
        game.use("bulldoze", (x, y))
        game.call("inspect", x, y)
        expect(page.get_by_test_id("public-homes")).to_contain_text("$500 a month at most")
        is_inside = inspector.evaluate("it => it.scrollWidth <= it.clientWidth")
        assert is_inside, "the form is wider than the Inspector"
        kind = page.get_by_test_id("public-homes-kind").input_value()
        page.get_by_test_id("public-homes-build").click()
        expect(message).to_contain_text("The city builds homes for")
        expect(page.get_by_test_id("public-homes")).to_have_count(0)
        expect(inspector).to_contain_text("Owner: The city.")
        save = game.save()
        assert save["publicHomes"] == {"buildings": [{"x": x, "y": y}], "collected": 0}
        built = {it["id"]: it["definitionId"] for it in save["buildings"]["items"]}
        assert built[f"building:lot:{x},{y}"] == kind, built
        game.step(300)
        save = game.save()
        assert save["publicHomes"]["collected"] > 0, save["publicHomes"]
        assert save["economy"]["lastSettlement"]["publicRentRevenue"] > 0
        game.call("inspect", x, y)
        expect(inspector).to_contain_text("each month · Upkeep:")


def check_compensation() -> None:
    """Players see what the owner of a home gets before they tear it down, and can undo it."""
    with open_game(start="play-living") as game:
        page = game.page
        inspector = page.locator("#inspector-content")
        game.call("setSpeed", 0)
        before = game.save()
        items = before["buildings"]["items"]
        homes = (it for it in items if it["definitionId"].startswith("residential_"))
        x, y = (int(it) for it in next(homes)["id"].removeprefix("building:lot:").split(","))
        game.call("inspect", x, y)
        expect(inspector).to_contain_text("Tearing it down costs the city $")
        page.get_by_test_id("tool-bulldoze").click()
        page.mouse.move(*game.on_page(x, y))
        note = page.get_by_test_id("edit-preview")
        expect(note).to_contain_text("for the owner")
        price = float(note.inner_text().rsplit("$", 1)[1].replace(",", ""))
        assert price > 1_000, note.inner_text()
        page.mouse.click(*game.on_page(x, y))
        expect(note).to_be_hidden()
        after = game.save()
        paid = before["treasury"]["balance"] - after["treasury"]["balance"]
        assert abs(paid - price) < 1, (paid, price)
        page.keyboard.press("Control+z")
        assert game.save() == before, "undo did not bring the home and the money back"


def check_firm_moves() -> None:
    """Players read what becomes of a firm before they tear down its building."""
    with open_game(start="play-living") as game:
        page = game.page
        game.call("setSpeed", 0)
        game.step(630 - game.save()["clock"]["tick"])
        firms = lambda: game.save()["economyDomain"]["firms"]["firms"]
        firm = next(it for it in firms() if it["status"] != "closed" and it["filledJobs"])
        x, y = (int(it) for it in firm["buildingId"].removeprefix("building:lot:").split(","))
        game.call("inspect", x, y)
        inspector = page.locator("#inspector-content")
        expect(inspector).to_contain_text("Without this building, the firm ")
        page.get_by_test_id("tool-bulldoze").click()
        page.mouse.move(*game.on_page(x, y))
        expect(page.get_by_test_id("edit-preview")).to_contain_text("its firm closes")
        page.mouse.click(*game.on_page(x, y))
        after = next(it for it in firms() if it["id"] == firm["id"])
        assert after["status"] == "closed", after


def check_banks() -> None:
    """Players read who has money in the bank and who owes it."""
    with open_game(start="play-living") as game:
        game.call("setSpeed", 0)
        game.page.get_by_test_id("tab-economy").click()
        game.step(1_000 - game.save()["clock"]["tick"])
        banks = game.page.get_by_test_id("banks")
        for name in ("Households", "Buyers of homes", "Owners and developers", "Firms"):
            expect(banks).to_contain_text(name)
        expect(banks).to_contain_text("of what they owe as interest")
        expect(banks).to_contain_text("Loans at risk")


def check_wind_and_sun() -> None:
    """A player rebuilds a power station for wind and then for sun, and the save keeps it."""
    with open_game(start="play-living") as game:
        page = game.page
        inspector = page.locator("#inspector-content")
        message = page.locator("#notification")
        game.call("setSpeed", 0)
        save = game.save()
        save["treasury"]["balance"] += 100_000
        game.load(save)

        def station() -> dict:
            items = game.save()["utilities"]["facilities"]
            return next(it for it in items if it["type"] == "power")

        plant = station()
        assert "source" not in plant, plant
        expect(page.get_by_test_id("battery")).to_have_count(0)
        x, y = int(plant["x"]), int(plant["y"])
        game.call("inspect", x, y)
        expect(page.get_by_test_id("power-source")).to_contain_text("This station runs on gas")
        is_inside = inspector.evaluate("it => it.scrollWidth <= it.clientWidth")
        assert is_inside, "the form is wider than the Inspector"
        balance = game.save()["treasury"]["balance"]
        page.get_by_test_id("power-source-select").select_option("Wind")
        page.get_by_test_id("power-source-build").click()
        expect(message).to_contain_text("The station runs on wind now. That cost $14,000.")
        expect(inspector).to_contain_text("Wind park")
        expect(inspector).to_contain_text("In this weather it can give")
        assert station()["source"] == "wind"
        assert balance - game.save()["treasury"]["balance"] == 14_000
        game.step(50)
        page.get_by_test_id("tab-city").click()
        expect(page.locator("body")).to_contain_text("from the city's wind and sun")
        game.load(game.save())
        assert station()["source"] == "wind"
        game.call("inspect", x, y)
        page.get_by_test_id("power-source-select").select_option("Sun")
        page.get_by_test_id("power-source-build").click()
        expect(inspector).to_contain_text("Solar park")
        assert station()["source"] == "sun"
        balance = game.save()["treasury"]["balance"]
        page.get_by_test_id("battery-build").click()
        expect(message).to_contain_text("The park has a battery now. That cost $9,000.")
        assert balance - game.save()["treasury"]["balance"] == 9_000
        expect(page.get_by_test_id("battery-build")).to_have_count(0)
        expect(inspector).to_contain_text("Battery: 0% full, with 0 of 1500 units.")
        expect(page.get_by_test_id("batteries")).to_contain_text("1 battery")
        save = game.save()
        parks = save["utilities"]["facilities"]
        next(it for it in parks if it.get("source") == "sun")["battery"] = 600
        game.load(save)
        assert station()["battery"] == 600
        game.call("inspect", x, y)
        expect(inspector).to_contain_text("Battery: 40% full, with 600 of 1500 units.")


def check_scandal() -> None:
    """The mayor pays auditors, reads of a scandal, denies it, and the save keeps it."""
    with open_game(start="play-living") as game:
        page = game.page
        message = page.locator("#notification")
        game.call("setSpeed", 0)
        assert "oversight" not in game.save()
        page.get_by_test_id("tab-city").click()
        status = page.get_by_test_id("oversight")
        expect(status).to_contain_text("Auditors would cost $")
        page.get_by_test_id("auditors").select_option("paid")
        expect(message).to_contain_text("Auditors look at the books")
        expect(status).to_contain_text("Auditors look at the books for $")
        save = game.save()
        assert save["oversight"] == {"auditors": True}, save["oversight"]
        tick = save["clock"]["tick"]
        save["oversight"] = {"scandal": {"since": tick, "taken": 900}, "distrust": 0.05}
        game.load(save)
        expect(page.get_by_test_id("auditors")).to_have_value("none")
        scandal = page.get_by_test_id("scandal")
        expect(scandal).to_contain_text("somebody in city hall took $900")
        page.locator('[data-action="deny-fraud"]').click()
        expect(message).to_contain_text("Now reporters look for a proof.")
        expect(page.locator('[data-action="admit-fraud"]')).to_be_hidden()
        assert game.save()["oversight"]["scandal"]["denied"]
        game.load(save)
        page.locator('[data-action="admit-fraud"]').click()
        expect(scandal).to_contain_text("The city got $450 back.")
        assert "scandal" not in game.save()["oversight"]
        trial = page.get_by_test_id("trial")
        expect(trial).to_contain_text("still have $450. Lawyers cost $145 now.")
        page.locator('[data-action="sue-for-fraud"]').click()
        expect(trial).to_contain_text("The city is in court to get $450 back.")
        expect(page.locator('[data-action="sue-for-fraud"]')).to_be_hidden()
        save = game.save()
        assert save["oversight"]["trial"]["claim"] == 450, save["oversight"]
        game.load(save)
        game.step(250)
        expect(trial).to_contain_text("in court and")
        assert "trial" not in game.save()["oversight"]


def check_inspections() -> None:
    """Inspectors order the owner of a worn building to repair it, and the save keeps it."""
    with open_game(start="play-living") as game:
        page = game.page
        game.call("setSpeed", 0)
        save = game.save()
        assert "inspections" not in save
        worn = ("condition", "structuralCondition", "systemsCondition", "exteriorCondition")

        def wear_out(value) -> None:
            if isinstance(value, dict):
                if "structuralCondition" in value:
                    value.update(dict.fromkeys(worn, 66.0))
                for part in value.values():
                    wear_out(part)
            elif isinstance(value, list):
                for part in value:
                    wear_out(part)

        wear_out(save)
        game.load(save)
        page.get_by_test_id("tab-city").click()
        status = page.get_by_test_id("inspections-status")
        expect(status).to_contain_text("40 of 40 buildings are in a condition below 70%.")
        expect(status).to_contain_text("Inspectors could make owners repair them.")
        page.get_by_test_id("strictness").select_option("lenient")
        expect(status).to_contain_text("0 of 40 buildings are in a condition below 60%.")
        page.get_by_test_id("strictness").select_option("normal")
        page.get_by_test_id("inspections").select_option("many")
        expect(page.locator("#notification")).to_contain_text("Inspectors check buildings")
        expect(status).to_contain_text("Inspectors check 7 buildings each month for $420.")
        game.step(50)
        expect(status).to_contain_text("7 owners have to repair a building within 100 ticks.")
        page.get_by_test_id("repair-help").select_option("city")
        expect(status).to_contain_text("The city pays for the repairs of owners")
        assert game.save()["inspections"]["helps"] is True
        page.get_by_test_id("service-overlay").select_option("condition")
        expect(page.locator("#overlay-legend")).to_contain_text("Condition of buildings")
        page.get_by_test_id("service-overlay").select_option("none")
        save = game.save()
        assert len(save["inspections"]["orders"]) == 7
        game.load(save)
        expect(page.get_by_test_id("inspections")).to_have_value("many")
        game.step(100)
        expect(status).to_contain_text("So far owners repaired")


def check_heritage() -> None:
    """A player protects an old building, cannot tear it down, and ends the protection."""
    with open_game(start="play-living") as game:
        page = game.page
        inspector = page.locator("#inspector-content")
        message = page.locator("#notification")
        game.call("setSpeed", 0)
        homes = [
            it["id"].removeprefix("building:lot:")
            for it in game.save()["buildings"]["items"]
            if it["definitionId"].startswith("residential_")
        ]
        x, y = (int(it) for it in homes[0].split(","))
        game.call("inspect", x, y)
        expect(inspector).to_contain_text("Status: occupied")
        expect(page.get_by_test_id("heritage")).to_have_count(0)
        game.step(1290)
        game.call("inspect", x, y)
        expect(page.get_by_test_id("heritage")).to_contain_text("a month for repairs")
        is_inside = inspector.evaluate("it => it.scrollWidth <= it.clientWidth")
        assert is_inside, "the form is wider than the Inspector"
        page.get_by_test_id("heritage-protect").click()
        expect(message).to_contain_text("The building is protected.")
        expect(inspector).to_contain_text("Heritage: protected")
        save = game.save()
        (saved,) = save["heritage"]["buildings"]
        assert (saved["x"], saved["y"]) == (x, y) and "ends" not in saved, saved
        try:
            game.use("bulldoze", (x, y))
        except PlaywrightError as error:
            assert "the building is protected" in str(error), error
        else:
            raise AssertionError("a protected building was torn down")
        names = {it["id"] for it in game.save()["buildings"]["items"]}
        assert f"building:lot:{x},{y}" in names
        game.call("inspect", x, y)
        page.get_by_test_id("heritage-end").click()
        expect(message).to_contain_text("The protection ends in 6 months.")
        save = game.save()
        assert save["heritage"]["buildings"][0]["ends"] == saved["since"] + 300
        game.load(save)
        game.call("inspect", x, y)
        page.get_by_test_id("heritage-protect").click()
        assert "ends" not in game.save()["heritage"]["buildings"][0]


def broke(game) -> dict:
    """The save of a city that cannot pay its bills or its bond."""
    game.call("setSpeed", 0)
    game.step(100)
    game.page.get_by_test_id("tab-budget").click()
    game.page.locator('[data-action="issue-bond"]').click()
    save = game.save()
    save["taxes"]["rates"] = {"residential": 0, "commercial": 0, "industrial": 0}
    save["treasury"] = {"balance": 0, "transactions": []}
    return save


def check_rescue() -> None:
    """A city without money gets help, with conditions, or does not pay its bonds."""
    with open_game(start="play-living") as game:
        page = game.page
        rescue = page.get_by_test_id("rescue")
        message = page.locator("#notification")
        game.load(broke(game))
        game.step(50)
        expect(rescue).to_contain_text("could not pay all its bills last month")
        expect(rescue.get_by_role("button")).to_have_count(0)
        game.step(100)
        expect(rescue).to_contain_text("Financial emergency.")
        is_inside = rescue.evaluate("it => it.scrollWidth <= it.clientWidth")
        assert is_inside, "the text is wider than the panel"
        owed = game.save()["bonds"][0]["balance"]
        rescue.get_by_role("button", name="Refuse to pay").click()
        expect(message).to_contain_text("Lenders lose $")
        expect(rescue).to_contain_text("Nobody lends to it for 48 months.")
        left = game.save()["bonds"][0]["balance"]
        assert abs(left - owed / 2) < 0.02, (owed, left)
        broken = game.save()
        rescue.get_by_role("button", name="save on services").click()
        expect(rescue).to_contain_text("no department gets more than 75%")
        save = game.save()
        assert save["rescue"]["loan"]["condition"] == "services", save["rescue"]
        assert max(save["services"]["funding"].values()) == 75, save["services"]["funding"]
        game.load(broken)
        rescue.get_by_role("button", name="and raise taxes").click()
        expect(message).to_contain_text("The region lends $25,000.")
        expect(rescue).to_contain_text("The city owes the region $25,000 of $25,000.")
        expect(page.locator('[data-draft-tax="residential"]')).to_have_value("12")
        expect(page.get_by_test_id("bond-offer")).to_contain_text("region allows no new bonds")
        save = game.save()
        assert save["taxes"]["rates"]["residential"] == 0.12, save["taxes"]
        assert save["rescue"]["loan"]["owed"] == 25_000, save["rescue"]
        game.load(save)
        rescue.get_by_role("button", name="Pay $25,000 back now").click()
        expect(message).to_contain_text("The region got its money back.")
        assert "loan" not in game.save()["rescue"]


def check_newspapers() -> None:
    """Papers come out each month, and the mayor lets everyone read the books of the city."""
    with open_game(start="play-living") as game:
        page = game.page
        game.call("setSpeed", 0)
        game.step(150)
        page.get_by_test_id("tab-news").click()
        papers = page.get_by_test_id("newspapers")
        fronts = papers.locator(".front-page")
        expect(fronts).to_have_count(2)
        expect(papers).to_contain_text("The Civic Courier")
        month = fronts.first.locator(".dateline").inner_text()
        papers.locator("summary").click()
        # A list that a player opened stays open until the next issue.
        game.step(10)
        expect(papers.locator("details")).to_have_attribute("open", "")
        game.step(50)
        expect(fronts.first.locator(".dateline")).not_to_have_text(month)
        expect(page.get_by_test_id("press-effects")).to_contain_text("Without newspapers")
        is_inside = papers.evaluate("it => it.scrollWidth <= it.clientWidth")
        assert is_inside, "a paper is wider than the panel"
        books = page.get_by_test_id("books")
        books.select_option("public")
        expect(page.locator("#notification")).to_contain_text("Everyone can read the books")
        expect(page.get_by_test_id("books-status")).to_contain_text("still think")
        save = game.save()
        assert save["press"]["publicSince"] == save["clock"]["tick"], save["press"]
        books.select_option("kept")
        assert "publicSince" not in game.save()["press"]
        game.load(save)
        expect(books).to_have_value("public")


def check_libraries() -> None:
    """A player builds a library, chooses its hours, and residents come to read."""
    with open_game(start="play-living") as game:
        page = game.page
        inspector = page.locator("#inspector-content")
        message = page.locator("#notification")
        game.call("setSpeed", 0)
        page.evaluate("() => document.activeElement.blur()")
        page.keyboard.press("v")
        game.call("lookAt", 50, 40)
        game.click_cell(50, 40)
        expect(message).to_contain_text("Library placed.")
        game.call("inspect", 50, 40)
        expect(inspector).to_contain_text("Open 8 hours a day, with room for 60 people")
        is_inside = inspector.evaluate("it => it.scrollWidth <= it.clientWidth")
        assert is_inside, "the form is wider than the Inspector"
        page.get_by_test_id("library-hours").select_option("Long")
        page.get_by_test_id("library-set-hours").click()
        expect(message).to_contain_text("The library is open 12 hours a day now.")
        save = game.save()
        assert save["libraries"] == [
            {"x": 50, "y": 40, "hours": "long", "wanted": 0, "visitors": 0},
        ], save["libraries"]
        game.step(200 - save["clock"]["tick"])
        library = game.save()["libraries"][0]
        assert 0 < library["visitors"] <= library["wanted"], library
        game.call("inspect", 50, 40)
        expect(inspector).to_contain_text("who wanted to come")
        expect(page.get_by_test_id("library-hours")).to_have_value("Long")


def check_fleets_and_high_schools() -> None:
    """A player buys an engine for a station, and older children get a school."""
    with open_game(start="play-living") as game:
        page = game.page
        inspector = page.locator("#inspector-content")
        message = page.locator("#notification")
        game.call("setSpeed", 0)
        facilities = game.save()["services"]["facilities"]
        station = next(it for it in facilities if it["type"] == "fire_station")
        game.call("inspect", station["x"], station["y"])
        expect(inspector).to_contain_text("Takes care of: ")
        expect(page.get_by_test_id("fleet-size")).to_have_value("2")
        page.get_by_test_id("fleet-size").select_option("3")
        page.get_by_test_id("fleet-set-size").click()
        expect(message).to_contain_text("The fire station has 3 engines now")
        facilities = game.save()["services"]["facilities"]
        assert [it.get("vehicles") for it in facilities if it["type"] == "fire_station"] == [3]
        is_inside = inspector.evaluate("it => it.scrollWidth <= it.clientWidth")
        assert is_inside, "the form is wider than the Inspector"

        page.evaluate("() => document.activeElement.blur()")
        page.keyboard.press("[")
        game.call("lookAt", 50, 40)
        game.click_cell(50, 40)
        expect(message).to_contain_text("High school placed.")
        game.step(20)
        game.call("inspect", 50, 40)
        expect(inspector).to_contain_text("children of 14 to 17 years")
        page.get_by_test_id("tab-city").click()
        expect(page.locator("#dock-city")).to_contain_text("with a seat at a high school")


def check_cemetery() -> None:
    """A player builds a cemetery and reads what it does."""
    with open_game(start="play-living") as game:
        page = game.page
        game.call("setSpeed", 0)
        page.keyboard.press("]")
        game.call("lookAt", 50, 40)
        game.click_cell(50, 40)
        expect(page.locator("#notification")).to_contain_text("Cemetery placed.")
        places = game.save()["funerals"]["places"]
        assert [(it["x"], it["y"], it["kind"]) for it in places] == [(50, 40, "cemetery")]
        game.call("inspect", 50, 40)
        inspector = page.locator("#inspector-content")
        expect(inspector).to_contain_text("Graves: 600 of 600 are free")
        expect(inspector).to_contain_text("2 hearses and 3 staff")
        page.get_by_test_id("tab-housing").click()
        people = page.get_by_test_id("households-people-panel")
        expect(people).to_contain_text("Funerals last month")


def check_heat_wave() -> None:
    """A heat wave is announced, comes, and shows who is at risk."""
    with open_game(start="play-living") as game:
        page = game.page
        game.call("setSpeed", 0)
        page.get_by_test_id("tab-city").click()
        weather = page.get_by_test_id("weather")
        for text in ["A heat wave comes in", "Heat wave: "]:
            for _ in range(60):
                if text in weather.inner_text():
                    break
                game.step(50 if text.startswith("A") else 10)
            expect(weather).to_contain_text(text)
        page.get_by_test_id("service-overlay").select_option("heat", force=True)
        legend = page.locator("#overlay-legend")
        expect(legend).to_contain_text("in the heat wave of now")
        households = game.save()["residents"]["households"]
        home = next(it["buildingId"] for it in households if "buildingId" in it)
        building = next(it for it in game.save()["buildings"]["items"] if it["id"] == home)
        game.call("inspect", building["x"], building["y"])
        expect(page.locator("#inspector-content")).to_contain_text("Heat risk now")
        status = page.get_by_test_id("cooling-status")
        expect(status).to_contain_text("could find a place")
        assert "coolingCenters" not in game.save()
        page.get_by_test_id("cooling-centers").select_option("open")
        expect(page.locator("#notification")).to_contain_text("open as cooling centers")
        expect(status).to_contain_text("Open now: ")
        game.step(10)
        assert game.save()["coolingCenters"]["open"]
        assert game.save()["coolingCenters"]["owed"] > 0


def check_save_files() -> None:
    """A city becomes a file, and the file a city, without losing anything unasked."""
    with open_game() as game:
        page = game.page
        note = page.locator("[data-slots-note]")
        question = page.locator("[data-file-question]")
        told = page.locator("#notification")
        menu = page.locator("#city-menu")

        def open_menu() -> None:
            page.locator('[data-do="menu"]').click()
            if not page.locator("details.slots").evaluate("it => it.open"):
                page.get_by_test_id("slots").click()

        def choose(name: str, data: bytes) -> None:
            with page.expect_file_chooser() as chooser:
                page.locator('[data-action="choose-city-file"]').click()
            chooser.value.set_files({"name": name, "mimeType": "", "buffer": data})

        def download(button: str) -> tuple[str, bytes]:
            with page.expect_download() as started:
                page.locator(button).click()
            return started.value.suggested_filename, started.value.path().read_bytes()

        game.call("setSpeed", 0)
        game.step(30)
        first = game.save()
        tick = first["clock"]["tick"]
        open_menu()
        name, packed = download('[data-action="download-city"]')
        assert name == f"civic-foundry-tick-{tick}.json.gz", name
        assert json.loads(gzip.decompress(packed)) == first
        expect(note).to_have_text(f"Downloaded as {name}.")
        page.locator('[data-slot="2"][data-slot-do="save"]').click()
        expect(note).to_have_text("City saved in slot 2.")
        name, kept = download('[data-slot="2"][data-slot-do="download"]')
        assert name == f"civic-foundry-slot-2-tick-{tick}.json.gz", name
        assert json.loads(gzip.decompress(kept)) == first

        # Nothing is lost, so nobody is asked.
        choose("city.json.gz", packed)
        expect(told).to_contain_text(f"City from the file opened at tick {tick}.")
        expect(menu).to_be_hidden()

        game.step(20)
        second = game.save()
        open_menu()
        choose("city.json.gz", packed)
        expect(question).to_contain_text("city.json.gz")
        expect(question).to_contain_text("What you have not saved is lost.")
        page.locator('[data-file-do="keep"]').click()
        expect(question).to_be_empty()
        assert game.save() == second
        # Names do not matter, and files need not be packed.
        choose("my town.txt", json.dumps(first).encode())
        page.locator('[data-file-do="open"]').click()
        expect(menu).to_be_hidden()
        assert game.save() == first

        # An opened city has no recording until something is changed.
        open_menu()
        name, cash = download('[data-action="download-cash"]')
        assert name == f"civic-foundry-cash-tick-{tick}.csv", name
        rows = list(csv.reader(cash.decode().splitlines()))
        assert rows[0] == ["number", "reason", "amount", "balance"], rows[0]
        assert float(rows[-1][3]) == first["treasury"]["balance"], rows[-1]
        page.locator('[data-action="download-months"]').click()
        expect(note).to_contain_text("There are no numbers yet.")
        page.locator('[data-action="download-recording"]').click()
        expect(note).to_have_text("Nothing was changed yet, so there is nothing to record.")

        # What is no city changes nothing.
        for data, why in [
            (b"", "This save cannot be opened."),
            (b"hello", "This save cannot be opened."),
            (packed[:-2_000], "This file could not be read."),
            (json.dumps(first | {"saveFormat": 99}).encode(), "newer version"),
            (gzip.compress(bytes(200 * 1024 * 1024)), "This file is too large for a city."),
            (bytes(33 * 1024 * 1024), "This file is too large for a city."),
        ]:
            choose("city.json.gz", data)
            expect(note).to_contain_text(why)
            assert game.save() == first, why
        # The oldest save that the game opens.
        old = (ROOT / "engine/prism/game/tests/saves/formats.jsonl").open().readline()
        choose("old.json", json.dumps(json.loads(old)["save"]).encode())
        expect(menu).to_be_hidden()
        assert game.save() != first
        open_menu()
        expect(page.get_by_test_id("slots")).to_have_text("Saved cities (1)")


def check_recording() -> None:
    """What the player did becomes a file with which anyone can play it again."""
    with open_game() as game:
        page = game.page
        game.open_plain(40, 24, seed=6060, funds=2_000_000)
        start = game.save()
        tick = start["clock"]["tick"]
        game.use("road-collector", (0, 12), (39, 12))
        game.use("zone-residential", (4, 11), (14, 11))
        game.use("zone-industrial", (28, 11), (36, 11))
        for x, tool in ((6, "power"), (18, "water"), (30, "landfill")):
            game.use(tool, (x, 13))
        game.step(700)
        page.evaluate("() => document.activeElement.blur()")
        page.keyboard.press("k")
        game.click_cell(8, 13)
        game.step(80)
        page.locator('[data-do="menu"]').click()
        page.get_by_test_id("slots").click()
        with page.expect_download() as started:
            page.locator('[data-action="download-recording"]').click()
        end = tick + 780
        assert started.value.suggested_filename == f"civic-foundry-recording-tick-{end}.json.gz"
        recording = json.loads(gzip.decompress(started.value.path().read_bytes()))
        assert recording["start"] == start
        ticks = [it["tick"] for it in recording["edits"]]
        assert ticks[0] == tick and ticks[-1] == tick + 700 and len(ticks) >= 7, ticks
        assert recording["end"] == end


def check_slots() -> None:
    """Several cities stay in the browser, and none is lost without a question."""
    with open_game() as game:
        page = game.page
        note = page.locator("[data-slots-note]")
        row = lambda slot: page.locator(f'[data-slot-row="{slot}"]')
        press = lambda slot, deed: page.locator(
            f'[data-slot="{slot}"][data-slot-do="{deed}"]').click()

        def open_slots() -> None:
            page.locator('[data-do="menu"]').click()
            summary = page.get_by_test_id("slots")
            if not page.locator("details.slots").evaluate("it => it.open"):
                summary.click()

        game.call("setSpeed", 0)
        first = game.save()
        open_slots()
        expect(page.get_by_test_id("slots")).to_have_text("Saved cities (0)")
        expect(row("autosave")).to_contain_text("No autosave yet")
        press(1, "save")
        expect(note).to_have_text("City saved in slot 1.")
        expect(row(1)).to_contain_text(f"tick {game.state()['tick']:,}")
        page.locator('[data-do="play"]').click()

        game.step(70)
        second = game.save()
        open_slots()
        press(2, "save")
        expect(note).to_have_text("City saved in slot 2.")
        # The first city stays unless the player says otherwise.
        press(1, "save")
        expect(row(1)).to_contain_text("Replace this city?")
        press(1, "keep")
        press(1, "load")
        expect(page.locator("#city-menu")).to_be_hidden()
        expect(page.locator("#notification")).to_contain_text("Slot 1 loaded")
        assert game.save() == first
        open_slots()
        press(2, "load")
        expect(page.locator("#notification")).to_contain_text("Slot 2 loaded")
        assert game.save() == second

        # The game saves by itself, but only if something happened.
        game.call("hurryAutosave")
        page.wait_for_timeout(1_500)
        open_slots()
        expect(row("autosave")).to_contain_text("No autosave yet")
        page.locator('[data-do="play"]').click()
        game.step(5)
        third = game.state()["tick"]
        game.call("hurryAutosave")
        page.wait_for_timeout(1_500)
        assert page.evaluate("() => Object.keys(localStorage)") == []

        # All of it is there after the game was closed.
        page.reload()
        page.wait_for_function("() => window.__civicApp")
        expect(page.get_by_test_id("slots")).to_have_text("Saved cities (3)")
        page.get_by_test_id("slots").click()
        press("autosave", "load")
        expect(page.locator("#notification")).to_contain_text("Autosave loaded")
        game.call("setSpeed", 0)
        assert game.state()["tick"] >= third > 0

        open_slots()
        press(1, "save")
        press(1, "replace")
        expect(note).to_have_text("City saved in slot 1.")
        press(2, "empty")
        expect(row(2)).to_contain_text("Delete this city?")
        press(2, "remove")
        expect(note).to_have_text("Slot 2 is empty.")
        expect(row(2)).to_contain_text("Empty")

        # A damaged city changes nothing.
        live = game.save()
        page.evaluate("""() => new Promise(done => {
          const open = indexedDB.open("civic-foundry", 1);
          open.onsuccess = () => {
            const work = open.result.transaction("cities", "readwrite");
            work.objectStore("cities").put(new Uint8Array([123, 34]), "1");
            work.oncomplete = () => { open.result.close(); done(); };
          };
        })""")
        press(1, "load")
        expect(note).to_contain_text("This save")
        assert game.save() == live

        # Without a database the game goes on, and says so.
        page.evaluate("() => Object.defineProperty(window, 'indexedDB', { value: undefined })")
        page.locator('[data-do="play"]').click()
        game.step(1)
        game.call("hurryAutosave")
        expect(page.locator("#notification")).to_contain_text("could not keep an autosave")
        open_slots()
        expect(note).to_contain_text("keeps no save slots")


def check_drought() -> None:
    """A drought is announced, water plants make less in it, and saving water helps."""
    with open_game(start="play-living") as game:
        page = game.page
        game.call("setSpeed", 0)
        page.get_by_test_id("tab-city").click()
        drought = page.get_by_test_id("drought")
        status = drought.locator('[role="status"]')
        expect(status).to_have_text("No drought in sight.")
        assert "waterSaving" not in game.save()
        # An autumn and a winter lie before the next spring at least.
        for _ in range(200):
            game.step(50)
            if "A drought comes in" in status.text_content():
                break
        expect(status).to_contain_text("and the city needs")
        usual = drought.locator(".economy-row").first.text_content()
        for _ in range(20):
            game.step(10)
            if "Drought for another" in status.text_content():
                break
        expect(status).to_contain_text("Drought for another")
        dry = drought.locator(".economy-row").first.text_content()
        numbers = [int(re.search(r"([\d,]+) /", it)[1].replace(",", "")) for it in (usual, dry)]
        assert numbers[1] < numbers[0], (usual, dry)

        page.get_by_test_id("water-saving").select_option("saving")
        expect(page.locator("#notification")).to_contain_text("save water now")
        expect(page.get_by_test_id("saving-status")).to_contain_text("a fifth less water")
        assert game.save()["waterSaving"] is True
        saving = drought.locator(".economy-row").first.text_content()
        assert saving != dry
        game.load(game.save())
        expect(page.get_by_test_id("water-saving")).to_have_value("saving")


def check_storms() -> None:
    """A storm is announced, crews stand by, and a fallen tree closes a street."""
    with open_game(start="play-living") as game:
        page = game.page
        game.call("setSpeed", 0)
        page.get_by_test_id("tab-city").click()
        storms = page.get_by_test_id("storms")
        status = storms.locator('[role="status"]')
        expect(status).to_have_text("No storm in sight.")
        assert "stormCrews" not in game.save()
        for _ in range(200):
            game.step(40)
            if "storm comes in" in status.text_content():
                break
        expect(status).to_contain_text("or have crews stand by")

        page.get_by_test_id("storm-crews").select_option("on-call")
        expect(page.locator("#notification")).to_contain_text("Crews stand by in storms")
        expect(page.get_by_test_id("crew-status")).to_contain_text("That costs $")
        expect(status).to_contain_text("Crews will stand by.")
        assert game.save()["stormCrews"] == {"onCall": True, "owed": 0}

        # Trees fall onto streets, and are cleared again.
        def trees() -> list:
            incidents = game.save()["transportation3R"]["incidents"]["incidents"]
            return [it for it in incidents if it["id"].startswith("tree:")]

        for _ in range(100):
            game.step(1)
            if trees():
                break
        assert trees()
        expect(status).to_contain_text("torm for another")
        blocked = storms.locator(".economy-row", has_text="Streets blocked by trees")
        assert re.search(r"[1-9]", blocked.text_content())
        page.get_by_test_id("tab-news").click()
        expect(page.get_by_test_id("news")).to_contain_text("fallen tree", ignore_case=True)
        game.load(game.save())
        expect(page.get_by_test_id("storm-crews")).to_have_value("on-call")
        game.step(60)
        assert not trees()


def check_air() -> None:
    """Players see how dirty the air is and why, and filters are kept."""
    with open_game(start="play-living") as game:
        page = game.page
        game.call("setSpeed", 0)
        game.step(250)
        page.get_by_test_id("tab-city").click()
        air = page.get_by_test_id("air")
        expect(air).to_contain_text("Gas power stations (")
        expect(air).to_contain_text("From the ")
        expect(air).to_contain_text("fell to the ground")
        page.get_by_test_id("service-overlay").select_option("air")
        expect(page.locator("#overlay-legend")).to_contain_text("The wind comes from the")
        assert game.save()["air"]["traffic"]
        page.get_by_test_id("service-overlay").select_option("noise")
        expect(page.locator("#overlay-legend")).to_contain_text("Buildings, trees and parks")
        page.get_by_test_id("service-overlay").select_option("none")

        assert "factoryFilters" not in game.save()
        page.get_by_test_id("factory-filters").select_option("filters")
        expect(page.locator("#notification")).to_contain_text("Factories have to filter")
        save = game.save()
        assert save["factoryFilters"] is True
        game.load(save)
        expect(page.get_by_test_id("factory-filters")).to_have_value("filters")
        expect(page.get_by_test_id("filters-status")).to_contain_text("60% less")
        page.get_by_test_id("factory-filters").select_option("none")
        assert "factoryFilters" not in game.save()

        tax = page.get_by_test_id("emission-tax")
        status = page.get_by_test_id("emission-status")
        expect(status).to_contain_text("At a medium rate")
        tax.select_option("high")
        expect(page.locator("#notification")).to_contain_text("Factories pay a high tax for dirty air.")
        expect(status).to_contain_text("factories use filters")
        save = game.save()
        assert save["emissionTax"] == {"rate": "high", "collected": 0}
        game.load(save)
        expect(tax).to_have_value("high")
        tax.select_option("none")
        assert "emissionTax" not in game.save()


def check_earthquakes() -> None:
    """Crews make buildings safer, and an earthquake that nobody announced closes streets."""
    with open_game(start="play-living") as game:
        page = game.page
        game.call("setSpeed", 0)
        page.get_by_test_id("tab-city").click()
        status = page.get_by_test_id("earthquakes").locator('[role="status"]')
        expect(status).to_have_text("No earthquake lately. Nobody can tell when the next one comes.")

        page.get_by_test_id("service-overlay").select_option("earthquakes")
        expect(page.locator("#overlay-legend")).to_contain_text("Harm by earthquakes")
        page.get_by_test_id("service-overlay").select_option("none")

        told = page.get_by_test_id("safer-status")
        expect(told).to_contain_text("Crews could make 40 buildings safer for $")
        assert "reconstruction" not in game.save()
        code = page.get_by_test_id("building-code")
        code.select_option("strict")
        expect(page.locator("#notification")).to_contain_text("New buildings have to be stronger.")
        expect(page.get_by_test_id("code-status")).to_contain_text("cost 3% more to build")
        assert isinstance(game.save()["reconstruction"]["strictSince"], int)
        code.select_option("none")
        assert "reconstruction" not in game.save()
        page.get_by_test_id("safer-buildings").select_option("safer")
        expect(page.locator("#notification")).to_contain_text("Crews make old buildings safer")
        expect(told).to_contain_text("those at the highest risk first")
        game.step(30)
        save = game.save()
        assert save["reconstruction"]["prepares"] is True
        assert 0 < len(save["reconstruction"]["strengthened"]) < 40
        # The first earthquake of the town itself is weak, and may hurt nobody. That of this
        # seed hurts about seven people.
        save["seed"] = save["world"]["seed"] = 1915
        game.load(save)
        expect(page.get_by_test_id("safer-buildings")).to_have_value("safer")

        for _ in range(100):
            game.step(20)
            if "magnitude" in status.text_content():
                break
        expect(status).to_contain_text("shook the city")
        incidents = game.save()["transportation3R"]["incidents"]["incidents"]
        assert [it for it in incidents if it["id"].startswith("rubble:")]
        casualties = game.save()["casualties"]
        assert casualties["cause"] == "earthquake"
        assert casualties["hurt"]
        expect(page.get_by_test_id("earthquakes")).to_contain_text("People hurt")
        expect(page.get_by_test_id("rebuilding-status")).to_contain_text("A disaster damaged")
        page.get_by_test_id("tab-news").click()
        expect(page.get_by_test_id("news")).to_contain_text("earthquake", ignore_case=True)


def check_floods() -> None:
    """A flood is announced, barriers are put up, and deep water closes the road."""
    with open_game(start="play-valley") as game:
        page = game.page
        game.call("setSpeed", 0)
        page.get_by_test_id("tab-city").click()
        floods = page.get_by_test_id("floods")
        status = floods.locator('[role="status"]')
        expect(status).to_have_text("No flood in sight.")
        assert "floodBarriers" not in game.save()
        for _ in range(200):
            game.step(50)
            if "flood comes in" in status.text_content():
                break
        expect(status).to_contain_text("or have barriers put up")

        # The map shows which ground is at risk.
        page.get_by_test_id("service-overlay").select_option("floods")
        expect(page.locator("#overlay-legend")).to_contain_text("without barriers")
        page.get_by_test_id("service-overlay").select_option("none")

        page.get_by_test_id("flood-barriers").select_option("on-call")
        expect(page.locator("#notification")).to_contain_text("Barriers are put up in floods")
        expect(page.get_by_test_id("barrier-status")).to_contain_text("That costs $")
        expect(status).to_contain_text("Barriers will be put up.")
        assert game.save()["floodBarriers"] == {"onCall": True, "owed": 0}
        page.get_by_test_id("flood-barriers").select_option("none")
        assert "floodBarriers" not in game.save()

        # Insurance costs nothing until it begins, and players can end it.
        insurance = page.get_by_test_id("flood-insurance")
        told = page.get_by_test_id("insurance-status")
        expect(told).to_contain_text("Insurers would repair")
        insurance.select_option("half")
        expect(page.locator("#notification")).to_contain_text("in 150 ticks")
        expect(told).to_contain_text("In 150 ticks, insurers cover 50% of the damage for $0 a month.")
        save = game.save()
        assert save["floodInsurance"]["coming"]["cover"] == "half"
        game.load(save)
        expect(insurance).to_have_value("half")
        insurance.select_option("none")
        expect(page.locator("#notification")).to_contain_text("not insured")
        assert "floodInsurance" not in game.save()

        # What the city plans for later floods is kept.
        told = page.get_by_test_id("rebuilding-status")
        expect(told).to_contain_text("The city can repair what floods and earthquakes damage")
        page.get_by_test_id("rebuilt").select_option("stronger")
        page.get_by_test_id("rebuilding").select_option("firms")
        expect(page.locator("#notification")).to_contain_text("firms first, and makes it stronger")
        expect(told).to_contain_text("Crews of the city repair what the next disaster damages")
        save = game.save()
        assert save["reconstruction"] == {"first": "firms", "stronger": True, "owed": 0}
        game.load(save)
        expect(page.get_by_test_id("rebuilding")).to_have_value("firms")
        expect(page.get_by_test_id("rebuilt")).to_have_value("stronger")
        page.get_by_test_id("rebuilding").select_option("none")
        page.get_by_test_id("rebuilt").select_option("same")
        assert "reconstruction" not in game.save()

        # The road through the valley closes, and opens again.
        def closed() -> list:
            incidents = game.save()["transportation3R"]["incidents"]["incidents"]
            return [it for it in incidents if it["id"].startswith("flood:")]

        for _ in range(100):
            game.step(1)
            if closed():
                break
        assert closed()
        expect(status).to_contain_text("lood for another")
        deep = floods.locator(".economy-row", has_text="Street tiles in deep water")
        assert re.search(r"[1-9]", deep.text_content())
        page.get_by_test_id("tab-news").click()
        expect(page.get_by_test_id("news")).to_contain_text("flood", ignore_case=True)
        game.load(game.save())
        assert closed()
        game.step(100)
        assert not closed()


def check_new_city() -> None:
    """Players of a running city can start another one from the menu, or change their mind."""
    with open_game(start="play-living") as game:
        page = game.page
        game.call("setSpeed", 0)
        before = game.save()
        menu = page.locator("#city-menu")
        new, keep = page.get_by_test_id("new-city"), page.get_by_test_id("start-city")
        level = page.get_by_test_id("difficulty")
        page.locator('[data-do="menu"]').first.click()
        expect(keep).to_have_text("Resume city")
        expect(level).not_to_be_visible()

        # Looking at the choices and picking a level change nothing.
        new.click()
        expect(new).not_to_be_visible()
        expect(menu).to_contain_text("since you last saved is lost")
        level.select_option("hard")
        expect(page.locator("[data-difficulty-hint]")).to_contain_text("Half the money")
        keep.click()
        expect(menu).not_to_be_visible()
        assert game.save() == before

        page.locator('[data-do="menu"]').first.click()
        new.click()
        page.locator('#city-menu [data-do="play-starter"]').click()
        expect(menu).not_to_be_visible()
        starter = game.save()
        assert starter["difficulty"] == "hard", starter.get("difficulty")
        assert before["buildings"]["items"] and not starter["buildings"]["items"]

        page.locator('[data-do="menu"]').first.click()
        new.click()
        page.locator('#city-menu [data-do="play-valley"]').click()
        assert game.save()["world"]["scenarioId"] == "mountain-valley"
    with open_game(start=None) as game:
        # A level can be picked more than once before the first city starts.
        page = game.page
        for choice in ["hard", "easy"]:
            page.get_by_test_id("difficulty").select_option(choice)
        page.get_by_test_id("start-city").click()
        assert game.save()["difficulty"] == "easy"


def check_difficulty() -> None:
    """Players choose how hard a new city is, and the city stays like that."""
    # The usual level is what is offered, and leaves nothing in the save.
    with open_game(start="play") as game:
        usual = game.save()
        assert "difficulty" not in usual
    with open_game(start=None) as game:
        page = game.page
        level = page.get_by_test_id("difficulty")
        expect(level).to_have_value("usual")
        level.select_option("hard")
        expect(page.locator("[data-difficulty-hint]")).to_contain_text("Half the money")
        page.get_by_test_id("start-city").click()
        save = game.save()
        assert save["difficulty"] == "hard"
        assert save["treasury"]["balance"] == usual["treasury"]["balance"] / 2
        assert save["roads"] == usual["roads"]
        page.get_by_test_id("tab-city").click()
        expect(page.get_by_test_id("difficulty-status")).to_contain_text("Hard.")
        # Another level waits until nothing goes wrong, and can be taken back.
        page.get_by_test_id("level").select_option("easy")
        expect(page.get_by_test_id("difficulty-status")).to_contain_text("Easy begins")
        assert game.save()["nextDifficulty"] == "easy"
        page.get_by_test_id("level").select_option("hard")
        expect(page.get_by_test_id("difficulty-status")).not_to_contain_text("begins")
        assert "nextDifficulty" not in game.save()
        # It is not a choice for a city that is there already.
        page.locator('[data-do="menu"]').first.click()
        expect(level).to_be_hidden()
        page.get_by_test_id("start-city").click()
        assert game.save()["difficulty"] == "hard"
        game.load(usual)
        expect(page.get_by_test_id("difficulty-status")).to_contain_text("Normal.")
        game.load(save)
        expect(page.get_by_test_id("difficulty-status")).to_contain_text("Hard.")
    with open_game(start=None) as game:
        page = game.page
        page.get_by_test_id("difficulty").select_option("sandbox")
        page.locator('#city-menu [data-do="play-living"]').click()
        save = game.save()
        assert save["difficulty"] == "sandbox"
        assert save["treasury"]["balance"] == 100_000_000
        page.get_by_test_id("tab-city").click()
        expect(page.get_by_test_id("difficulty-status")).to_contain_text("Sandbox.")
        expect(page.get_by_test_id("level")).to_be_hidden()
        # Lessons go on with this city.
        page.get_by_test_id("tab-budget").click()
        page.locator('#dock-budget [data-do="coach-budget"]').click()
        assert game.save()["buildings"] == save["buildings"]
    with open_game(start=None) as game:
        page = game.page
        page.get_by_test_id("difficulty").select_option("easy")
        page.keyboard.press("Escape")
        expect(page.locator("#city-menu")).to_be_hidden()
        assert game.save()["difficulty"] == "easy"


def check_goals() -> None:
    """A town reaches its first goal, is told so, and keeps it in its save."""
    towns = (ROOT / "engine/prism/game/tests/saves/towns.jsonl").read_text("utf-8").splitlines()
    with open_game(start="play-living") as game:
        page = game.page
        game.call("setSpeed", 0)
        page.get_by_test_id("tab-city").click()
        goals = page.get_by_test_id("goals")
        expect(goals).to_contain_text("of 250")
        expect(goals).to_contain_text("0 of 12 months")
        assert "goals" not in game.save()
        for town in towns:
            game.load(json.loads(town)["save"])
            game.call("setSpeed", 0)
            game.step(50)
            if "goals" in game.save():
                break
        expect(page.locator("#notification")).to_contain_text("Goal")
        reached = game.save()["goals"]["reached"]
        assert reached[0]["goal"] == "village", reached
        expect(goals).to_contain_text("Reached")
        expect(goals).to_contain_text(f"tick {reached[0]['tick']:,}")
        before = game.save()
        game.load(before)
        assert game.save()["goals"] == before["goals"]


def check_mods() -> None:
    """A player adds the example mod and uses its rules. Broken files change nothing."""
    with open_game(start="play-living") as game:
        page = game.page
        message = page.locator("#notification")
        mods = page.get_by_test_id("mods")
        game.call("setSpeed", 0)
        page.get_by_test_id("tab-city").click()
        with page.expect_download() as download:
            page.locator('[data-action="download-example-mod"]').click()
        text = Path(download.value.path()).read_text("utf-8")
        broken = json.loads(text)
        broken["goods"][0]["price"] = 0

        def add(content: str) -> None:
            with page.expect_file_chooser() as chooser:
                page.locator('[data-action="choose-mod-file"]').click()
            file = {"name": "mod.json", "mimeType": "application/json"}
            chooser.value.set_files({**file, "buffer": content.encode()})

        needy = {"format": 1, "id": "needy", "name": "Needy", "version": "1"}
        needy["needs"] = [{"id": "garden_city", "version": "99"}]
        add(json.dumps(needy))
        expect(message).to_contain_text("needs the mod “garden_city” from version 99 on")
        add(json.dumps(broken))
        expect(message).to_contain_text("“price” of “garden_city_flowers” must be: 1 to 1000")
        assert "mods" not in game.save()
        add(text)
        expect(message).to_contain_text("The city has the mod “Garden city”")
        expect(mods).to_contain_text("1 building, 1 good, 2 trades, 1 set of rules")
        assert game.save()["mods"] == [json.loads(text)]
        add(json.dumps(needy))
        expect(message).to_contain_text("but the city has version")
        expect(page.locator('[data-do="undo"]')).to_have_attribute("aria-label", re.compile("Mod"))

        game.use("policy-area", (3, 3), (6, 5))
        game.call("inspect", 4, 4)
        page.locator('[data-policy="garden_city_village"]').click()
        expect(message).to_contain_text("Policy area 1 has new rules.")
        area = game.save()["areas"][0]
        assert (area["funding"], area["limit"], area["isCalm"]) == (25, "small", True), area
        inspector = page.locator("#inspector-content")
        is_inside = inspector.evaluate("it => it.scrollWidth <= it.clientWidth")
        assert is_inside, "the form is wider than the Inspector"


def check_policy_areas() -> None:
    """A player draws an area, gives it rules, and gets tools step by step."""
    with open_game(start="play-living") as game:
        page = game.page
        inspector = page.locator("#inspector-content")
        message = page.locator("#notification")
        game.call("setSpeed", 0)
        width = game.state()["width"]
        game.use("policy-area", (3, 3), (6, 5))
        game.use("policy-area", (6, 5), (8, 5))
        cells = [y * width + x for y in (3, 4) for x in range(3, 7)]
        cells += [5 * width + x for x in range(3, 9)]
        assert game.save()["areas"] == [{"number": 1, "cells": cells}], game.save()["areas"]
        game.call("inspect", 4, 4)
        expect(inspector).to_contain_text("Policy area 1")
        is_inside = inspector.evaluate("it => it.scrollWidth <= it.clientWidth")
        assert is_inside, "the form is wider than the Inspector"
        page.get_by_test_id("area-taxes").select_option("-25")
        page.get_by_test_id("area-limit").select_option("small")
        page.get_by_test_id("area-code").select_option("strong")
        page.get_by_test_id("area-traffic").select_option("calm")
        page.get_by_test_id("area-detail-level").select_option("watched")
        page.get_by_test_id("area-set-rules").click()
        expect(message).to_contain_text("Policy area 1 has new rules.")
        area = game.save()["areas"][0]
        assert (area["taxes"], area["limit"], area["isCalm"]) == (-25, "small", True), area
        assert area["isWatched"] and area["strongBuildings"], area
        expect(inspector).to_contain_text("as long as the city is small")
        expect(page.get_by_test_id("area-taxes")).to_have_value("-25")
        page.get_by_test_id("area-remove").click()
        expect(message).to_contain_text("Policy area 1 is gone.")
        assert "areas" not in game.save()

        page.get_by_test_id("tab-city").click()
        stadium = page.get_by_test_id("tool-stadium")
        expect(stadium).to_have_attribute("aria-disabled", "false")
        page.locator('[data-action="grow-in-steps"]').click()
        expect(page.get_by_test_id("goals")).to_contain_text("Next tools: Roundabout")
        expect(stadium).to_have_attribute("aria-disabled", "true")
        assert game.save()["goals"]["stepByStep"]
        page.locator('[data-action="grow-freely"]').click()
        expect(stadium).to_have_attribute("aria-disabled", "false")
        assert "goals" not in game.save()


def check_search() -> None:
    """The search finds tools, panels, layers and places, and goes there."""
    with open_game(start="play-living") as game:
        page = game.page
        game.call("setSpeed", 0)
        before = game.save()
        field = page.get_by_test_id("search")
        results = page.get_by_test_id("search-results")
        page.locator("#world").focus()
        page.keyboard.press("/")
        expect(field).to_be_focused()
        expect(field).to_have_value("")
        page.keyboard.type("bond")
        expect(results.locator("li").first).to_contain_text("Bonds")
        page.keyboard.press("Enter")
        expect(page.locator("#dock-budget")).to_be_visible()
        expect(page.locator("[data-bond-status]")).to_be_in_viewport()

        page.get_by_test_id("tab-search").click()
        field.fill("fire station")
        results.get_by_role("button", name="Fire station Tool").click()
        expect(page.locator('[data-tool="service-fire"]')).to_have_attribute("aria-pressed", "true")
        field.fill("crowding")
        results.get_by_role("button", name="Crowding").click()
        expect(page.get_by_test_id("transit-overlay")).to_have_value("crowding")
        field.fill("power plant 1")
        results.get_by_role("button").first.click()
        expect(page.locator("#inspector-content")).to_contain_text("Power facility")
        # (56, 31) is a real junction in the Living City fixture.
        crossing = "Lower Willow Street & Ivy Avenue 4"
        field.fill(crossing)
        results.get_by_role("button", name=f"{crossing} Cross streets", exact=True).click()
        expect(page.locator("#inspector-content")).to_contain_text(f"Street directory: {crossing}")
        field.fill("zzz")
        expect(page.get_by_test_id("search-summary")).to_contain_text("Nothing found")
        # Letters in the field pick no tools, and searching changes nothing in the city.
        expect(page.locator('[data-tool="service-fire"]')).to_have_attribute("aria-pressed", "true")
        assert game.save() == before


def check_muted_news() -> None:
    """Players can mute kinds of news, also for the next time they play."""
    with open_game(start="play-living") as game:
        page = game.page
        game.call("setSpeed", 0)
        news = page.get_by_test_id("news")
        count = page.get_by_test_id("news-count")
        page.get_by_test_id("tab-news").click()
        for _ in range(40):
            if "waiting for dispatch" in news.inner_text():
                break
            game.step(10)
        told = int(count.inner_text())
        before = game.save()
        news.get_by_role("button", name="Mute: Waiting calls").click()
        expect(news).not_to_contain_text("waiting for dispatch")
        again = news.get_by_role("button", name="Hear again: Waiting calls")
        expect(again).to_be_focused()
        if told == 1:
            expect(count).to_be_hidden()
        else:
            expect(count).to_have_text(str(told - 1))
        assert game.save() == before

        page.reload()
        page.wait_for_function("() => window.__civicApp")
        page.locator('#city-menu [data-do="play-living"]').click()
        page.get_by_test_id("tab-news").click()
        game.call("setSpeed", 0)
        game.load(before)
        expect(news).not_to_contain_text("waiting for dispatch")
        again.click()
        expect(news).to_contain_text("waiting for dispatch")
        expect(news).not_to_contain_text("Muted")


def check_news() -> None:
    """All problems are in a list that leads to where they are."""
    with open_game(start="play-living") as game:
        page = game.page
        game.call("setSpeed", 0)
        save = game.save()
        station = next(it for it in save["utilities"]["facilities"] if it["type"] == "power")
        tick = save["clock"]["tick"]
        ready = tick - tick % 10 + 110
        broken = {"facilityId": station["id"], "condition": 40.0, "repairedTick": ready}
        game.load({**save, "utilityCondition": [broken]})
        news = page.get_by_test_id("news")
        count = page.get_by_test_id("news-count")
        page.get_by_test_id("tab-news").click()
        problem = news.locator("li", has_text="1 power station broken down.")
        expect(problem).to_contain_text(f"Since tick {tick}")
        expect(count).to_have_text(str(news.locator("[data-news]").count()))
        before = game.save()
        problem.get_by_role("button", name="Go there").press("Enter")
        expect(page.locator("#inspector-content")).to_contain_text("Condition: 40.0%")

        for _ in range(20):
            if "waiting for dispatch" in news.inner_text():
                break
            game.step(10)
        calls = news.locator("li", has_text="waiting for dispatch")
        calls.get_by_role("button", name="Show on the map").click()
        expect(page.get_by_test_id("service-overlay")).to_have_value("quality")
        expect(page.locator("#overlay-legend")).to_contain_text("Combined service quality")
        button = calls.get_by_role("button", name="Show on the map")
        button.focus()
        while "1 power station" in news.locator(".news").first.inner_text():
            game.step(10)
            assert game.save()["clock"]["tick"] < tick + 200
        expect(news.locator(".news.past")).to_contain_text("1 power station broken down.")
        expect(button).to_be_focused()

        # Reading the news changes nothing in the city.
        game.load(before)
        expect(news).not_to_contain_text("Earlier")
        page.get_by_test_id("tab-city").click()
        page.get_by_test_id("tab-news").click()
        after = game.save()
        assert after == before

        for _ in range(80):
            if "The flu will come in" in news.inner_text():
                break
            game.step(20)
        flu = news.locator("li", has_text="The flu will come in")
        flu.get_by_role("button", name="Open the panel").click()
        expect(page.get_by_test_id("flu")).to_be_in_viewport()
        expect(page.get_by_test_id("tab-city")).to_be_focused()


def check_flu() -> None:
    """The flu is announced, comes, and can be vaccinated against."""
    with open_game(start="play-living") as game:
        page = game.page
        game.call("setSpeed", 0)
        page.get_by_test_id("tab-city").click()
        flu = page.get_by_test_id("flu")
        assert "flu" not in game.save()
        for text in ["The flu will come in", "The flu is in the city"]:
            for _ in range(80):
                if text in flu.inner_text():
                    break
                game.step(20)
            expect(flu).to_contain_text(text)
        buildings = game.save()["flu"]["buildings"]
        worst = max(buildings, key=lambda it: it["sick"])
        assert worst["sick"] > 0
        page.get_by_test_id("service-overlay").select_option("flu", force=True)
        expect(page.locator("#overlay-legend")).to_contain_text("Residents with flu")
        game.call("inspect", worst["x"], worst["y"])
        expect(page.locator("#inspector-content")).to_contain_text("Flu: ")
        page.get_by_test_id("vaccinations").select_option("offered")
        expect(page.locator("#notification")).to_contain_text("vaccinate people")
        game.step(10)
        assert game.save()["flu"]["vaccinating"]
        assert game.save()["flu"]["owed"] > 0

        guests = page.get_by_test_id("flu-guests")
        guests.select_option("few")
        expect(page.get_by_test_id("guests-status")).to_contain_text("25% less")
        assert game.save()["flu"]["fewerGuests"]
        guests.select_option("open")
        assert "fewerGuests" not in game.save()["flu"]
        rule, status = page.get_by_test_id("flu-distance"), page.get_by_test_id("distance-status")
        expect(status).to_contain_text("The city can close schools")
        rule.select_option("work")
        expect(page.locator("#notification")).to_contain_text("work at home while many have the flu")
        expect(status).to_contain_text("In force now")
        save = game.save()
        assert save["flu"]["distance"] == "schoolsAndWork"
        game.load(save)
        expect(rule).to_have_value("work")
        rule.select_option("none")
        assert "distance" not in game.save()["flu"]


def check_readings() -> None:
    """The page reads the city again after ticks and edits, but not with every frame."""
    with open_game() as game:
        page = game.page
        game.open_plain(40, 24, seed=6060, funds=2_000_000)
        treasury = page.locator('[data-hud="treasury"]').first
        tick = page.locator('.tick-readout [data-hud="tick"]')

        def wait(frames: int) -> int:
            """How often the city was read in that many frames."""
            before = game.state()["readings"]
            page.evaluate(
                """count => new Promise(done => {
                  const next = () => count-- > 0 ? requestAnimationFrame(next) : done();
                  next();
                })""",
                frames,
            )
            return game.state()["readings"] - before

        assert wait(30) == 0, "nothing happened to the city"

        before, funds = game.state()["readings"], treasury.text_content()
        game.use("road-local", (4, 4), (12, 4))
        wait(2)
        assert game.state()["readings"] == before + 1
        assert treasury.text_content() != funds, "the bar must show what the edit cost"

        before = game.state()
        game.call("step", 1)
        wait(2)
        assert game.state()["readings"] == before["readings"] + 1
        assert tick.text_content().replace(",", "") == str(before["tick"] + 1)

        # Another city at the same tick is another city.
        save, before = game.save(), game.state()["readings"]
        game.load(save)
        assert game.state()["readings"] == before + 1


def check_closed_panels() -> None:
    """Panels are only written while they are open, and are up to date once they open."""
    names = ("economy", "housing", "transit")
    with open_game() as game:
        page = game.page
        grow_town(game)
        game.call("setSpeed", 0)
        save = game.save()

        def read(name: str) -> str:
            return page.locator(f'[data-dock="{name}"]').inner_text()

        def toggle(name: str) -> None:
            page.get_by_test_id(f"tab-{name}").click()

        before = {}
        for name in names:
            toggle(name)
            before[name] = read(name)
        toggle(names[-1])
        page.evaluate("""names => {
            window.written = [];
            for (const name of names) {
              const panel = document.querySelector(`[data-dock="${name}"]`);
              const watch = new MutationObserver(() => window.written.push(name));
              watch.observe(panel, { childList: true, characterData: true, subtree: true });
            }
        }""", list(names))
        game.call("step", 100)
        page.wait_for_timeout(200)
        assert page.evaluate("window.written") == [], "closed panels must be left alone"

        opened = {}
        for name in names:
            toggle(name)
            opened[name] = read(name)
        assert opened["economy"] != before["economy"]
        assert opened["housing"] != before["housing"]

        # The same as in panels that were open all the time.
        for name in names:
            game.load(save)
            if not page.locator(f'[data-dock="{name}"]').is_visible():
                toggle(name)
            game.call("step", 100)
            page.wait_for_timeout(200)
            assert read(name) == opened[name], name


def check_bonds(game) -> None:
    """The city borrows, pays each month and repays early."""
    page = game.page
    game.call("setSpeed", 0)
    page.get_by_test_id("tab-budget").click()
    status = page.get_by_test_id("bond-status")
    offer = page.get_by_test_id("bond-offer")
    borrow = page.get_by_role("button", name="Borrow", exact=True)
    expect(status).to_contain_text("No debt.")
    page.get_by_test_id("bond-amount").select_option("1000000")
    expect(offer).to_contain_text("more at most")
    expect(borrow).to_be_disabled()
    page.get_by_test_id("bond-amount").select_option("25000")
    page.get_by_test_id("bond-months").select_option("24")
    expect(offer).to_contain_text("each month for 2 years")
    cash = game.save()["treasury"]["balance"]
    borrow.click()
    expect(page.locator("#notification")).to_contain_text("Borrowed $25,000.")
    save = game.save()
    assert save["treasury"]["balance"] == cash + 25_000
    assert (save["bonds"][0]["balance"], save["bonds"][0]["months"]) == (25_000, 24)
    game.step(50)
    save = game.save()
    assert save["economy"]["lastSettlement"]["debtServiceCost"] > 0
    assert save["bonds"][0]["monthsLeft"] == 23
    expect(status).to_contain_text("Due next month")
    # A second bond costs more while the first one is there, and less after that.
    page.get_by_test_id("bond-months").select_option("60")
    borrow.click()
    listed = page.get_by_test_id("bond-list")
    listed.get_by_role("button", name="Repay").first.click()
    rate = game.save()["bonds"][0]["rate"]
    listed.get_by_role("button", name="Lower the rate of bond 2").click()
    expect(page.locator("#notification")).to_contain_text("Bond 2 costs")
    assert game.save()["bonds"][0]["rate"] < rate
    listed.get_by_role("button", name="Give bond 2 more time").click()
    expect(page.locator("#notification")).to_contain_text("Bond 2 runs for 10 years")
    assert game.save()["bonds"][0]["monthsLeft"] == 120
    listed.get_by_role("button", name="Repay").click()
    expect(status).to_contain_text("No debt.")
    assert "bonds" not in game.save()
    page.get_by_test_id("tab-budget").click()


def check_rent_assistance(game) -> None:
    """Players help renters with low incomes and see what that costs."""
    page = game.page
    page.get_by_test_id("tab-housing").click()
    status = page.get_by_test_id("rent-status")
    expect(status).to_contain_text("a month")
    assert "rentAssistance" not in game.save()
    help_with = page.get_by_test_id("rent-assistance")
    help_with.select_option("half")
    expect(page.locator("#notification")).to_contain_text("get half of what their rent is too high")
    save = game.save()
    assert save["rentAssistance"] == {"help": "half", "owed": 0}
    game.load(save)
    expect(help_with).to_have_value("half")
    help_with.select_option("none")
    expect(page.locator("#notification")).to_contain_text("Renters get no help")
    assert "rentAssistance" not in game.save()
    page.get_by_test_id("tab-housing").click()


def check_public_rent(game) -> None:
    """Players choose what tenants of city homes pay."""
    page = game.page
    page.get_by_test_id("tab-housing").click()
    status = page.get_by_test_id("public-rent-status")
    expect(status).to_contain_text("would pay $500 a month at most")
    assert "publicHomes" not in game.save()
    rent = page.get_by_test_id("public-rent")
    rent.select_option("half")
    expect(page.locator("#notification")).to_contain_text("pay $250 a month at most")
    expect(status).to_contain_text("would pay $250 a month at most")
    save = game.save()
    assert save["publicHomes"]["rent"] == "half"
    game.load(save)
    expect(rent).to_have_value("half")
    rent.select_option("full")
    assert "publicHomes" not in game.save()
    page.get_by_test_id("tab-housing").click()


def check_rent_limit(game) -> None:
    """Players choose how much rents may rise."""
    page = game.page
    page.get_by_test_id("tab-housing").click()
    status = page.get_by_test_id("rent-limit-status")
    expect(status).to_contain_text("Owners ask for what the market pays.")
    assert "rentLimit" not in game.save()
    limit = page.get_by_test_id("rent-limit")
    limit.select_option("two")
    expect(page.locator("#notification")).to_contain_text("Rents may rise by 2% a year.")
    expect(status).to_contain_text("Rents may rise by 2% a year.")
    save = game.save()
    assert save["rentLimit"]["rise"] == "twoPercent"
    game.load(save)
    expect(limit).to_have_value("two")
    limit.select_option("none")
    expect(page.locator("#notification")).to_contain_text("Owners can ask for any rent.")
    assert "rentLimit" not in game.save()
    page.get_by_test_id("tab-housing").click()


def check_reversals() -> None:
    """Voters doubt a mayor who takes a rule back soon."""
    with open_game(start="play-living") as game:
        page = game.page
        game.call("setSpeed", 0)
        page.get_by_test_id("tab-city").click()
        status = page.get_by_test_id("reversals")
        expect(status).to_contain_text("Voters see a clear course.")
        for choice in ("paid", "none"):
            page.get_by_test_id("auditors").select_option(choice)
            game.step(55)
        expect(status).to_contain_text("You changed your mind about auditors")
        assert game.save()["reversals"]["changes"][-1]["reversal"] is True


def check_attendance(game) -> None:
    """Players see which pupils stay at home, and pay for meals at schools."""
    page = game.page
    page.get_by_test_id("tab-city").click()
    expect(page.get_by_test_id("attendance")).to_contain_text("on a usual day")
    meals = page.get_by_test_id("meals")
    status = page.get_by_test_id("meals-status")
    expect(status).to_contain_text("They would cost $")
    meals.select_option("offered")
    expect(page.locator("#notification")).to_contain_text("a free meal at school")
    expect(status).to_contain_text("Meals cost $")
    save = game.save()
    assert save["attendance"]["meals"] is True
    buses = page.get_by_test_id("school-buses")
    buses.select_option("offered")
    expect(page.locator("#notification")).to_contain_text("Buses bring all pupils to school.")
    save = game.save()
    assert save["attendance"]["buses"] is True
    game.load(save)
    expect(meals).to_have_value("offered")
    meals.select_option("none")
    expect(status).to_contain_text("They would cost $")
    page.get_by_test_id("tab-city").click()


def check_justice(game) -> None:
    """Players choose what follows for those whom the police catch, and see what it does."""
    page = game.page
    page.get_by_test_id("tab-city").click()
    sentence = page.get_by_test_id("sentence")
    status = page.get_by_test_id("sentence-status")
    panel = page.get_by_test_id("justice")
    expect(status).to_contain_text("get a warning")
    expect(panel).to_contain_text("As with warnings only")
    sentence.select_option("prison")
    expect(page.locator("#notification")).to_contain_text("stay in prison")
    expect(status).to_contain_text("$600 a month")
    save = game.save()
    assert save["justice"]["sentence"] == "prison"
    save["justice"]["held"] = 2.5
    game.load(save)
    expect(sentence).to_have_value("prison")
    expect(panel).to_contain_text("2.5 in prison")
    expect(panel).to_contain_text("less than with warnings only")
    sentence.select_option("warning")
    page.get_by_test_id("tab-city").click()


def check_long_illness(game) -> None:
    """Players see who is ill for long, and pay for check-ups."""
    page = game.page
    page.get_by_test_id("tab-city").click()
    illness = page.get_by_test_id("long-illness")
    expect(illness).to_contain_text("Under control")
    checkups = page.get_by_test_id("checkups")
    status = page.get_by_test_id("checkups-status")
    expect(status).to_contain_text("Without check-ups")
    checkups.select_option("offered")
    expect(page.locator("#notification")).to_contain_text("check all residents")
    expect(status).to_contain_text("Check-ups cost $")
    save = game.save()
    assert save["longIllness"]["checkups"] is True
    game.load(save)
    expect(checkups).to_have_value("offered")
    checkups.select_option("none")
    expect(status).to_contain_text("Without check-ups")
    page.get_by_test_id("tab-city").click()


def check_minimum_wage(game) -> None:
    """Players raise low wages and see whom that helps and what firms pay."""
    page = game.page
    page.get_by_test_id("tab-housing").click()
    status = page.get_by_test_id("minimum-wage-status")
    expect(status).to_contain_text("Firms can pay what they want.")
    assert "minimumWage" not in game.save()
    wage = page.get_by_test_id("minimum-wage")
    wage.select_option("twenty")
    expect(page.locator("#notification")).to_contain_text("at least $1,800 a month")
    expect(status).to_contain_text("at least $1,800 a month")
    effects = page.get_by_test_id("minimum-wage-effects")
    is_inside = effects.evaluate("it => it.scrollWidth <= it.clientWidth")
    assert is_inside, "the effects are wider than the panel"
    save = game.save()
    assert save["minimumWage"] == "twentyPercent"
    game.load(save)
    expect(wage).to_have_value("twenty")
    wage.select_option("none")
    expect(status).to_contain_text("Firms can pay what they want.")
    assert "minimumWage" not in game.save()
    page.get_by_test_id("tab-housing").click()


def check_household_months(game) -> None:
    """Players see how households changed from month to month, also after loading."""
    page = game.page
    game.step(100)
    page.get_by_test_id("tab-housing").click()
    people = page.get_by_test_id("households-people-panel")
    expect(people).to_contain_text("Last months of all households")
    save = game.save()
    months = save["residents"]["months"]
    last = months[-1]
    assert 0 <= save["clock"]["tick"] - last["tick"] < 50, last
    assert len(months) <= 24, len(months)
    text = f"{last['people']} people in {last['households']} households"
    expect(people).to_contain_text(text)
    expect(people).to_contain_text(f"Since month {max(months[0]['tick'], last['tick'] - 600) // 50}")
    game.load(save)
    expect(people).to_contain_text(text)


def check_families(game) -> None:
    """The city supports families, and players see whom that helps."""
    page = game.page
    # At the end of a month, the city would owe families something, which saves keep.
    speed = game.state()["speed"]
    game.call("setSpeed", 0)
    page.get_by_test_id("tab-housing").click()
    status = page.get_by_test_id("families-status")
    expect(status).to_contain_text("Families get nothing for their children.")
    assert "familyAllowance" not in game.save()
    families = page.get_by_test_id("families")
    families.select_option("large")
    expect(page.locator("#notification")).to_contain_text("Families get $120 a month")
    effects = page.get_by_test_id("families-effects")
    is_inside = effects.evaluate("it => it.scrollWidth <= it.clientWidth")
    assert is_inside, "the effects are wider than the panel"
    save = game.save()
    assert save["familyAllowance"] == {"allowance": "large"}, save["familyAllowance"]
    game.load(save)
    expect(families).to_have_value("large")
    who = page.get_by_test_id("supported-families")
    who.select_option("poor")
    expect(status).to_contain_text("Families with low incomes get $120 a month")
    assert game.save()["familyAllowance"] == {"allowance": "large", "families": "poor"}
    who.select_option("all")
    families.select_option("none")
    assert "familyAllowance" not in game.save()
    page.get_by_test_id("tab-housing").click()
    game.call("setSpeed", speed)


def check_evictions(game) -> None:
    """Players choose when owners can evict renters who do not pay."""
    page = game.page
    page.get_by_test_id("tab-housing").click()
    status = page.get_by_test_id("evictions-status")
    expect(status).to_contain_text("Owners cannot evict anyone.")
    assert "evictions" not in game.save()
    rule = page.get_by_test_id("evictions")
    rule.select_option("six")
    expect(page.locator("#notification")).to_contain_text("who owe 6 months of rent")
    expect(status).to_contain_text("Courts decide from tick")
    save = game.save()
    assert save["evictions"] == {"rule": "sixMonths", "from": save["clock"]["tick"] + 50}
    game.load(save)
    expect(rule).to_have_value("six")
    rule.select_option("none")
    expect(page.locator("#notification")).to_contain_text("Owners cannot evict anyone.")
    assert "evictions" not in game.save()
    page.get_by_test_id("tab-housing").click()


def check_profit_tax(game) -> None:
    """Players set a tax on profits and see who would pay."""
    page = game.page
    page.get_by_test_id("tab-budget").click()
    status = page.get_by_test_id("profit-status")
    assert "profitTax" not in game.save()
    share = page.get_by_test_id("profit-tax")
    share.select_option("0.2")
    expect(page.locator("#notification")).to_contain_text("Firms pay 20% of their profits.")
    page.get_by_test_id("profit-relief").select_option("spared")
    expect(page.locator("#notification")).to_contain_text("New firms pay no profit tax at first.")
    expect(status).to_contain_text("New firms pay nothing for 10 months.")
    save = game.save()
    assert save["profitTax"] == {"rate": 0.2, "sparesNew": True, "collected": 0}
    game.load(save)
    expect(share).to_have_value("0.2")
    expect(page.get_by_test_id("profit-relief")).to_have_value("spared")
    page.get_by_test_id("profit-relief").select_option("none")
    losses = page.get_by_test_id("profit-losses")
    losses.select_option("count")
    expect(page.locator("#notification")).to_contain_text("once their losses are made up for")
    save = game.save()
    assert save["profitTax"] == {"rate": 0.2, "sparesNew": False, "offsetsLosses": True, "collected": 0}
    game.load(save)
    expect(losses).to_have_value("count")
    losses.select_option("ignored")
    share.select_option("0")
    expect(page.locator("#notification")).to_contain_text("Firms pay no tax on profits.")
    assert "profitTax" not in game.save()
    page.get_by_test_id("tab-budget").click()


def check_chronicle() -> None:
    """The city writes down what happened, and the save keeps it."""
    with open_game(start="play-living") as game:
        game.call("setSpeed", 0)
        game.page.get_by_test_id("tab-city").click()
        chronicle = game.page.get_by_test_id("chronicle")
        expect(chronicle).to_contain_text("Month 1: 100 people live here")
        assert "years" not in game.save()["chronicle"]
        game.step(600 - game.save()["clock"]["tick"])
        expect(chronicle).to_contain_text("approve of the mayor")
        save = game.save()
        assert save["chronicle"]["years"][0]["tick"] == 600
        game.load(save)
        expect(chronicle).to_contain_text("100 people live here")
        # Players add notes of their own.
        write = game.page.get_by_test_id("write-note")
        write.click()
        expect(game.page.locator("#notification")).to_contain_text("Write something first")
        game.page.get_by_test_id("note").fill("We built <this> town.")
        write.click()
        expect(chronicle.locator("q")).to_have_text("We built <this> town.")
        expect(game.page.get_by_test_id("note")).to_have_value("")
        save = game.save()
        assert save["chronicle"]["notes"] == [{"tick": 600, "text": "We built <this> town."}]
        chronicle.get_by_text("Take out").click()
        expect(chronicle.locator("q")).to_have_count(0)
        assert "notes" not in game.save()["chronicle"]
        game.load(save)
        expect(chronicle.locator("q")).to_have_count(1)


def check_hearings() -> None:
    """The city asks neighbors before others build, and the save keeps it."""
    with open_game(start="play-living") as game:
        page = game.page
        game.call("setSpeed", 0)
        page.get_by_test_id("tab-city").click()
        hearings = page.get_by_test_id("hearings")
        status = page.get_by_test_id("hearings-status")
        expect(status).to_contain_text("With hearings, new projects would wait")
        assert "hearings" not in game.save()
        hearings.select_option("held")
        expect(page.locator("#notification")).to_contain_text("asks the neighbors")
        expect(status).to_contain_text("In 3 months, people march only")
        save = game.save()
        assert save["hearings"] == {"since": save["clock"]["tick"]}, save["hearings"]
        game.step(150)
        expect(status).to_contain_text("People feel heard")
        game.load(save)
        expect(hearings).to_have_value("held")
        hearings.select_option("none")
        assert "hearings" not in game.save()


def check_seasons() -> None:
    """Visitors come by season, and a winter market draws more."""
    with open_game(start="play-living") as game:
        page = game.page
        game.call("setSpeed", 0)
        page.get_by_test_id("tab-budget").click()
        market = page.get_by_test_id("winter-market")
        status = page.get_by_test_id("winter-market-status")
        expect(page.get_by_test_id("seasons")).to_contain_text("Winter, now")
        expect(status).to_contain_text("A market would cost $1,200")
        assert "winterMarket" not in game.save()
        market.select_option("held")
        expect(page.locator("#notification")).to_contain_text("a market each winter")
        expect(status).to_contain_text("The market costs $1,200")
        save = game.save()
        assert save["winterMarket"] is True
        game.load(save)
        expect(market).to_have_value("held")
        market.select_option("none")
        assert "winterMarket" not in game.save()
        rates = page.get_by_test_id("hotel-pricing")
        quotes = page.get_by_test_id("seasons")
        expect(rates).to_have_value("fixed")
        expect(page.locator("#hotel-pricing-help")).to_contain_text("$100")
        before = quotes.text_content()
        before_html = quotes.inner_html()
        rates.select_option("seasonal")
        expect(quotes).to_contain_text("$80")
        expect(quotes).to_contain_text("$120")
        snap = game.save()
        assert snap["hotels"]["seasonalPricing"] is True
        game.load(snap)
        expect(rates).to_have_value("seasonal")
        rates.select_option("fixed")
        assert "seasonalPricing" not in game.save().get("hotels", {})
        expect(quotes).to_have_text(before)
        assert quotes.inner_html() == before_html


def check_culture() -> None:
    """Money for culture lets districts build traditions, and the save keeps them."""
    with open_game(start="play-living") as game:
        page = game.page
        game.call("setSpeed", 0)
        page.get_by_test_id("tab-city").click()
        culture = page.get_by_test_id("culture")
        status = page.get_by_test_id("culture-status")
        traditions = page.get_by_test_id("traditions")
        expect(status).to_contain_text("The city pays nothing for culture.")
        expect(traditions).to_contain_text("No district has traditions yet.")
        assert "culture" not in game.save()
        culture.select_option("generous")
        expect(page.locator("#notification")).to_contain_text("a lot of money")
        assert game.save()["culture"] == {"funding": "generous"}, game.save()["culture"]
        month = page.get_by_test_id("culture-month")
        month.select_option("summer")
        expect(page.get_by_test_id("culture-month-status")).to_contain_text("begins in")
        assert game.save()["culture"]["month"] == "summer"
        month.select_option("none")
        game.step(100)
        expect(traditions).to_contain_text("First steps")
        save = game.save()
        assert 0 < save["culture"]["traditions"][0]["strength"] < 0.15
        game.load(save)
        expect(culture).to_have_value("generous")
        expect(traditions).to_contain_text("First steps")


def check_credit_history() -> None:
    """Lenders remember that the city paid its bills, and the save keeps it."""
    with open_game(start="play-living") as game:
        game.call("setSpeed", 0)
        game.page.get_by_test_id("tab-budget").click()
        history = game.page.get_by_test_id("credit-history")
        expect(history).to_contain_text("Rating: BBB.")
        game.step(100)
        expect(history).to_contain_text("The city has paid all its bills for")
        save = game.save()
        assert 0 < save["creditHistory"]["trust"] < 0.2, save["creditHistory"]
        game.load(save)
        expect(history).to_contain_text("Lenders trust it: new bonds cost")


def check_laboratory() -> None:
    """A laboratory warns of the flu earlier, and the save keeps it."""
    with open_game(start="play-living") as game:
        page = game.page
        game.call("setSpeed", 0)
        page.get_by_test_id("tab-city").click()
        laboratory = page.get_by_test_id("laboratory")
        status = page.get_by_test_id("laboratory-status")
        expect(status).to_contain_text("A laboratory looks for the flu in sewage and clinics")
        assert "flu" not in game.save()
        laboratory.select_option("run")
        expect(page.locator("#notification")).to_contain_text("now looks for the flu")
        expect(status).to_contain_text("People hear of the flu")
        save = game.save()
        assert save["flu"]["laboratory"] is True, save["flu"]
        game.load(save)
        expect(laboratory).to_have_value("run")
        laboratory.select_option("none")
        assert "flu" not in game.save()


def check_advertising() -> None:
    """With advertising, more people hear of the city, and the save keeps it."""
    with open_game(start="play-living") as game:
        page = game.page
        game.call("setSpeed", 0)
        page.get_by_test_id("tab-budget").click()
        advertising = page.get_by_test_id("advertising")
        status = page.get_by_test_id("advertising-status")
        expect(status).to_contain_text("In the region it costs $1,000 a month")
        assert "advertising" not in game.save()
        advertising.select_option("country")
        expect(page.locator("#notification")).to_contain_text("advertises in the whole country")
        assert game.save()["advertising"] == {"reach": "country", "heard": 0}
        audience = page.get_by_test_id("advertising-audience")
        audience.select_option("residents")
        expect(status).to_contain_text("more new residents in the end")
        assert game.save()["advertising"]["audience"] == "residents"
        audience.select_option("visitors")
        assert "audience" not in game.save()["advertising"]
        game.step(50)
        expect(status).to_contain_text("8% of the people outside have heard of it")
        save = game.save()
        assert 0.07 < save["advertising"]["heard"] < 0.09, save["advertising"]
        game.load(save)
        expect(advertising).to_have_value("country")
        expect(status).to_contain_text("It costs $2,800 a month")


def check_crowds() -> None:
    """A limit on rooms is kept, and the panel tells how crowded the city is."""
    with open_game(start="play-living") as game:
        page = game.page
        game.call("setSpeed", 0)
        page.get_by_test_id("tab-budget").click()
        limit = page.get_by_test_id("room-limit")
        crowds = page.get_by_test_id("crowds")
        expect(crowds).to_contain_text("more than 10 guests for 100 residents")
        assert "hotels" not in game.save()
        limit.select_option("50")
        expect(page.locator("#notification")).to_contain_text("50% of their rooms at most")
        save = game.save()
        assert save["hotels"]["roomLimit"] == 50, save["hotels"]
        game.load(save)
        expect(limit).to_have_value("50")
        limit.select_option("100")
        assert "hotels" not in game.save()


def check_deadlines() -> None:
    """The city sets deadlines for permits, and the save keeps them."""
    with open_game(start="play-living") as game:
        page = game.page
        game.call("setSpeed", 0)
        page.get_by_test_id("tab-city").click()
        deadlines = page.get_by_test_id("deadlines")
        status = page.get_by_test_id("deadlines-status")
        expect(status).to_contain_text("Extra staff would cost $250 for each.")
        assert "deadlines" not in game.save()
        deadlines.select_option("half")
        expect(page.locator("#notification")).to_contain_text("in half of the time")
        save = game.save()
        assert save["deadlines"] == {"areSet": True}, save["deadlines"]
        game.load(save)
        expect(deadlines).to_have_value("half")
        deadlines.select_option("none")
        assert "deadlines" not in game.save()


def check_stay_grants() -> None:
    """Graduates without a fitting job leave, unless the city pays them."""
    with open_game(start="play-living") as game:
        page = game.page
        game.call("setSpeed", 0)
        page.get_by_test_id("tab-economy").click()
        status = page.get_by_test_id("stay-grants-status")
        # By then, the first firms closed.
        game.step(1_300 - game.save()["clock"]["tick"])
        save = game.save()
        save["training"] = {"graduates": [0, 8]}
        game.load(save)
        game.step(50)
        expect(status).to_contain_text("find no job that needs what they know")
        expect(status).to_contain_text("If the city paid them")
        page.get_by_test_id("stay-grants").select_option("paid")
        expect(page.locator("#notification")).to_contain_text("pays graduates without a fitting job")
        expect(status).to_contain_text("The city pays them $")
        assert game.save()["training"]["stayGrants"] is True


def check_recruiting() -> None:
    """The city helps skilled people to move in, and the save keeps it."""
    with open_game(start="play-living") as game:
        page = game.page
        game.call("setSpeed", 0)
        page.get_by_test_id("tab-economy").click()
        recruiting = page.get_by_test_id("recruiting")
        status = page.get_by_test_id("recruiting-status")
        expect(status).to_contain_text("jobs stay open because nobody has the skills.")
        assert "training" not in game.save()
        game.step(150)
        expect(status).to_contain_text("would come for $600 each")
        recruiting.select_option("help")
        expect(page.locator("#notification")).to_contain_text("helps people with skills to move here")
        game.step(50)
        save = game.save()
        assert save["training"]["recruits"] is True, save["training"]
        assert sum(save["training"]["graduates"]) > 0, save["training"]
        game.load(save)
        expect(recruiting).to_have_value("help")
        apprentices = page.get_by_test_id("apprentices")
        status = page.get_by_test_id("apprentices-status")
        expect(status).to_contain_text("Nobody counted the workers yet.")
        game.step(50)
        expect(status).to_contain_text("people without skills would learn a trade in firms")
        apprentices.select_option("paid")
        expect(page.locator("#notification")).to_contain_text("The city pays firms that take apprentices.")
        expect(status).to_contain_text("people without skills learn a trade in firms")
        save = game.save()
        assert save["training"]["apprentices"] is True, save["training"]
        game.load(save)
        expect(apprentices).to_have_value("paid")


def check_park_lights() -> None:
    """The city lights its parks, and the save keeps it."""
    with open_game(start="play-living") as game:
        page = game.page
        game.call("setSpeed", 0)
        page.get_by_test_id("tab-city").click()
        lights = page.get_by_test_id("park-lights")
        status = page.get_by_test_id("park-lights-status")
        expect(status).to_contain_text("There are no parks yet.")
        assert "parkLights" not in game.save()
        lights.select_option("lit")
        expect(page.locator("#notification")).to_contain_text("Parks have light at night.")
        save = game.save()
        assert save["parkLights"] is True
        game.load(save)
        expect(lights).to_have_value("lit")
        lights.select_option("none")
        assert "parkLights" not in game.save()


def check_park_wear() -> None:
    """Players renew a worn park in the Inspector."""
    with open_game(start="play-living") as game:
        page = game.page
        game.call("setSpeed", 0)
        save = game.save()
        assert "parks" not in save
        x, y = 50, 40
        save["parks"] = [{"x": x, "y": y, "kind": "pocket-park", "wear": 0.5}]
        game.load(save)
        page.get_by_test_id("tab-budget").click()
        expect(page.get_by_test_id("renewal-budget-status")).to_contain_text("1 park is worn")
        game.call("inspect", x, y)
        inspector = page.locator("#inspector-content")
        expect(inspector).to_contain_text("Condition: 50%")
        page.get_by_test_id("park-renew").click()
        expect(page.locator("#notification")).to_contain_text("Park renewed for $1,200.")
        expect(inspector).to_contain_text("Condition: 100%")
        assert "wear" not in game.save()["parks"][0]


def check_population_outlook() -> None:
    """The Housing panel says how the city would age."""
    with open_game(start="play-living") as game:
        game.call("setSpeed", 0)
        game.page.get_by_test_id("tab-housing").click()
        outlook = game.page.get_by_test_id("population-outlook")
        expect(outlook).to_contain_text("If nobody moved in or out")
        expect(outlook).to_contain_text("In 20 years")
        expect(outlook).to_contain_text("for each 100 of working age")


def check_wells() -> None:
    """Water plants pump ground water, and the save keeps it."""
    with open_game(start="play-living") as game:
        page = game.page
        game.call("setSpeed", 0)
        page.get_by_test_id("tab-city").click()
        wells = page.get_by_test_id("wells")
        status = page.get_by_test_id("wells-status")
        expect(status).to_contain_text("Ground water: 100%.")
        assert "groundwater" not in game.save()
        wells.select_option("deep")
        expect(page.locator("#notification")).to_contain_text("Water plants pump ground water.")
        save = game.save()
        assert save["groundwater"] == {"hasWells": True, "level": 1}, save["groundwater"]
        game.load(save)
        expect(wells).to_have_value("deep")
        wells.select_option("none")
        assert "groundwater" not in game.save()


def check_step_free() -> None:
    """The city builds ramps and lifts, and the save keeps them."""
    with open_game(start="play-living") as game:
        page = game.page
        game.call("setSpeed", 0)
        page.get_by_test_id("tab-city").click()
        ways = page.get_by_test_id("step-free")
        status = page.get_by_test_id("step-free-status")
        expect(status).to_contain_text("With ramps and lifts everywhere")
        assert "stepFree" not in game.save()
        ways.select_option("built")
        expect(page.locator("#notification")).to_contain_text("The city builds ramps and lifts.")
        save = game.save()
        assert save["stepFree"] == {"isBuilt": True, "done": 0}, save["stepFree"]
        game.load(save)
        expect(ways).to_have_value("built")
        ways.select_option("none")
        assert "stepFree" not in game.save()


def check_community() -> None:
    """The city helps groups of neighbors, and the save keeps them."""
    with open_game(start="play-living") as game:
        page = game.page
        game.call("setSpeed", 0)
        page.get_by_test_id("tab-city").click()
        groups = page.get_by_test_id("community")
        status = page.get_by_test_id("community-status")
        expect(status).to_contain_text("No groups yet.")
        assert "community" not in game.save()
        groups.select_option("staff")
        expect(page.locator("#notification")).to_contain_text("The city pays for rooms and staff")
        game.step(100)
        expect(status).to_contain_text("of the residents are in a group")
        save = game.save()
        assert save["community"]["support"] == "staff", save["community"]
        assert save["community"]["members"] > 0, save["community"]
        game.load(save)
        expect(groups).to_have_value("staff")


def check_electric_cars() -> None:
    """Cars become electric with charging points, and the save keeps it."""
    with open_game(start="play-living") as game:
        page = game.page
        game.call("setSpeed", 0)
        page.get_by_test_id("tab-city").click()
        cars = page.get_by_test_id("electric-cars")
        status = page.get_by_test_id("electric-cars-status")
        expect(status).to_contain_text("All cars burn fuel.")
        assert "electricCars" not in game.save()
        cars.select_option("paid")
        expect(page.locator("#notification")).to_contain_text("people buy electric cars")
        game.step(100)
        expect(status).to_contain_text("of the cars are electric")
        save = game.save()
        assert save["electricCars"]["hasPoints"] is True, save["electricCars"]
        game.load(save)
        expect(cars).to_have_value("paid")


def check_warnings_programs_and_radio() -> None:
    """Drills teach residents, parks get programs, the city has a station; saves keep that."""
    with open_game(start="play-living") as game:
        page = game.page
        message = page.locator("#notification")
        game.call("setSpeed", 0)
        page.get_by_test_id("tab-city").click()
        warnings = page.get_by_test_id("warnings")
        status = page.get_by_test_id("warnings-status")
        expect(status).to_contain_text("Nobody warns people.")
        warnings.select_option("paid")
        expect(message).to_contain_text("pays for sirens and drills")
        expect(page.get_by_test_id("park-programs-status")).to_contain_text("no parks")
        page.get_by_test_id("park-programs").select_option("offered")
        expect(message).to_contain_text("sports and classes in its parks")
        cars = page.get_by_test_id("car-tax-status")
        expect(cars).to_contain_text("People here have")
        page.get_by_test_id("car-tax").select_option("high")
        expect(cars).to_contain_text("$25 a month for each car brings")
        radio = page.get_by_test_id("city-radio")
        radio.select_option("on")
        expect(page.get_by_test_id("city-radio-status")).to_contain_text("tells your side")
        game.step(100)
        expect(status).to_contain_text("of the residents know what to do")
        save = game.save()
        assert save["warnings"]["isPaid"] is True, save["warnings"]
        assert save["carTax"]["rate"] == "high", save["carTax"]
        assert save["parkPrograms"] == {"areOffered": True}, save["parkPrograms"]
        game.load(save)
        expect(warnings).to_have_value("paid")
        expect(radio).to_have_value("on")
        assert save["cityRadio"] == {"isOnAir": True}, save["cityRadio"]


def check_fire_aid() -> None:
    """The city agrees with other towns on help with fires, and the save keeps it."""
    with open_game(start="play-living") as game:
        page = game.page
        game.call("setSpeed", 0)
        page.get_by_test_id("tab-city").click()
        aid = page.get_by_test_id("fire-aid")
        status = page.get_by_test_id("fire-aid-status")
        expect(status).to_contain_text("Nobody comes if the city has no fire engine to send.")
        assert "fireAid" not in game.save()
        aid.select_option("agreed")
        expect(page.locator("#notification")).to_contain_text("Fire crews of other towns come")
        expect(status).to_contain_text("so the city pays $40.")
        save = game.save()
        assert save["fireAid"] == {"isAgreed": True}, save["fireAid"]
        aid.select_option("none")
        expect(page.locator("#notification")).to_contain_text("no longer come")
        assert "fireAid" not in game.save()
        game.load(save)
        expect(aid).to_have_value("agreed")


def check_loan_guarantees() -> None:
    """The city vouches for the loans of new firms, and the save keeps it."""
    with open_game(start="play-living") as game:
        page = game.page
        game.call("setSpeed", 0)
        page.get_by_test_id("tab-city").click()
        loans = page.get_by_test_id("loan-guarantees")
        status = page.get_by_test_id("loan-guarantees-status")
        expect(status).to_contain_text("The city vouches for nobody.")
        assert "loanGuarantees" not in game.save()
        loans.select_option("yes")
        expect(page.locator("#notification")).to_contain_text("The city vouches for the debts")
        expect(status).to_contain_text("The city vouches for the debts of new firms")
        save = game.save()
        assert save["loanGuarantees"]["isOffered"] is True, save["loanGuarantees"]
        loans.select_option("no")
        expect(status).to_contain_text("The city vouches for no")
        game.load(save)
        expect(loans).to_have_value("yes")


def check_land_use() -> None:
    """Farmers lease land, wood is cut, and the money is in the books."""
    with open_game(start="play-living") as game:
        page = game.page
        message = page.locator("#notification")
        game.call("setSpeed", 0)
        page.get_by_test_id("tab-city").click()
        before = game.save()
        for name, value, said in [
            ("fields", "grain", "Farmers grow grain"),
            ("field-water", "spare", "Fields get water in droughts"),
            ("woods", "heavy", "The city has many trees cut."),
        ]:
            page.get_by_test_id(name).select_option(value)
            expect(message).to_contain_text(said)
        expect(page.get_by_test_id("fields-status")).to_contain_text("The soil gives 100%")
        page.get_by_test_id("ground-cleaning").select_option("crews")
        expect(message).to_contain_text("Crews now take the dirt")
        expect(page.get_by_test_id("ground-cleaning-status")).to_contain_text("ground")
        page.get_by_test_id("flu-agreement").select_option("agreed")
        expect(message).to_contain_text("warn each other of the flu")
        page.get_by_test_id("research-licences").select_option("sold")
        expect(message).to_contain_text("Firms in other cities can buy")
        expect(page.get_by_test_id("credits")).to_contain_text("Angus Johnson")
        expect(page.get_by_test_id("woods-status")).to_contain_text("forest")
        game.step(200)
        after = game.save()
        assert after["fields"]["fertility"] < 1 and after["fields"]["areWatered"], after["fields"]
        reasons = {it["reason"] for it in after["treasury"]["transactions"]}
        assert "Leased fields" in reasons, reasons
        game.load(before)
        expect(page.get_by_test_id("fields")).to_have_value("none")
        game.load(after)
        expect(page.get_by_test_id("fields")).to_have_value("grain")


def check_offline() -> None:
    """Once it is open, the game needs no network, and it never asks anyone else for anything."""
    asked: list[str] = []
    with open_game(start="play-living", prepare=lambda page: page.on("request", lambda it: asked.append(it.url))) as game:
        page = game.page
        home = page.url.split("/", 3)[:3]
        game.call("setSpeed", 0)
        page.wait_for_function("() => !document.querySelector('#loading')")
        page.wait_for_timeout(1500)
        strangers = [it for it in asked if it.split("/", 3)[:3] != home and not it.startswith(("data:", "blob:"))]
        assert asked and not strangers, strangers
        asked.clear()
        page.context.set_offline(True)
        page.unroute_all()
        for name in ["city", "economy", "housing", "budget"]:
            page.get_by_test_id(f"tab-{name}").click()
        page.get_by_test_id("tab-city").click()
        page.get_by_test_id("service-tunnels").select_option("dug")
        expect(page.locator("#notification")).to_contain_text("The city digs tunnels")
        game.step(120)
        expect(page.get_by_test_id("service-tunnels-status")).to_contain_text("of the tunnels are ready")
        save = game.save()
        game.load(save)
        assert game.save()["serviceTunnels"]["areKept"] is True
        left = [it for it in asked if not it.startswith(("data:", "blob:"))]
        assert not left, left


def check_wages_and_names() -> None:
    """A tax on wages, wages of apprentices, a campaign and a rule on debt, and the save keeps them."""
    with open_game(start="play-living") as game:
        page = game.page
        message = page.locator("#notification")
        game.call("setSpeed", 0)
        page.get_by_test_id("tab-city").click()
        before = game.save()
        for name, field, value, said, saved in [
            ("wage-tax", "wageTax", "high", "People pay 3% of their wages.", {"rate": "high", "collected": 0}),
            ("apprentice-wages", "apprenticeWages", "raised", "The city adds $80", {"areRaised": True}),
            ("image-campaign", "imageCampaign", "runs", "The city tells people", {"isRun": True}),
            ("debt-advice", "debtAdvice", "plans", "The city adds to what", {"isOffered": True, "owed": 0}),
            ("debt-rule", "debtRule", "half", "The city promises to owe half", {"isKept": True}),
        ]:
            assert field not in before
            page.get_by_test_id(name).select_option(value)
            expect(message).to_contain_text(said)
            expect(page.get_by_test_id(f"{name}-status")).not_to_be_empty()
            assert game.save()[field] == saved, game.save()[field]
        save = game.save()
        game.load(before)
        expect(page.get_by_test_id("wage-tax")).to_have_value("none")
        game.load(save)
        expect(page.get_by_test_id("wage-tax")).to_have_value("high")
        expect(page.get_by_test_id("image-campaign")).to_have_value("runs")
        game.step(250)
        assert game.save()["households"]["books"]["month"]["wageTax"] > 0


def check_taxis() -> None:
    """People take taxis once the city licenses them, and the save keeps it."""
    with open_game(start="play-living") as game:
        page = game.page
        game.call("setSpeed", 0)
        page.get_by_test_id("tab-city").click()
        taxis = page.get_by_test_id("taxis")
        status = page.get_by_test_id("taxis-status")
        expect(status).to_contain_text("There are no taxis.")
        assert "taxis" not in game.save()
        taxis.select_option("many")
        expect(page.locator("#notification")).to_contain_text("Many taxis drive in the city.")
        game.step(200)
        expect(status).to_contain_text("took one.")
        save = game.save()
        assert save["taxis"]["licenses"] == "many", save["taxis"]
        assert save["taxis"]["lastRides"] > 0, save["taxis"]
        game.load(save)
        expect(taxis).to_have_value("many")


def check_internet() -> None:
    """A network for fast internet grows each month, and the save keeps it."""
    with open_game(start="play-living") as game:
        page = game.page
        game.call("setSpeed", 0)
        page.get_by_test_id("tab-city").click()
        internet = page.get_by_test_id("internet")
        status = page.get_by_test_id("internet-status")
        expect(status).to_contain_text("Nobody has fast internet.")
        assert "internet" not in game.save()
        internet.select_option("growing")
        expect(page.locator("#notification")).to_contain_text("connects more residents")
        game.step(100)
        expect(status).to_contain_text("of the residents have fast internet.")
        save = game.save()
        assert save["internet"]["isGrowing"] is True, save["internet"]
        assert 0 < save["internet"]["share"] < 0.2, save["internet"]
        game.load(save)
        expect(internet).to_have_value("growing")
        internet.select_option("none")
        expect(status).not_to_contain_text("connecting")


def check_family_doctors() -> None:
    """The city pays family doctors, and the save keeps them."""
    with open_game(start="play-living") as game:
        page = game.page
        game.call("setSpeed", 0)
        page.get_by_test_id("tab-city").click()
        doctors = page.get_by_test_id("family-doctors")
        status = page.get_by_test_id("doctors-status")
        expect(status).to_contain_text("Nobody has a family doctor.")
        assert "familyDoctors" not in game.save()
        doctors.select_option("paid")
        expect(page.locator("#notification")).to_contain_text("The city pays family doctors.")
        game.step(100)
        expect(status).to_contain_text("and more each month up to 90%")
        save = game.save()
        assert save["familyDoctors"]["arePaid"] is True, save["familyDoctors"]
        assert save["familyDoctors"]["share"] > 0, save["familyDoctors"]
        game.load(save)
        expect(doctors).to_have_value("paid")


def check_unmatched() -> None:
    """Players read who finds no work, home, seat or help, and why."""
    with open_game(start="play-living") as game:
        page = game.page
        game.call("setSpeed", 0)
        page.get_by_test_id("tab-city").click()
        game.step(100)
        reasons = page.get_by_test_id("unmatched")
        for label in ("Work", "Homes", "Elementary schools", "Fire", "Police"):
            expect(reasons).to_contain_text(label)
        # This town has no police station.
        expect(reasons).to_contain_text("100% too far")


def check_street_trees() -> None:
    """The city plants trees along streets, and the save keeps them."""
    with open_game(start="play-living") as game:
        page = game.page
        game.call("setSpeed", 0)
        page.get_by_test_id("tab-city").click()
        trees = page.get_by_test_id("street-trees")
        status = page.get_by_test_id("street-trees-status")
        expect(status).to_contain_text("No trees along streets.")
        assert "streetTrees" not in game.save()
        trees.select_option("planted")
        expect(page.locator("#notification")).to_contain_text("The city plants trees along all streets.")
        save = game.save()
        assert save["streetTrees"] == {"arePlanted": True, "grown": 0}, save["streetTrees"]
        game.load(save)
        expect(trees).to_have_value("planted")
        trees.select_option("none")
        assert "streetTrees" not in game.save()


def check_renewal_budget() -> None:
    """The city renews worn services by itself, as far as its budget goes."""
    with open_game(start="play-living") as game:
        page = game.page
        game.call("setSpeed", 0)
        page.get_by_test_id("tab-budget").click()
        budget = page.get_by_test_id("renewal-budget")
        status = page.get_by_test_id("renewal-budget-status")
        expect(status).to_contain_text("renews nothing by itself")
        assert "renewalBudget" not in game.save()
        budget.select_option("50000")
        expect(page.locator("#notification")).to_contain_text("up to $50,000 a month")
        save = game.save()
        assert save["renewalBudget"] == {"monthly": 50_000, "spent": 0, "renewed": 0}, save["renewalBudget"]
        worn = save["civicInstitutions"]["facilities"][0]
        worn["condition"] = 60
        game.load(save)
        expect(budget).to_have_value("50000")
        game.step(51 - save["clock"]["tick"] % 50)
        expect(status).to_contain_text("Last month, $")
        save = game.save()
        now = save["civicInstitutions"]["facilities"][0]
        assert now["condition"] > 90, now
        budget.select_option("0")
        assert "renewalBudget" not in game.save()


def check_reserve_fund() -> None:
    """The city sets money aside, gets it back, and the save keeps the fund."""
    with open_game(start="play-living") as game:
        page = game.page
        game.call("setSpeed", 0)
        page.get_by_test_id("tab-budget").click()
        fund = page.get_by_test_id("reserve-fund")
        status = page.get_by_test_id("reserve-fund-status")
        expect(status).to_contain_text("No reserve fund.")
        assert "reserveFund" not in game.save()
        fund.select_option("3")
        expect(page.locator("#notification")).to_contain_text("grows until it holds 3 months of costs")
        save = game.save()
        assert save["reserveFund"] == {"months": 3, "balance": 0}, save["reserveFund"]
        save["reserveFund"]["balance"] = 1200
        cash = save["treasury"]["balance"]
        game.load(save)
        expect(fund).to_have_value("3")
        expect(status).to_contain_text("The fund holds $1,200")
        fund.select_option("0")
        expect(page.locator("#notification")).to_contain_text("$1,200")
        save = game.save()
        assert "reserveFund" not in save
        assert save["treasury"]["balance"] == cash + 1200


def check_medicines() -> None:
    """The city pays for medicines, and the save keeps the choice."""
    with open_game(start="play-living") as game:
        page = game.page
        game.call("setSpeed", 0)
        game.step(200 - game.save()["clock"]["tick"])
        page.get_by_test_id("tab-city").click()
        medicines = page.get_by_test_id("medicines")
        status = page.get_by_test_id("medicines-status")
        expect(status).to_contain_text("If the city pays for medicines")
        medicines.select_option("paid")
        expect(page.locator("#notification")).to_contain_text("The city pays for medicines")
        expect(status).to_contain_text("a month")
        save = game.save()
        assert save["longIllness"]["medicines"] is True
        game.load(save)
        expect(medicines).to_have_value("paid")
        medicines.select_option("none")
        assert "medicines" not in game.save()["longIllness"]


def check_neighbors() -> None:
    """Players see what other towns take in taxes, and how the city compares."""
    with open_game(start="play-living") as game:
        page = game.page
        game.call("setSpeed", 0)
        page.get_by_test_id("tab-budget").click()
        neighbors = page.get_by_test_id("neighbors")
        expect(neighbors).to_contain_text("residents pay as much as there")
        rate = page.locator('[data-tax="residential"]')
        rate.fill("14")
        rate.press("Tab")
        expect(neighbors).to_contain_text("residents pay more than they would there")


def check_utility_board() -> None:
    """A board sets the prices of water and sewage, and the mayor cannot until later."""
    with open_game(start="play-living") as game:
        page = game.page
        game.call("setSpeed", 0)
        page.get_by_test_id("tab-budget").click()
        board = page.get_by_test_id("utility-board")
        status = page.get_by_test_id("utility-board-status")
        expect(status).to_contain_text("You set the prices below.")
        assert "utilityBoard" not in game.save()
        board.select_option("board")
        expect(page.locator("#notification")).to_contain_text("A board sets the prices")
        expect(status).to_contain_text("The board asks")
        expect(page.get_by_test_id("water-price")).to_be_disabled()
        expect(page.get_by_test_id("sewage-price")).to_be_disabled()
        save = game.save()
        assert save["utilityBoard"] == save["clock"]["tick"], save["utilityBoard"]
        board.select_option("mayor")
        expect(page.locator("#notification")).to_contain_text("The board stays for another 12 months")
        expect(board).to_have_value("board")
        save["utilityBoard"] = 0
        game.load(save)
        expect(board).to_have_value("board")


def check_social_tariff() -> None:
    """Households with low incomes pay less for water, and the save keeps the choice."""
    with open_game(start="play-living") as game:
        page = game.page
        game.call("setSpeed", 0)
        page.get_by_test_id("tab-budget").click()
        tariff = page.get_by_test_id("social-tariff")
        status = page.get_by_test_id("social-tariff-status")
        expect(status).to_contain_text("Nobody pays yet")
        assert "socialTariff" not in game.save()
        page.get_by_test_id("water-price").select_option("0.5")
        game.step(60)
        expect(status).to_contain_text("The city would get $")
        tariff.select_option("half")
        expect(page.locator("#notification")).to_contain_text("now pay half for water and sewage")
        expect(status).to_contain_text("instead of $")
        save = game.save()
        assert save["socialTariff"] == "half", save["socialTariff"]
        tariff.select_option("free")
        expect(status).to_contain_text("pay $0.00 each month")
        game.load(save)
        expect(tariff).to_have_value("half")
        tariff.select_option("full")
        assert "socialTariff" not in game.save()


def check_opening_hours() -> None:
    """Shops may stay open late, and the save keeps the hours."""
    with open_game(start="play-living") as game:
        page = game.page
        game.call("setSpeed", 0)
        page.get_by_test_id("tab-city").click()
        hours = page.get_by_test_id("opening-hours")
        status = page.get_by_test_id("opening-hours-status")
        expect(status).to_contain_text("Shops close in the evening")
        assert "openingHours" not in game.save()
        hours.select_option("all-night")
        expect(page.locator("#notification")).to_contain_text("may stay open all night")
        expect(status).to_contain_text("Compared with usual hours")
        save = game.save()
        assert save["openingHours"] == "allNight", save["openingHours"]
        game.load(save)
        expect(hours).to_have_value("all-night")
        hours.select_option("usual-hours")
        assert "openingHours" not in game.save()


def check_counselors() -> None:
    """Counselors lower stress, and the choice is saved."""
    with open_game(start="play-living") as game:
        page = game.page
        game.call("setSpeed", 0)
        page.get_by_test_id("tab-city").click()
        counselors = page.get_by_test_id("counselors")
        status = page.get_by_test_id("counselors-status")
        expect(status).to_contain_text("Counselors would reach")
        assert "counselors" not in game.save()
        counselors.select_option("offered")
        expect(page.locator("#notification")).to_contain_text("Counselors now take away")
        expect(status).to_contain_text("without counselors it would be")
        save = game.save()
        assert save["counselors"]["paid"] is True
        game.load(save)
        expect(counselors).to_have_value("offered")
        counselors.select_option("none")
        assert "counselors" not in game.save()


def check_leaving() -> None:
    """The Housing panel says who left the city because of stress, also after loading."""
    with open_game(start="play-living") as game:
        game.call("setSpeed", 0)
        game.page.get_by_test_id("tab-housing").click()
        panel = game.page.get_by_test_id("stress-panel")
        expect(panel).to_contain_text("Nobody in the last year")
        save = game.save()
        left = {"tick": save["clock"]["tick"] // 50 * 50, "people": 3, "cause": "debt"}
        save["leaving"] = {"left": [left]}
        game.load(save)
        expect(panel).to_contain_text("3 people in the last year, mostly because of debts")
        assert game.save()["leaving"] == save["leaving"]


def check_appeals() -> None:
    """Firms ask for a lower tax, and remember the answer."""
    with open_game(start="play-living") as game:
        page = game.page
        game.call("setSpeed", 0)
        page.get_by_test_id("tab-budget").click()
        page.get_by_test_id("profit-tax").select_option("0.2")
        page.get_by_test_id("tab-economy").click()
        appeals = page.get_by_test_id("appeals")
        expect(appeals).to_contain_text("Firms ask for nothing now.")
        # Firms ask every five months, and wait for two.
        game.step(250 - game.save()["clock"]["tick"])
        expect(appeals).to_contain_text("firms ask for a profit tax of 12% at most")
        page.locator('[data-action="promise-appeal"]').click()
        expect(appeals).to_contain_text("You promised firms")
        save = game.save()
        assert save["appeals"]["open"]["isPromised"] is True
        page.get_by_test_id("tab-budget").click()
        page.get_by_test_id("profit-tax").select_option("0.1")
        page.get_by_test_id("tab-economy").click()
        game.step(50)
        expect(page.get_by_test_id("firm-trust")).to_contain_text("Firms trust you")


def check_specialties() -> None:
    """A city learns the trades of its firms, and can promote one."""
    with open_game(start="play-living") as game:
        page = game.page
        game.call("setSpeed", 0)
        page.get_by_test_id("tab-economy").click()
        expect(page.get_by_test_id("specialties")).to_contain_text("known for nothing yet")
        page.get_by_test_id("promoted-trade").select_option("3")
        expect(page.get_by_test_id("promoted-status")).to_contain_text("$300 a month")
        game.step(300)
        expect(page.get_by_test_id("specialties")).to_contain_text("First steps")
        save = game.save()
        assert save["specialties"]["promoted"] == "machinery"
        assert all(0 < it <= 1 for it in save["specialties"]["known"].values())
        game.load(save)
        expect(page.get_by_test_id("promoted-trade")).to_have_value("3")


def check_sectors() -> None:
    """Players read what each sector had, got and used, and what held it back."""
    with open_game(start="play-living") as game:
        page = game.page
        game.call("setSpeed", 0)
        page.get_by_test_id("tab-economy").click()
        sectors = page.get_by_test_id("sectors")
        expect(sectors).to_contain_text("every 5 months")
        game.step(1000)
        expect(sectors).to_contain_text("mostly held back by")
        sectors.locator("summary").first.click()
        expect(sectors).to_contain_text("worn out")
        books = game.save()["economyDomain"]["sectors"]["last"]
        assert sum(book["flows"]["worn"] for book in books.values()) > 0


def check_clusters() -> None:
    """Firms of one trade that are near each other help each other."""
    with open_game(start="play-living") as game:
        page = game.page
        game.call("setSpeed", 0)
        game.step(300)
        page.get_by_test_id("tab-economy").click()
        expect(page.get_by_test_id("clusters")).to_contain_text("more output")
        page.get_by_test_id("economy-overlay").select_option("clusters", force=True)
        expect(page.locator("#overlay-legend")).to_contain_text("Clusters: ")


def check_reputation() -> None:
    """Districts have names, and the map shows them."""
    with open_game(start="play-living") as game:
        page = game.page
        game.call("setSpeed", 0)
        game.step(110)
        page.get_by_test_id("tab-city").click()
        expect(page.get_by_test_id("reputation")).to_contain_text("District ")
        assert all(-1 <= it <= 1 for it in game.save()["reputations"].values())
        page.get_by_test_id("land-housing-overlay").select_option("names", force=True)
        expect(page.locator("#overlay-legend")).to_contain_text("What people say about districts")


def check_room_tax() -> None:
    """Players set what guests of hotels pay."""
    with open_game(start="play-living") as game:
        page = game.page
        game.call("setSpeed", 0)
        page.get_by_test_id("tab-budget").click()
        status = page.get_by_test_id("room-tax-status")
        expect(status).to_contain_text("Each guest pays $2 a week.")
        assert "hotels" not in game.save()
        page.get_by_test_id("room-tax").select_option("8")
        expect(status).to_contain_text("keeps 60% of those away")
        save = game.save()
        assert save["hotels"]["roomTax"] == 8
        game.load(save)
        expect(page.get_by_test_id("room-tax")).to_have_value("8")


def check_pensions() -> None:
    """A promise of pensions saves wages now, and claims grow."""
    with open_game(start="play-living") as game:
        page = game.page
        game.call("setSpeed", 0)
        page.get_by_test_id("tab-budget").click()
        status = page.get_by_test_id("pension-status")
        expect(status).to_contain_text("Staff earn no pensions.")
        assert "pensions" not in game.save()
        page.get_by_test_id("pensions").select_option("promised")
        page.get_by_test_id("pension-fund").select_option("all")
        game.step(60)
        expect(status).to_contain_text("which is 100% of it")
        save = game.save()
        assert save["pensions"]["owed"] > 0
        game.load(save)
        expect(page.get_by_test_id("pension-fund")).to_have_value("all")
        assert "Lenders count" not in status.inner_text()
        save["pensions"]["fund"] = 0
        game.load(save)
        expect(status).to_contain_text("of what is missing in the fund as debt")
        page.get_by_test_id("pensions").select_option("none")
        expect(page.locator("#notification")).to_contain_text("What they earned stays theirs")


def check_subsidies(game) -> None:
    """Players pay a part of the wages of firms."""
    page = game.page
    page.get_by_test_id("tab-budget").click()
    assert "subsidies" not in game.save()
    share = page.get_by_test_id("subsidy-share")
    trade = page.get_by_test_id("subsidy-trade")
    trade.select_option("shops")
    expect(page.locator("#notification")).to_contain_text("The city pays nothing to firms.")
    share.select_option("0.3")
    expect(page.locator("#notification")).to_contain_text("The city pays 30% of the wages of shops.")
    save = game.save()
    assert save["subsidies"] == {"share": 0.3, "trade": "shops", "owed": 0}
    game.load(save)
    expect(share).to_have_value("0.3")
    expect(trade).to_have_value("shops")
    trade.select_option("all")
    share.select_option("0")
    moving = page.get_by_test_id("moving-help")
    moving.select_option("half")
    expect(page.locator("#notification")).to_contain_text("The city pays half of a move")
    assert game.save()["subsidies"]["moving"] == "half"
    moving.select_option("none")
    assert "subsidies" not in game.save()
    page.get_by_test_id("tab-budget").click()


def check_water_charges(game) -> None:
    """Homes pay for their water, and the city gets the money each month."""
    page = game.page
    page.get_by_test_id("tab-budget").click()
    status = page.get_by_test_id("water-status")
    expect(status).to_contain_text("Water is free.")
    assert "waterCharges" not in game.save()
    price = page.get_by_test_id("water-price")
    price.select_option("0.25")
    expect(page.locator("#notification")).to_contain_text("Homes now pay $0.25")
    assert game.save()["waterCharges"]["price"] == 0.25
    game.step(100)
    save = game.save()
    assert save["economy"]["lastSettlement"]["waterRevenue"] > 0
    firms = page.get_by_test_id("water-share")
    expect(page.get_by_test_id("water-tariffs")).to_contain_text("Homes pay $")
    firms.select_option("2")
    expect(page.locator("#notification")).to_contain_text("Firms now pay twice the price")
    assert game.save()["waterCharges"]["firmShare"] == 2
    firms.select_option("1")
    assert "firmShare" not in game.save()["waterCharges"]
    expect(status).to_contain_text("Last settlement: $")
    fee = page.get_by_test_id("water-fee")
    fee.select_option("5")
    expect(page.locator("#notification")).to_contain_text("now pays $5 a month")
    assert game.save()["waterCharges"]["baseFee"] == 5
    expect(status).to_contain_text("do not like the base fee")
    game.load(save)
    expect(price).to_have_value("0.25")
    expect(fee).to_have_value("0")
    price.select_option("1")
    expect(status).to_contain_text("too expensive")
    price.select_option("0")
    expect(page.locator("#notification")).to_contain_text("Water is now free.")
    page.get_by_test_id("tab-budget").click()


def check_sewage_charges(game) -> None:
    """Homes pay for collected sewage, and the city gets the money each month."""
    page = game.page
    page.get_by_test_id("tab-budget").click()
    status = page.get_by_test_id("sewage-status")
    expect(status).to_contain_text("Sewage is free.")
    assert "sewageCharges" not in game.save()
    price = page.get_by_test_id("sewage-price")
    price.select_option("0.25")
    expect(page.locator("#notification")).to_contain_text("Homes now pay $0.25")
    assert game.save()["sewageCharges"]["price"] == 0.25
    game.step(100)
    save = game.save()
    assert save["economy"]["lastSettlement"]["sewageRevenue"] > 0
    firms = page.get_by_test_id("sewage-share")
    expect(page.get_by_test_id("sewage-tariffs")).to_contain_text("Homes pay $")
    firms.select_option("2")
    expect(page.locator("#notification")).to_contain_text("Firms now pay twice the price")
    assert game.save()["sewageCharges"]["firmShare"] == 2
    firms.select_option("1")
    assert "firmShare" not in game.save()["sewageCharges"]
    expect(status).to_contain_text("Last settlement: $")
    game.load(save)
    expect(price).to_have_value("0.25")
    price.select_option("1")
    expect(status).to_contain_text("too expensive")
    price.select_option("0")
    expect(page.locator("#notification")).to_contain_text("Sewage is now free.")
    page.get_by_test_id("tab-budget").click()


def check_breakdowns(game) -> None:
    """A broken power station can be repaired sooner, and then overhauled."""
    page = game.page
    notice = page.locator("#notification")
    inspector = page.locator("#inspector-content")
    before = game.save()
    station = next(it for it in before["utilities"]["facilities"] if it["type"] == "power")
    tick = before["clock"]["tick"]
    ready = tick - tick % 10 + 110
    broken = {"facilityId": station["id"], "condition": 40.0, "repairedTick": ready}
    game.load({**before, "utilityCondition": [broken]})
    game.call("inspect", station["x"], station["y"])
    expect(inspector).to_contain_text(f"Condition: 40.0%. Broken down. The crew is done at tick {ready}.")
    page.get_by_test_id("utility-rush").click()
    expect(notice).to_contain_text("Crew hired for $2,250.")
    expect(page.get_by_test_id("utility-rush")).to_have_count(0)
    game.step(30)
    game.call("inspect", station["x"], station["y"])
    page.get_by_test_id("utility-overhaul").click()
    expect(notice).to_contain_text("Overhauled for $")
    expect(inspector).to_contain_text("Condition: 100.0%. It is too sound to break down.")
    game.load(before)


def check_saves(game) -> None:
    page = game.page
    notice = page.locator("#notification")
    page.get_by_test_id("save").click()
    expect(notice).to_contain_text("City saved at tick")
    raw = page.evaluate("key => localStorage.getItem(key)", SAVE_KEY)
    save = json.loads(raw)
    assert save["saveFormat"] == 2
    assert save["savedWith"] == json.loads((ROOT / "package.json").read_text())["version"]

    game.use("bulldoze", (0, 12))
    game.step(150)
    changed = game.save()
    assert len(changed["roads"]["cells"]) == len(save["roads"]["cells"]) - 1
    assert changed["clock"]["tick"] == save["clock"]["tick"] + 150

    page.get_by_test_id("load").click()
    expect(notice).to_contain_text("City loaded at tick")
    assert game.call("save") == raw, "a loaded city must be the same as the saved one"

    unreadable = [
        (json.dumps({**save, "saveFormat": 3}), "saved by a newer version of Civic Foundry"),
        (raw[:5000], "This save cannot be opened"),
    ]
    for text, reason in unreadable:
        page.evaluate("([key, text]) => localStorage.setItem(key, text)", [SAVE_KEY, text])
        page.get_by_test_id("load").click()
        expect(notice).to_contain_text(reason)
        assert game.call("save") == raw, "a save that cannot be opened must leave the city alone"


def check_odd_keys(game) -> None:
    """Browsers send a `keydown` without a key when a player picks a suggested text."""
    game.page.evaluate(
        "() => document.querySelector('[data-transit-name]')"
        ".dispatchEvent(new Event('keydown', { bubbles: true }))",
    )
    tick = game.state()["tick"]
    game.step(1)
    assert game.state()["tick"] == tick + 1, "the game must go on"


def check_road_alerts(game) -> None:
    """Going to a home without a road must not change the tool or the selection."""
    page = game.page
    game.open_plain(40, 24, seed=6060, funds=2_000_000)
    game.use("road-collector", (0, 12), (39, 12))
    game.use("zone-residential", (4, 11), (14, 11))
    for tool, places in {"power": (20, 24), "water": (28, 32)}.items():
        for x in places:
            game.use(tool, (x, 13))
    while not any(it["status"] == "occupied" for it in game.save()["buildings"]["items"]):
        game.step(25)
        assert game.state()["tick"] < 3_000, "no home came"
    for x in (1, 38):
        game.use("bulldoze", (x, 12))
    page.get_by_test_id("tab-city").click()
    page.locator('[data-action="road-access-audit"]').click()
    page.get_by_test_id("tool-road-local").click()
    before = game.state()
    page.locator("[data-road-access-audit] button").first.click()
    after = game.state()
    for name in ("tool", "selected"):
        assert after[name] == before[name], (name, before[name], after[name])


def check_stop() -> None:
    """If the game itself fails, the player must read what to do."""
    with open_game(may_fail=True) as game:
        page = game.page
        expect(page.locator("#stopped")).to_have_count(0)
        page.evaluate("""() => {
          const event = new KeyboardEvent('keydown', { bubbles: true });
          Object.defineProperty(event, 'key', { get() { throw new Error('planned'); } });
          document.body.dispatchEvent(event);
        }""")
        expect(page.locator("#stopped")).to_be_visible()
        expect(page.locator("#stopped")).to_contain_text("Reload")
        expect(page.locator("#stopped")).to_have_count(1)


def main() -> None:
    with open_game() as game:
        check_starter(game)
        check_help(game)
        check_odd_keys(game)
        save = grow_town(game)
        check_businesses(game, save)
        check_parks(game)
        check_undo(game)
        check_undo_choices(game)
        check_preview(game)
        check_tolls(game)
        check_opinion(game)
        check_bonds(game)
        check_water_charges(game)
        check_sewage_charges(game)
        check_profit_tax(game)
        check_subsidies(game)
        check_rent_assistance(game)
        check_public_rent(game)
        check_rent_limit(game)
        check_minimum_wage(game)
        check_families(game)
        check_household_months(game)
        check_long_illness(game)
        check_justice(game)
        check_attendance(game)
        check_evictions(game)
        check_breakdowns(game)
        check_saves(game)
        check_road_alerts(game)
        check_roundabouts(game)
    check_elections()
    check_campaign()
    check_term_charter()
    check_referendum()
    for size in ((1600, 1000), (1024, 650)):
        check_council_bond_vote(*size)
    check_grants()
    check_petitions()
    check_protests()
    check_carbon()
    check_reversals()
    check_pensions()
    check_room_tax()
    check_reputation()
    check_specialties()
    check_appeals()
    for size in ((1600, 1000), (1024, 650)):
        check_appeal_continuance(*size)
    check_leaving()
    for size in ((1600, 1000), (1024, 650)):
        check_stress_relocation(*size)
    check_counselors()
    check_opening_hours()
    check_utility_board()
    check_social_tariff()
    check_neighbors()
    check_medicines()
    check_renewal_budget()
    check_reserve_fund()
    check_street_trees()
    check_family_doctors()
    check_internet()
    check_taxis()
    check_wages_and_names()
    check_offline()
    check_land_use()
    check_fire_aid()
    check_loan_guarantees()
    check_warnings_programs_and_radio()
    check_electric_cars()
    check_specialist_referrals()
    check_unmatched()
    check_community()
    check_step_free()
    check_service_reach()
    for size in ((1600, 1000), (1024, 650)):
        check_service_appeal_independence(*size)
    check_population_outlook()
    check_wells()
    check_park_lights()
    check_park_wear()
    check_stay_grants()
    check_recruiting()
    check_deadlines()
    check_crowds()
    check_advertising()
    check_laboratory()
    check_credit_history()
    check_culture()
    check_seasons()
    check_hearings()
    check_chronicle()
    check_clusters()
    check_sectors()
    check_keys()
    check_key_preferences()
    check_reading()
    check_inspector_reading()
    check_sounds()
    check_sound_captions()
    check_hotels()
    check_festivals()
    check_stadium()
    check_college()
    check_libraries()
    check_fleets_and_high_schools()
    check_cemetery()
    check_shelters()
    check_city_homes()
    check_scandal()
    check_inspections()
    for size in [(1600, 1000), (1024, 650)]:
        check_construction_openings(*size)
        check_detention(*size)
        check_action_history(*size)
        check_cluster_history(*size)
        check_history_weather(*size)
        check_history_fares_covenant(*size)
        check_history_patent(*size)
        check_history_chronicle(*size)
        with open_game(*size) as game:
            check_timed_metro_connection(game)
        check_road_appropriation(*size)
    check_heritage()
    check_rescue()
    check_newspapers()
    check_compensation()
    check_firm_moves()
    check_banks()
    check_wind_and_sun()
    check_heat_wave()
    check_drought()
    check_storms()
    check_floods()
    check_earthquakes()
    check_air()
    check_difficulty()
    check_new_city()
    check_slots()
    check_save_files()
    check_recording()
    check_flu()
    check_readings()
    check_closed_panels()
    check_news()
    check_search()
    check_muted_news()
    check_goals()
    check_policy_areas()
    check_mods()
    check_stop()
    print("RUST_PLAY_SMOKE_PASS", {"tick": save["clock"]["tick"]})


if __name__ == "__main__":
    main()
