"""The built City UI validates, starts and saves a local terrain import."""
from __future__ import annotations

import json
import os
from pathlib import Path

from playwright.sync_api import expect, sync_playwright

from env01_seasonal_heat_smoke import ORIGIN, serve_build


def main() -> None:
    errors: list[str] = []
    with sync_playwright() as playwright:
        browser = playwright.chromium.launch(
            executable_path=os.getenv("CIVIC_FOUNDRY_CHROMIUM"),
            args=["--no-sandbox", "--disable-dev-shm-usage"],
        )
        for width, height in [(1600, 1000), (1024, 650)]:
            page = browser.new_page(viewport={"width": width, "height": height}, accept_downloads=True)
            page.on("pageerror", lambda error: errors.append(str(error)))
            page.route(ORIGIN + "/**", serve_build)
            page.goto(f"{ORIGIN}/index.html", wait_until="domcontentloaded")
            page.get_by_test_id("start-city").click()
            page.wait_for_function("() => !!window.__civicApp")
            expected = page.evaluate("""() => {
                const core=window.__civicApp.core; core.clock.setSpeed(0);
                core.treasury.credit(12, "Known old fixture");
                return [core.terrain.width, core.terrain.height, core.treasury.balance];
            }""")
            page.get_by_test_id("save").click()
            expect(page.locator("#notification")).to_contain_text("City saved")
            page.get_by_test_id("tab-city").click()
            page.get_by_text("Start from a local terrain raster", exact=True).click()
            start = page.get_by_role("button", name="Start imported city")
            upload = page.get_by_label("Terrain raster JSON")
            status = page.locator("[data-terrain-import-status]")
            with page.expect_download() as download:
                page.get_by_role("button", name="Download example terrain").click()
            sample = json.loads(Path(download.value.path()).read_text())
            def set_file(name, value):
                upload.set_input_files({"name": name, "mimeType": "application/json", "buffer": json.dumps(value).encode()})
            set_file("valid.json", sample)
            expect(start).to_be_enabled()
            expect(status).to_contain_text("8 × 8 cells at 30 m per cell")
            set_file("bad.json", {"format": "not-a-raster"})
            expect(status).to_contain_text("Unsupported terrain raster format")
            expect(start).to_be_disabled()
            assert page.evaluate("() => window.__civicApp.core.terrain.width") == expected[0]
            # A slow earlier file may not replace a newer invalid selection.
            page.evaluate("""() => {
                const original=File.prototype.text;
                File.prototype.text=function () {
                  return this.name !== "slow.json" ? original.call(this) :
                    new Promise(resolve => setTimeout(() => resolve(original.call(this)), 250));
                };
            }""")
            set_file("slow.json", sample)
            set_file("new-invalid.json", {"format": "not-a-raster"})
            expect(status).to_contain_text("Unsupported terrain raster format")
            page.wait_for_timeout(300)
            expect(start).to_be_disabled()
            set_file("example.json", sample)
            expect(start).to_be_enabled()
            start.focus()
            page.keyboard.press("Enter")
            expect(status).to_contain_text("Your previous save was not replaced")
            assert page.evaluate("""() => {
              const c=window.__civicApp.core;
              return [c.terrain.width,c.terrain.height,c.terrain.isBuildable(0,0),
                c.world.terrain.getPhysical(0,0).elevationMeters,c.world.terrain.getPhysical(7,7).surfaceWater];
            }""") == [8, 8, True, -3, "coast"]
            page.get_by_test_id("load").click()
            expect(page.locator("#notification")).to_contain_text("City loaded")
            assert page.evaluate("""() => {
                const c=window.__civicApp.core;
                return [c.terrain.width,c.terrain.height,c.treasury.balance];
            }""") == expected
            section = page.get_by_text("Start from a local terrain raster", exact=True)
            if not section.is_visible():
                page.get_by_test_id("tab-city").click()
            if not upload.is_visible():
                section.click()
            v2 = {**sample, "format": "civic-foundry-terrain-v2", "targetWidth": 16, "targetHeight": 16}
            set_file("invalid-grid.json", {**v2, "targetHeight": 15})
            expect(status).to_contain_text("source aspect ratio")
            expect(start).to_be_disabled()
            set_file("expanded.json", v2)
            expect(status).to_contain_text("16 × 16 cells at 15 m per cell")
            expect(start).to_be_enabled()
            start.click()
            expect(status).to_contain_text("Your previous save was not replaced")
            assert page.evaluate("""() => {
              const c=window.__civicApp.core;
              return [c.terrain.width, c.terrain.height,
                c.world.terrain.getPhysical(0,0).elevationMeters,
                c.world.terrain.getPhysical(15,15).surfaceWater];
            }""") == [16, 16, -3, "coast"]
            page.get_by_test_id("load").click()
            expect(page.locator("#notification")).to_contain_text("City loaded")
            assert page.evaluate("""() => {
              const c=window.__civicApp.core;
              return [c.terrain.width,c.terrain.height,c.treasury.balance];
            }""") == expected
            print("WLD03_TERRAIN_RASTER_SMOKE_PASS", width, height)
            page.close()
        browser.close()
    assert not errors, errors


if __name__ == "__main__":
    main()
