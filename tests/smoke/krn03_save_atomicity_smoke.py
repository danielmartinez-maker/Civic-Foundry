"""KRN-03: reject corrupt stored cities without replacing the running city."""
from __future__ import annotations

import mimetypes
import os
from pathlib import Path
from urllib.parse import unquote, urlsplit

from playwright.sync_api import expect, sync_playwright

DIST = (Path(__file__).resolve().parents[2] / "dist").resolve()
ORIGIN = "http://civic.test"
SLOT = "civic-foundry-save-v7"


def serve_asset(route):
    url = urlsplit(route.request.url)
    if f"{url.scheme}://{url.netloc}" != ORIGIN:
        route.abort()
        return
    path = (DIST / (unquote(url.path).lstrip("/") or "index.html")).resolve()
    if DIST not in path.parents or not path.is_file():
        route.fulfill(status=404)
        return
    route.fulfill(path=path, content_type=mimetypes.guess_type(path.name)[0] or "application/octet-stream")


def main() -> None:
    if not (DIST / "src/main.js").exists():
        raise RuntimeError("Run npm run build:typescript first")
    executable = os.environ.get("CIVIC_FOUNDRY_CHROMIUM")
    with sync_playwright() as playwright:
        browser = playwright.chromium.launch(
            headless=True,
            executable_path=executable,
            args=["--no-sandbox", "--disable-dev-shm-usage"],
        )
        try:
            page = browser.new_page(viewport={"width": 1366, "height": 900})
            errors = []
            page.on("pageerror", lambda error: errors.append(str(error)))
            page.route("**/*", serve_asset)
            page.goto(ORIGIN)
            page.get_by_test_id("start-city").click()
            page.wait_for_function("() => !!window.__civicApp")
            page.evaluate(
                """async ({origin, slot}) => {
                    const app = window.__civicApp;
                    const { SimulationCore } = await import(origin+'/src/simulation/core/SimulationCore.js');
                    const { TerrainGrid } = await import(origin+'/src/world/terrain/TerrainGrid.js');
                    const { hydrateCore, serializeCore, serializeLegacyCore } = await import(origin+'/src/save/save.js');
                    const terrain = new TerrainGrid(10, 8, Array.from({length:80}, () => ({
                      elevation:.5, water:false, buildable:true, biome:'grass',
                    })));
                    app.core = new SimulationCore({ terrain, seed: 109, startingFunds: 500000 });
                    app.core.buildRoad([{x:2,y:3},{x:3,y:3}], 'local');
                    if (!app.core.placeUtility('water', 3, 4).ok) throw Error('Fixture water placement failed');
                    app.core.step(3);
                    app.core.clock.setSpeed(0);
                    const live = app.core;
                    const valid = JSON.stringify(serializeCore(live));
                    const control = hydrateCore(JSON.parse(valid));
                    const corrupt = JSON.parse(valid);
                    const records = corrupt.wastewater.facilities;
                    if (records.length !== 1) throw Error('Missing fixture wastewater record');
                    records.push({ ...records[0], facilityId: 'utility:corrupt' });
                    const bad = {
                      syntax: '{',
                      late: JSON.stringify(corrupt),
                      newer: JSON.stringify({ ...JSON.parse(valid), saveFormat: 2 }),
                    };
                    const old = JSON.stringify(serializeLegacyCore(live));
                    window.__krn03 = {
                      live, valid, control, bad, old, slot,
                      snapshot: core => JSON.stringify(serializeCore(core)),
                    };
                }""",
                {"origin": ORIGIN, "slot": SLOT},
            )

            notice = page.locator('#notification[role="status"]')
            for kind, reason in (
                ("syntax", None),
                ("late", "unknown water facility"),
                ("newer", "This city was saved by a newer version of Civic Foundry."),
            ):
                page.evaluate(
                    """kind => {
                        const t = window.__krn03;
                        localStorage.setItem(t.slot, t.bad[kind]);
                    }""",
                    kind,
                )
                page.get_by_test_id("load").click()
                expect(notice).to_have_attribute("data-kind", "error")
                if reason:
                    expect(notice).to_contain_text(reason)
                state = page.evaluate(
                    """kind => {
                        const t = window.__krn03, core = window.__civicApp.core;
                        return {
                          sameCore: core === t.live,
                          sameSnapshot: t.snapshot(core) === t.valid,
                          sameStoredPayload: localStorage.getItem(t.slot) === t.bad[kind]
                        };
                    }""",
                    kind,
                )
                assert all(state.values()), (kind, state)

            assert page.evaluate(
                """() => {
                    const t = window.__krn03, live = window.__civicApp.core;
                    const road = [{x:4,y:3}];
                    if (!live.buildRoad(road, 'local').ok || !t.control.buildRoad(road, 'local').ok) return false;
                    live.step(5);
                    t.control.step(5);
                    return t.snapshot(live) === t.snapshot(t.control) && t.snapshot(live) !== t.valid;
                }"""
            ), "Rejected load changed subsequent authoritative simulation"

            page.evaluate("() => { const t = window.__krn03; localStorage.setItem(t.slot, t.valid); }")
            page.get_by_test_id("load").click()
            expect(notice).to_have_attribute("data-kind", "ok")
            expect(notice).to_contain_text("City loaded")
            assert page.evaluate(
                """() => {
                    const t = window.__krn03, core = window.__civicApp.core;
                    return core !== t.live && t.snapshot(core) === t.valid;
                }"""
            ), "A valid city could not be loaded after rejection"

            page.evaluate("() => { const t = window.__krn03; t.live = window.__civicApp.core; localStorage.setItem(t.slot, t.old); }")
            page.get_by_test_id("load").click()
            page.wait_for_function("() => window.__civicApp.core !== window.__krn03.live")
            expect(notice).to_contain_text("City loaded at tick 3.")
            page.get_by_test_id("save").click()
            expect(notice).to_contain_text("City saved at tick 3.")
            assert page.evaluate(
                """async ({origin}) => {
                    const { decodeBrowserCitySave } = await import(origin+'/src/app/GameApp.js');
                    const t = window.__krn03;
                    const stored = localStorage.getItem('civic-foundry-save-compressed') ?? localStorage.getItem(t.slot);
                    return JSON.parse(t.old).saveVersion === 34 && await decodeBrowserCitySave(stored) === t.valid;
                }""",
                {"origin": ORIGIN},
            ), "A V34 city was not saved again as format 1"
            assert not errors, errors
        finally:
            browser.close()

    print("KRN-03 smoke passed: early/late rejection, atomic continuation, newer format refusal, valid and V34 recovery")


if __name__ == "__main__":
    main()
