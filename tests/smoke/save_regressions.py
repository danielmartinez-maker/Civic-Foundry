"""Regressions for the save chooser, asynchronous loads, autosaves and keyboard confirmation."""

import os
import base64
import gzip

from playwright.sync_api import expect, sync_playwright
from rust_game import CARD_ORIGIN, serve


def check(game) -> None:
    page = game.page
    notice = page.locator("#notification")

    def plain(width: int) -> None:
        # No live simulation ticks; check storage independently of rendering.
        game.call("openPlain", width, 12, 71, 100_000)

    def menu() -> None:
        page.locator('[data-do="menu"]').click()

    def width() -> int:
        return game.state()["width"]

    def save() -> None:
        page.get_by_test_id("save").click()
        expect(notice).to_contain_text("City saved at tick")

    def frames() -> None:
        page.evaluate("() => new Promise(done => requestAnimationFrame(() => requestAnimationFrame(() => requestAnimationFrame(done))))")

    # A shortcut in an unopened session cannot overwrite the player's city.
    plain(16)
    save()
    page.reload()
    page.wait_for_function("!!window.__civicApp")
    page.keyboard.press("Control+s")
    page.locator('[data-do="load-saved"]').click()
    expect(notice).to_contain_text("City loaded at tick")
    assert width() == 16, "startup shortcut replaced the saved city"

    # The shortcut is also inert while the initial choice is still loading.
    packed = "civic-gzip:" + base64.b64encode(gzip.compress(game.call("save").encode())).decode()
    page.evaluate("s => localStorage.setItem('civic-foundry-save-compressed', s)", packed)
    page.reload()
    page.wait_for_function("!!window.__civicApp")
    page.evaluate("""() => {
      const real = window.DecompressionStream;
      window.DecompressionStream = class {
        constructor(format) {
          const decoder = new real(format);
          const wait = new Promise(resolve => window.releaseStartup = resolve);
          const delay = new TransformStream({
            async transform(chunk, controller) { await wait; controller.enqueue(chunk); },
          });
          this.writable = delay.writable;
          this.readable = delay.readable.pipeThrough(decoder);
          window.DecompressionStream = real;
        }
      }
    }""")
    page.locator('[data-do="load-saved"]').click()
    page.wait_for_function("!!window.releaseStartup")
    page.keyboard.press("Control+s")
    assert page.evaluate("localStorage.getItem('civic-foundry-save-compressed')") == packed
    page.evaluate("window.releaseStartup()")
    page.wait_for_function("JSON.parse(__civicApp.state()).width === 16")

    # Both late file and late named-slot completions must lose to a newer quickload.
    plain(16)
    earlier = game.call("save")
    menu()
    page.get_by_test_id("slots").click()
    slot = lambda deed: page.locator(f'[data-slot="1"][data-slot-do="{deed}"]')
    slot("save").click()
    expect(slot("empty")).to_be_visible()
    page.keyboard.press("Escape")
    plain(24)
    save()
    plain(20)
    menu()
    page.evaluate("""() => {
      const real = File.prototype.arrayBuffer;
      File.prototype.arrayBuffer = async function () {
        await new Promise(resolve => window.releaseFile = resolve);
        const bytes = await real.call(this);
        window.fileFinished = true;
        File.prototype.arrayBuffer = real;
        return bytes;
      };
    }""")
    page.locator("#city-file").set_input_files({
        "name": "old.json", "mimeType": "application/json", "buffer": earlier.encode(),
    })
    page.wait_for_function("!!window.releaseFile")
    page.keyboard.press("Escape")
    page.get_by_test_id("load").click()
    page.wait_for_function("JSON.parse(__civicApp.state()).width === 24")
    page.evaluate("window.releaseFile()")
    page.wait_for_function("window.fileFinished")
    frames()
    assert width() == 24, "late file won over the newer load"

    # The passed file must actually finish and leave the slot controls usable.
    menu()
    if not slot("load").is_visible():
        page.get_by_test_id("slots").click()
    page.evaluate("""() => {
      const real = window.DecompressionStream;
      window.DecompressionStream = class {
        constructor(format) {
          const decoder = new real(format);
          const wait = new Promise(resolve => window.releaseSlot = resolve);
          const delay = new TransformStream({
            async transform(chunk, controller) { await wait; controller.enqueue(chunk); },
            flush() { window.slotFinished = true; window.DecompressionStream = real; }
          });
          this.writable = delay.writable;
          this.readable = delay.readable.pipeThrough(decoder);
        }
      }
    }""")
    slot("load").click()
    page.wait_for_function("!!window.releaseSlot")
    page.keyboard.press("Escape")
    page.get_by_test_id("load").click()
    expect(notice).to_contain_text("City loaded")
    page.evaluate("window.releaseSlot()")
    page.wait_for_function("window.slotFinished")
    frames()
    assert width() == 24, "late named slot won over the newer load"

    # A list that arrives late leaves the focus on the same button.
    menu()
    if not slot("empty").is_visible():
        page.get_by_test_id("slots").click()
    page.keyboard.press("Escape")
    page.evaluate("""() => {
      const real = IDBDatabase.prototype.close;
      IDBDatabase.prototype.close = function () {
        IDBDatabase.prototype.close = real;
        window.slotsListed = true;
        return real.call(this);
      };
      document.querySelector('[data-do="menu"]').click();
      document.querySelector('[data-slot="1"][data-slot-do="empty"]').focus();
    }""")
    expect(slot("empty")).to_be_focused()
    page.wait_for_function("window.slotsListed")
    frames()
    expect(slot("empty")).to_be_focused()
    page.keyboard.press("Escape")

    # A held key is one decision, never both confirmation steps.
    menu()
    if not slot("empty").is_visible():
        page.get_by_test_id("slots").click()
    slot("empty").focus()
    page.keyboard.down("Enter")
    expect(slot("remove")).to_be_visible()
    page.keyboard.down("Enter")
    page.keyboard.up("Enter")
    frames()
    expect(slot("keep")).to_be_focused()
    slot("keep").click()
    expect(slot("load")).to_be_visible()
    # An independently confirmed pointer deletion still works.
    slot("empty").click()
    slot("remove").click()
    expect(slot("load")).to_be_hidden()
    page.keyboard.press("Escape")

    # Force a transient failure once; then let normal IndexedDB writes resume.
    plain(16)
    page.evaluate("""() => {
      window.attempts = 0;
      window.writes = [];
      const real = IDBObjectStore.prototype.put;
      IDBObjectStore.prototype.put = function (value, key) {
        if (this.name === "cities" && key === "autosave" && ++window.attempts === 1)
          throw new DOMException("test temporary failure", "QuotaExceededError");
        if (this.name === "abouts" && key === "autosave")
          this.transaction.addEventListener("complete", () => window.writes.push(value));
        return real.call(this, value, key);
      };
    }""")
    game.call("step", 11)
    game.call("hurryAutosave")
    expect(notice).to_contain_text("could not keep an autosave")
    game.call("hurryAutosave")
    frames()
    page.wait_for_function("window.writes.length === 1")
    assert page.evaluate("window.attempts") == 2, "autosave was not retried"

    # A refused keyboard edit does not mark the untouched city dirty.
    plain(20)
    before = game.call("save")
    page.locator("#world").focus()
    page.keyboard.press("b")
    page.keyboard.press("Shift+ArrowRight")
    page.keyboard.press("Enter")
    expect(notice).to_contain_text("nothing to bulldoze")
    assert game.call("save") == before
    game.call("hurryAutosave")
    frames()
    assert page.evaluate("window.attempts") == 2, "refused edit started an autosave"
    game.call("step", 1)
    game.call("hurryAutosave")
    page.wait_for_function("window.writes.length === 2")
    assert page.evaluate("window.attempts") == 3, "actual progress did not autosave"

    # The selector's label survives every refresh of its option list.
    page.get_by_test_id("tab-transit").click()
    expect(page.get_by_test_id("transit-vehicle")).to_have_accessible_name("Vehicle")


def check_boot_failure() -> None:
    # Navigation itself succeeds even when script/WASM initialization fails.
    with sync_playwright() as playwright:
        browser = playwright.chromium.launch(
            executable_path=os.environ.get("CIVIC_FOUNDRY_CHROMIUM"),
            args=["--no-sandbox", "--disable-dev-shm-usage"],
        )
        for missing in ("prism_web.js", "prism_web_bg.wasm"):
            page = browser.new_page()
            page.route(CARD_ORIGIN + "/**", serve)
            page.route("**/" + missing, lambda route: route.fulfill(status=404, body="not found"))
            response = page.goto(CARD_ORIGIN)
            assert response.status == 200
            expect(page.get_by_role("alert")).to_contain_text("could not start")
            retry = page.get_by_role("button", name="Retry")
            expect(retry).to_be_visible()
            # Restore the missing asset and retry in-place without clearing storage.
            page.evaluate("localStorage.setItem('test-existing-save', 'preserved')")
            page.unroute("**/" + missing)
            retry.click()
            page.wait_for_function("!!window.__civicApp")
            assert page.evaluate("localStorage.getItem('test-existing-save')") == "preserved"
            page.close()
        browser.close()
