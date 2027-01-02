"""Drive the actual map with a controlled standard Gamepad API device.

The browser API is supplied by a deterministic test device, not physical hardware.
"""
from playwright.sync_api import expect
from rust_game import open_game


def device(page):
    page.add_init_script("""(() => {
      window.pad = {present: true, mapping: "standard", held: [], polls: 0};
      Object.defineProperty(navigator, "getGamepads", {value: () => {
        pad.polls++;
        return pad.present ? [{index: 0, id: "controlled", connected: true,
          mapping: pad.mapping, buttons: Array.from({length: 17}, (_, i) =>
            ({pressed: pad.held.includes(i), value: pad.held.includes(i) ? 1 : 0}))}] : [];
      }});
    })()""")


def check(width, height):
    with open_game(width, height, start=None, prepare=device) as game:
        page = game.page
        choice = page.locator("#gamepad-navigation")
        expect(choice).to_have_value("off")
        page.locator('[data-do="play"]').click()
        game.open_plain(24, 16, seed=43, funds=250_000)
        game.call("setSpeed", 0)
        page.locator("#world").focus()
        before = game.save()
        page.evaluate("pad.held = [15]")
        page.wait_for_timeout(200)
        assert page.evaluate("pad.polls") == 0
        assert game.state()["marked"] is None
        page.locator('[data-do="menu"]').click()
        choice.select_option("on")
        page.locator('[data-do="play"]').click()
        page.locator("#world").focus()

        def press(key):
            page.evaluate("(key) => pad.held = [key]", key)

        def neutral():
            polls = page.evaluate("pad.held = []; pad.polls")
            page.wait_for_function("(p) => pad.polls > p", arg=polls)

        def wait_for_mark(value):
            page.wait_for_function("(v) => JSON.stringify(JSON.parse(__civicApp.state()).marked) === JSON.stringify(v)", arg=value)

        # A held input during activation cannot apply until it has gone neutral.
        page.wait_for_timeout(200)
        assert game.state()["marked"] is None
        neutral()
        game.call("inspect", 5, 5)
        game.call("lookAt", 5, 5)
        game.settle()
        page.get_by_test_id("tool-road-local").click()
        page.locator("#world").focus()
        neutral()
        press(15)
        wait_for_mark([6, 5])
        page.wait_for_timeout(300)
        assert game.state()["marked"] == [6, 5]
        neutral()
        press(0)
        page.wait_for_function("() => JSON.parse(__civicApp.state()).selected?.x === 6")
        assert game.state()["selected"] == {"x": 6, "y": 5}
        assert game.save() == before
        neutral()
        press(1)
        wait_for_mark(None)
        neutral()

        # Disconnect/reconnect and a modal both require fresh neutral input.
        page.evaluate("pad.present = false")
        page.wait_for_timeout(200)
        page.evaluate("pad.held = [15]; pad.present = true")
        page.wait_for_timeout(200)
        assert game.state()["marked"] is None
        neutral()
        page.locator('[data-do="menu"]').click()
        press(15)
        page.wait_for_timeout(200)
        assert game.state()["marked"] is None
        page.locator('[data-do="play"]').click()
        page.locator("#world").focus()
        page.wait_for_timeout(200)
        assert game.state()["marked"] is None
        neutral()
        press(15)
        wait_for_mark([7, 5])
        neutral()
        press(1)
        wait_for_mark(None)
        neutral()
        # The same mark movement follows the actual rotated map.
        page.keyboard.press("e")
        game.settle()
        assert game.state()["turn"] == 1
        press(15)
        wait_for_mark([6, 4])
        neutral()
        press(1)
        wait_for_mark(None)
        neutral()

        # Ignore controller input while a text field has focus.
        page.keyboard.press("/")
        field = page.locator("#search")
        expect(field).to_be_focused()
        press(15)
        page.wait_for_timeout(200)
        assert game.state()["marked"] is None
        page.locator("#world").focus()
        page.wait_for_timeout(200)
        assert game.state()["marked"] is None
        neutral()
        page.evaluate("pad.mapping = 'unknown'; pad.held = [15]")
        page.wait_for_timeout(200)
        assert game.state()["marked"] is None
        assert game.save() == before
        page.reload()
        page.wait_for_function("() => window.__civicApp && JSON.parse(window.__civicApp.state()).sheets > 0")
        expect(choice).to_have_value("on")
        page.evaluate("localStorage.setItem('civic-foundry-gamepad-navigation', 'unknown')")
        page.reload()
        page.wait_for_function("() => window.__civicApp && JSON.parse(window.__civicApp.state()).sheets > 0")
        expect(choice).to_have_value("off")
    print(f"UX03_GAMEPAD_INSPECTION_PASS {width}x{height}")


if __name__ == "__main__":
    for size in [(1600, 1000), (1024, 650)]:
        check(*size)
