"""Layers, parcels, housing figures, policies and building projects."""

from __future__ import annotations

import re

from playwright.sync_api import expect

from rust_corridor_relocation_smoke import check as check_corridor_relocation
from rust_corridor_soil_cross_smoke import check as check_corridor_soil_cross
from rust_crew_dispatch_smoke import check as check_crew_dispatch
from rust_game import open_game
from rust_subdivision_smoke import check_subdivision
from rust_utility_corridor_smoke import check as check_utility_corridor
from rust_soil_treatment_smoke import check as check_soil_treatment

LAYERS = [
    "traffic-overlay", "service-overlay", "transit-overlay",
    "economy-overlay", "land-housing-overlay", "urban-fabric-overlay",
]
FIGURES = [
    "Residential market", "Physical capacity", "Affordability", "High-pressure parcels",
    "Renter share", "Owner share", "Rental vacancy", "Ownership vacancy",
    "Average asking rent", "Average owner cost", "Moved this cycle", "Displaced this cycle",
    "Rehoused displaced", "Failed searches", "Lower-income affordable slack",
    "Homes on the market", "Empty but off market", "Lower income budget",
]
HOME = [
    "Housing occupancy", "Affordability", "Average rent burden", "Tenure mix",
    "Rental occupancy", "Ownership occupancy", "Asking rent", "Owner monthly cost",
    "Moved in this cycle", "Moved out this cycle", "Displaced this cycle",
    "Redevelopment pressure", "Redevelopment status",
]
PARCEL = [
    "Area", "Frontage", "District", "Allowed FAR", "Effective FAR", "Height", "Coverage", "Lineage",
]


def choose(page, layer: str, view: str) -> None:
    """Picks a view of a layer, which must turn off all others."""
    page.get_by_test_id(layer).select_option(view)
    for other in LAYERS:
        expect(page.get_by_test_id(other)).to_have_value(view if other == layer else "none")


def housed(save: dict) -> list[dict]:
    """The households with a home."""
    return [it for it in save["residents"]["households"] if "buildingId" in it]


def population(save: dict) -> int:
    return sum(len(it["people"]) for it in save["residents"]["households"])


def grow_homes(game) -> dict:
    game.open_plain(40, 24, seed=7070, funds=1_000_000)
    game.use("road-local", (2, 12), (21, 12))
    game.use("zone-residential", (4, 11), (8, 11))
    game.use("power", (5, 13))
    game.use("water", (8, 13))
    for _ in range(80):
        game.step(25)
        save = game.save()
        if housed(save):
            return save
    raise AssertionError("nobody moved in")


def check_layers(page) -> None:
    for layer in LAYERS:
        assert page.get_by_test_id(layer).is_visible(), layer
    assert page.get_by_test_id("land-housing-overlay-canvas").is_visible()
    legend = page.locator("#overlay-legend")
    for layer, view, text in [
        ("urban-fabric-overlay", "cadastre", "Cadastre"),
        ("traffic-overlay", "congestion", "Congestion"),
        ("economy-overlay", "firm-health", ""),
        ("land-housing-overlay", "affordability", "Housing affordability"),
        ("land-housing-overlay", "tenure", "Housing tenure"),
        ("land-housing-overlay", "approval", "Approval of the city"),
        ("land-housing-overlay", "poverty", "Poor households"),
        ("land-housing-overlay", "stress", "Households under stress"),
        ("land-housing-overlay", "jobs-nearby", "Jobs nearby"),
        ("economy-overlay", "people-nearby", "People nearby"),
        ("land-housing-overlay", "relocation-pressure", "Relocation pressure"),
    ]:
        choose(page, layer, view)
        expect(legend).to_contain_text(text)


