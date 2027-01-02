"""Keep exact historical autosaves without touching the live or named city."""
from pathlib import Path

from playwright.sync_api import expect

from rust_game import open_game

FIRST = "autosave-previous-1"
SECOND = "autosave-previous-2"
PREFERENCE = "civic-foundry-autosave-history"
QUICKSAVE = "civic-foundry-save-v7"


def check(game):
    page = game.page
    game.open_plain(16, 16, seed=45738, funds=220_000)
    game.call("setSpeed", 0)
    row = lambda slot: page.locator(f'[data-slot-row="{slot}"]')
    button = lambda slot, deed: page.locator(f'[data-slot="{slot}"][data-slot-do="{deed}"]')
    note = page.locator("[data-slots-note]")
    notice = page.locator("#notification")

    def menu():
        page.locator('[data-do="menu"]').click()
        if not page.locator("details.slots").evaluate("it => it.open"):
            page.get_by_test_id("slots").click()

    def play():
        page.locator('[data-do="play"]').click()

    def snapshot():
        # Raw bytes, not a reconstruction of the save or a fabricated fixture.
        return page.evaluate("""() => new Promise((done, fail) => {
          const open = indexedDB.open("civic-foundry", 1);
          open.onerror = fail;
          open.onsuccess = () => {
            const db = open.result;
            const work = db.transaction(["cities", "abouts"], "readonly");
            const result = {};
            for (const name of ["cities", "abouts"]) {
              const cursor = work.objectStore(name).openCursor();
              result[name] = {};
              cursor.onsuccess = () => {
                const next = cursor.result;
                if (!next) return;
                result[name][next.key] = name === "cities" ? Array.from(next.value) : next.value;
                next.continue();
              };
            }
            work.oncomplete = () => { db.close(); done(result); };
            work.onerror = fail;
          };
        })""")

    def auto(ticks=5):
        game.step(ticks)
        city = game.save()
        tick = game.state()["tick"]
        game.call("hurryAutosave")
        page.wait_for_function("""tick => new Promise(done => {
          const open = indexedDB.open("civic-foundry", 1);
          open.onerror = () => done(false);
          open.onsuccess = () => {
            const db = open.result;
            const req = db.transaction("abouts").objectStore("abouts").get("autosave");
            req.onsuccess = () => { db.close(); done(String(req.result).split(" ")[0] === String(tick)); };
            req.onerror = () => { db.close(); done(false); };
          };
        })""", arg=tick)
        return city, snapshot()

    def check_copy(actual, key, prior, old_key):
        for name in ("cities", "abouts"):
            assert actual[name][key] == prior[name][old_key], (name, key, old_key)

    menu()
    toggle = page.get_by_role("button", name="Keep two previous autosaves")
    expect(toggle).to_be_visible(timeout=2500)
    expect(toggle).to_have_attribute("aria-pressed", "false")
    assert page.evaluate("(key) => localStorage.getItem(key)", PREFERENCE) is None
    button("1", "save").click()
    expect(note).to_have_text("City saved in slot 1.")
    manual = snapshot()
    quicksave = game.call("save")
    page.evaluate("([key, value]) => localStorage.setItem(key, value)", [QUICKSAVE, quicksave])
    play()
    _, initial = auto()
    prev_city, prev = auto()
    assert FIRST not in prev["cities"] and SECOND not in prev["cities"]
    check_copy(prev, "1", manual, "1")

    menu()
    toggle.focus()
    page.keyboard.press("Enter")
    expect(toggle).to_have_attribute("aria-pressed", "true")
    expect(toggle).to_be_focused()
    play()
    current_city, current = auto()
    check_copy(current, FIRST, prev, "autosave")
    assert SECOND not in current["cities"]
    old_city, old = auto()
    check_copy(old, FIRST, current, "autosave")
    check_copy(old, SECOND, prev, "autosave")
    newest_city, newest = auto()
    check_copy(newest, FIRST, old, "autosave")
    check_copy(newest, SECOND, current, "autosave")
    assert set(newest["cities"]) == set(newest["abouts"]) == {"1", "autosave", FIRST, SECOND}
    check_copy(newest, "1", manual, "1")
    assert page.evaluate("(key) => localStorage.getItem(key)", QUICKSAVE) == quicksave

    # A failure after the rotation writes were queued must roll back every key.
    page.evaluate("""() => {
      const put = IDBObjectStore.prototype.put;
      window.historyFailed = false;
      IDBObjectStore.prototype.put = function(value, key) {
        if (!window.historyFailed && this.name === "abouts" && key === "autosave") {
          window.historyFailed = true;
          throw new DOMException("forced last write failure", "QuotaExceededError");
        }
        return put.call(this, value, key);
      };
    }""")
    game.step(5)
    failed_city = game.save()
    game.call("hurryAutosave")
    expect(notice).to_contain_text("could not keep an autosave")
    assert page.evaluate("window.historyFailed")
    assert snapshot() == newest, "failed rotation changed old autosaves"
    game.call("hurryAutosave")
    page.wait_for_function("""tick => new Promise(done => {
      const open = indexedDB.open("civic-foundry", 1);
      open.onsuccess = () => {
        const db = open.result, r = db.transaction("abouts").objectStore("abouts").get("autosave");
        r.onsuccess = () => { db.close(); done(String(r.result).split(" ")[0] === String(tick)); };
      };
    })""", arg=game.state()["tick"])
    latest = snapshot()
    check_copy(latest, FIRST, newest, "autosave")
    check_copy(latest, SECOND, old, "autosave")

    # The same packed bytes are available after reload, without reading into
    # the city until a player explicitly confirms.
    page.reload()
    page.wait_for_function("() => window.__civicApp")
    expect(page.get_by_test_id("slots")).to_have_text("Saved cities (2)")
    page.get_by_test_id("slots").click()
    expect(toggle).to_have_attribute("aria-pressed", "true")
    expect(row(SECOND)).to_be_visible()
    assert snapshot() == latest
    with page.expect_download() as result:
        button(SECOND, "download").click()
    assert Path(result.value.path()).read_bytes() == bytes(latest["cities"][SECOND])
    button(SECOND, "load").click()
    expect(row(SECOND)).to_contain_text("Open this previous autosave?")
    expect(button(SECOND, "keep")).to_be_focused()
    button(SECOND, "keep").click()
    expect(row(SECOND)).not_to_contain_text("Open this previous autosave?")
    button(SECOND, "load").click()
    button(SECOND, "restore").click()
    expect(notice).to_contain_text("Previous autosave 2 loaded")
    game.call("setSpeed", 0)
    assert game.save() == old_city
    assert snapshot() == latest

    menu()
    toggle.click()
    expect(toggle).to_have_attribute("aria-pressed", "false")
    play()
    _, disabled = auto()
    check_copy(disabled, FIRST, latest, FIRST)
    check_copy(disabled, SECOND, latest, SECOND)
    menu()
    clear = page.get_by_role("button", name="Clear previous autosaves")
    clear.click()
    expect(page.get_by_role("button", name="Keep previous autosaves")).to_be_focused()
    page.get_by_role("button", name="Keep previous autosaves").click()
    assert snapshot() == disabled
    clear.click()
    page.get_by_role("button", name="Delete previous autosaves").click()
    expect(note).to_have_text("Previous autosaves cleared.")
    expect(toggle).to_be_focused()
    cleared = snapshot()
    assert set(cleared["cities"]) == set(cleared["abouts"]) == {"1", "autosave"}
    check_copy(cleared, "1", manual, "1")
    check_copy(cleared, "autosave", disabled, "autosave")
    assert page.evaluate("(key) => localStorage.getItem(key)", QUICKSAVE) == quicksave
    print("history exact rotation, bounded eviction, rollback, restored tick, protected stores:", game.state()["tick"])


def check_autosave_history():
    for size in [(1600, 1000), (1024, 650)]:
        with open_game(width=size[0], height=size[1]) as game:
            check(game)
        print("PASS autosave history", size)


if __name__ == "__main__":
    check_autosave_history()
