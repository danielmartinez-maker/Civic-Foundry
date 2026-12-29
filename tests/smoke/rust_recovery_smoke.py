"""Recover another browser save only on explicit request, without rewriting slots."""
from __future__ import annotations

import base64
import gzip
import json
import time

from playwright.sync_api import expect

from rust_game import open_game
from save_regressions import check as check_save_regressions, check_boot_failure

PACKED = "civic-foundry-save-compressed"
PLAIN = "civic-foundry-save-v7"
OLD = "civic-foundry-save-v6"


def check(game) -> None:
    page = game.page
    notice = page.locator("#notification")
    recover = page.locator('[data-do="recover-saved"]')

    def put(values: dict[str, str]) -> None:
        page.evaluate(
            """values => {
              for (const [key, value] of Object.entries(values))
                localStorage.setItem(key, value);
            }""",
            values,
        )

    def stored() -> dict[str, str]:
        return page.evaluate(
            "keys => Object.fromEntries(keys.map(key => [key, localStorage.getItem(key)]))",
            [PACKED, PLAIN, OLD],
        )

    def open_menu() -> None:
        page.locator('[data-do="menu"]').click()

    # A small actual city leaves room for several real raw browser slots
    # under Chromium's localStorage quota. This is a recovery test, not a capacity test.
    game.open_plain(24, 24, seed=96459, funds=500_000)
    game.call("setSpeed", 0)
    game.step(7)
    previous = game.call("save")
    earlier_tick = game.state()["tick"]
    game.step(11)
    live = game.call("save")

    # An older plain copy remains after compressed storage takes priority.
    put({PACKED: "civic-gzip:!!invalid", PLAIN: previous, OLD: "broken old copy"})
    before = stored()
    open_menu()
    expect(recover).to_be_hidden()
    page.locator('[data-do="play"]').click()
    page.get_by_test_id("load").click()
    expect(notice).to_contain_text("Recover another stored copy")
    assert game.call("save") == live
    assert stored() == before
    open_menu()
    expect(recover).to_be_visible()
    start = time.perf_counter()
    recover.click()
    expect(notice).to_contain_text(f"Recovered another stored copy at tick {earlier_tick}")
    print(f"Explicit browser recovery: {(time.perf_counter() - start)*1000:.1f} ms")
    assert game.call("save") == previous
    assert stored() == before
    open_menu()
    expect(recover).to_be_hidden()
    page.locator('[data-do="play"]').click()

    # A future-version save must not silently load an older version.
    game.step(3)
    live = game.call("save")
    future = json.dumps({**json.loads(previous), "saveFormat": 3})
    packed_future = "civic-gzip:" + base64.b64encode(
        gzip.compress(future.encode())
    ).decode()
    put({PACKED: packed_future, PLAIN: "bad JSON", OLD: previous})
    before = stored()
    page.get_by_test_id("load").click()
    expect(notice).to_contain_text("saved by a newer version")
    assert game.call("save") == live
    assert stored() == before
    open_menu()
    expect(recover).to_be_visible()
    recover.click()
    expect(notice).to_contain_text(f"Recovered another stored copy at tick {earlier_tick}")
    assert game.call("save") == previous
    assert stored() == before

    # All candidates invalid, current city and raw data stay intact.
    put({PACKED: "broken packed", PLAIN: "broken plain", OLD: "broken old"})
    before = stored()
    page.get_by_test_id("load").click()
    expect(notice).to_contain_text("Recover another stored copy")
    live = game.call("save")
    open_menu()
    recover.click()
    expect(notice).to_contain_text("No other stored copy could be opened")
    assert game.call("save") == live
    assert stored() == before

    # A second Load supersedes recovery even when browser decompression finishes later.
    game.step(2)
    live = game.call("save")
    packed_previous = "civic-gzip:" + base64.b64encode(
        gzip.compress(previous.encode())
    ).decode()
    put({PACKED: "bad primary", PLAIN: packed_previous, OLD: "bad old"})
    before = stored()
    page.get_by_test_id("load").click()
    expect(notice).to_contain_text("Recover another stored copy")
    # Gate the first recovery decompression to make the race deterministic.
    page.evaluate("""() => {
      window.originalDecompressor = DecompressionStream;
      window.DecompressionStream = class {
        constructor(format) {
          const decoder = new window.originalDecompressor(format);
          const wait = new Promise(resolve => {window.releaseRecovery = resolve;});
          const delayed = new TransformStream({
            async transform(chunk, controller) { await wait; controller.enqueue(chunk); }
          });
          this.writable = delayed.writable;
          this.readable = delayed.readable.pipeThrough(decoder);
        }
      }
    }""")
    open_menu()
    recover.click()
    page.wait_for_function("typeof window.releaseRecovery === 'function'")
    assert game.call("save") == live
    page.get_by_test_id("load").click()
    expect(notice).to_contain_text("Recover another stored copy")
    page.evaluate("() => { window.releaseRecovery(); window.DecompressionStream = window.originalDecompressor; }")
    page.wait_for_timeout(250)
    assert game.call("save") == live
    assert stored() == before

    # A valid primary save never advertises recovery or reads any alternate.
    put({PACKED: previous, PLAIN: "broken plain", OLD: "broken old"})
    before = stored()
    page.get_by_test_id("load").click()
    expect(notice).to_contain_text("City loaded at tick")
    assert game.call("save") == previous
    assert stored() == before
    open_menu()
    expect(recover).to_be_hidden()
    page.locator('[data-do="play"]').click()

    # Failure without another raw slot must not advertise unavailable recovery.
    page.evaluate("keys => keys.forEach(key => localStorage.removeItem(key))", [PACKED, OLD])
    put({PLAIN: "broken only copy"})
    before = stored()
    live = game.call("save")
    page.get_by_test_id("load").click()
    expect(notice).to_contain_text("This save cannot be opened")
    expect(notice).not_to_contain_text("Recover another stored copy")
    assert game.call("save") == live
    assert stored() == before
    open_menu()
    expect(recover).to_be_hidden()
    page.locator('[data-do="play"]').click()


def main() -> None:
    for width, height in [(1600, 1000), (1024, 650)]:
        with open_game(width=width, height=height) as game:
            check(game)
        print(f"PRF-05 recovery passed {width}x{height}")


if __name__ == "__main__":
    main()
    with open_game(width=1100, height=700) as game:
        check_save_regressions(game)
    print("Save and UI regressions passed")
    check_boot_failure()
    print("Startup recovery regressions passed")