def check_figures(game, save: dict) -> None:
    page = game.page
    page.get_by_test_id("tab-housing").click()
    panel = page.get_by_test_id("land-housing-panel")
    for text in FIGURES:
        expect(panel).to_contain_text(text)
    wealth = page.get_by_test_id("wealth-panel")
    expect(wealth).to_contain_text("a month after paying for the home")
    mobility = page.get_by_test_id("mobility-panel")
    for text in ["This year", "households rose", "What people find here"]:
        expect(mobility).to_contain_text(text)
    stress = page.get_by_test_id("stress-panel")
    expect(stress).to_contain_text("What weighs on people")
    for part in [wealth, mobility, stress]:
        squeezed = part.evaluate(
            """panel => [...panel.querySelectorAll(".economy-row")]
                .filter(row => row.firstElementChild.offsetWidth < row.offsetWidth / 2)
                .map(row => row.textContent)"""
        )
        assert not squeezed, squeezed
    home = housed(save)[0]["buildingId"]
    building = next(it for it in save["buildings"]["items"] if it["id"] == home)
    game.call("inspect", building["x"], building["y"])
    inspector = page.locator("#inspector-content")
    for text in HOME:
        expect(inspector).to_contain_text(text)
    page.get_by_test_id("tab-housing").click()

    choose(page, "urban-fabric-overlay", "zoning-envelope")
    game.click_cell(building["x"], building["y"])
    parcel = game.state()["parcel"]
    assert parcel in [it["id"] for it in save["urbanFabric"]["parcels"]], parcel
    expect(inspector).to_contain_text(f"Parcel {parcel}")
    for text in PARCEL:
        expect(inspector).to_contain_text(text)


def check_apartments(game) -> None:
    """Houses can get a zone for larger ones, and stay."""
    before = game.save()
    game.use("zone-apartments", (4, 11), (8, 11))
    after = game.save()
    assert after["buildings"]["items"] == before["buildings"]["items"]
    zones = {(it["x"], it["y"]): it for it in after["zoning"]["cells"]}
    assert all(zones[(x, 11)]["isDense"] for x in range(4, 9)), zones
    game.call("inspect", 5, 11)
    expect(game.page.locator("#inspector-content")).to_contain_text("R5")
    game.use("zone-residential", (4, 11), (8, 11))
    assert game.save()["zoning"] == before["zoning"]


def check_policy(game) -> None:
    page = game.page
    page.get_by_test_id("tab-housing").click()
    page.get_by_test_id("policy-density-bonus").select_option("1")
    for field, value in {
        "affordable-share": "20", "development-fee": "5", "permitting-incentive": "25",
        "redevelopment-floor": "95", "lower-income-relocation": "90",
    }.items():
        page.get_by_test_id(f"policy-{field}").fill(value)
    page.get_by_test_id("apply-development-policy").click()
    expect(page.locator("[data-policy-status]")).to_contain_text("Policy applied")
    assert game.save()["developmentPolicy"] == {
        "densityBonus": 1,
        "affordableHousingShare": 0.2,
        "developmentFeeRate": 0.05,
        "permittingCostReduction": 0.25,
        "redevelopmentAffordableFloor": 0.95,
        "lowerIncomeRelocationProtection": 0.9,
    }


def check_baseline(game) -> None:
    page = game.page
    pin = page.get_by_test_id("pin-housing-baseline")
    clear = page.get_by_test_id("clear-housing-baseline")
    comparison = page.get_by_test_id("housing-comparison")
    expect(clear).to_be_disabled()
    before = game.call("save")
    tick = game.state()["tick"]
    pin.focus()
    page.keyboard.press("Enter")
    expect(pin).to_have_text("Replace baseline")
    expect(comparison).to_contain_text(f"Baseline tick {tick}")
    expect(comparison).to_contain_text("Housing Relocation placements")
    assert game.call("save") == before, "a baseline must not become part of the save"
    game.step(10)
    expect(comparison).to_contain_text(f"Baseline tick {tick} → Current tick {tick + 10}")
    expect(pin).to_be_focused()
    pin.press("Enter")
    expect(comparison).to_contain_text(f"Baseline tick {tick + 10} → Current tick {tick + 10}")
    clear.press("Enter")
    expect(comparison).to_be_empty()
    expect(pin).to_be_focused()
    pin.press("Enter")

    before = game.call("save")
    page.get_by_test_id("save").click()
    expect(page.locator("#notification")).to_contain_text("City saved")
    page.get_by_test_id("load").click()
    expect(page.get_by_test_id("housing-comparison-status")).to_contain_text(
        "Baseline cleared after loading a city",
    )
    assert game.call("save") == before
    expect(comparison).to_be_empty()
    expect(clear).to_be_disabled()


def check_eviction(game) -> None:
    save = game.save()
    home = housed(save)[0]["buildingId"]
    building = next(it for it in save["buildings"]["items"] if it["id"] == home)
    game.use("bulldoze", (building["x"], building["y"]))
    after = game.save()
    assert population(after) == population(save), "people stay in the city"
    left = {it["buildingId"] for it in housed(after)}
    assert home not in left, left


def check_projects(game) -> None:
    page = game.page
    page.set_viewport_size({"width": 1024, "height": 650})
    game.open_plain(68, 30, seed=77, funds=8_000_000)
    game.use("road-arterial", (0, 12), (67, 12))
    for x in range(4, 65, 6):
        game.use("water" if x % 4 == 0 else "power", (x, 13))
        game.use("landfill", (x + 1, 13))
    for x in range(3, 65):
        kind = "residential" if x % 4 != 1 else "industrial" if x % 8 == 1 else "commercial"
        game.use(f"zone-{kind}", (x, 11))

    def projects() -> list[dict]:
        return [it for it in game.save()["buildings"]["items"] if it["status"] == "construction"]

    while not projects():
        assert game.state()["tick"] < 2000, "nothing is being built"
        game.step(10)
    if not page.get_by_test_id("real-estate-finance-panel").is_visible():
        page.get_by_test_id("tab-housing").click()
    ownership = page.get_by_test_id("institutional-holdings")
    expect(ownership).to_contain_text("Institutional land footprint")
    expect(ownership).to_contain_text("Title coverage")
    calendar = page.get_by_test_id("construction-calendar")
    listed = calendar.get_by_test_id("construction-calendar-project")
    # The panel lists only some of the projects.
    place = re.search(r"\((\d+), (\d+)\)", listed.first.text_content() or "")
    assert place, listed.first.text_content()
    x, y = int(place[1]), int(place[2])
    done = next(it["completionTick"] for it in projects() if (it["x"], it["y"]) == (x, y))
    target = listed.filter(has_text=f"({x}, {y})")
    expect(target).to_contain_text(f"Occupancy ETA tick {done}")
    expect(target).to_contain_text("Lender schedule tick")
    expect(target).to_contain_text("Equity release tick")
    assert calendar.evaluate("it => it.scrollWidth <= it.clientWidth + 1")

    game.call("inspect", x, y)
    auction = page.get_by_test_id("development-auction")
    auction.get_by_text("Developer competition", exact=True).click()
    for text in ("Last auction: tick", "Tentative winner:", "Admission: cleared", "Live commitment:"):
        expect(auction).to_contain_text(text)

    fit = page.get_by_test_id("candidate-crew-fit")
    fit.locator("summary").press("Enter")
    expect(fit).to_contain_text("Tentative winner needs")
    expect(fit).to_contain_text("The winning project was admitted")
    expect(fit).not_to_contain_text("Earliest crew fit")

    def status() -> str:
        items = game.save()["buildings"]["items"]
        return next(it["status"] for it in items if (it["x"], it["y"]) == (x, y))

    game.step(done - 1 - game.state()["tick"])
    assert status() == "construction"
    page.get_by_test_id("save").click()
    expect(page.locator("#notification")).to_contain_text("City saved")
    page.get_by_test_id("load").click()
    expect(page.locator("#notification")).to_contain_text("City loaded")
    assert game.state()["tick"] == done - 1
    expect(target).to_contain_text(f"Occupancy ETA tick {done}")
    game.step(1)
    assert status() == "occupied"
    # The panel follows the city every ten ticks.
    game.step(10)
    expect(target).to_contain_text(f"Construction finished tick {done}")


def main() -> None:
    with open_game() as game:
        check_layers(game.page)
        save = grow_homes(game)
        check_figures(game, save)
        check_apartments(game)
        check_policy(game)
        check_baseline(game)
        check_eviction(game)
        check_projects(game)
        check_subdivision(game)
    for size in [(1600, 1000), (1024, 650)]:
        check_crew_dispatch(*size)
        check_utility_corridor(*size)
        check_corridor_relocation(*size)
        check_soil_treatment(*size)
        check_corridor_soil_cross(*size)
    print("RUST_HOUSING_SMOKE_PASS", {"tick": save["clock"]["tick"]})


if __name__ == "__main__":
    main()
