"""Export actual persistent bytes without opening, migrating or overwriting a city."""
import base64
import gzip
import json
from pathlib import Path

from playwright.sync_api import expect

from rust_game import open_game

PACKED = "civic-foundry-save-compressed"
PLAIN = "civic-foundry-save-v7"
OLD = "civic-foundry-save-v6"


def check(game):
    page = game.page
    game.open_plain(16, 16, seed=34188, funds=220_000)
    game.call("setSpeed", 0)
    previous = game.call("save")
    game.step(4)
    live = game.call("save")
    page.locator('[data-do="menu"]').click()
    area = page.locator("details").filter(has=page.locator("[data-slots]"))
    area.locator("summary").click()
    backup = area.get_by_role("button", name="Back up stored quicksave")
    selector = area.get_by_label("Quicksave copy")
    expect(backup).to_be_visible(timeout=2000)
    note = area.locator("[data-slots-note]")

    def put(slots):
        page.evaluate("""([keys, rows]) => {
          for (const k of keys) localStorage.removeItem(k);
          for (const [k,v] of Object.entries(rows)) localStorage.setItem(k, v);
        }""", [[PACKED, PLAIN, OLD], slots])

    def snapshot():
        return page.evaluate("() => JSON.stringify(Object.entries(localStorage).sort())")

    def download(source, name, content):
        before = snapshot()
        selector.select_option(source)
        with page.expect_download() as result:
            backup.click()
        item = result.value
        assert item.suggested_filename == "civic-foundry-quicksave-" + name
        assert Path(item.path()).read_bytes() == content
        assert snapshot() == before and game.call("save") == live
        return Path(item.path()).read_bytes()

    # Original whitespace, accents and an unknown marker must survive byte-for-byte.
    future = '  {"saveFormat":999999,"label":"Montréal"}\n'
    packed = gzip.compress(future.encode(), mtime=0)
    wrapper = "civic-gzip:" + base64.b64encode(packed).decode()
    put({PACKED: wrapper, PLAIN: previous, OLD: future})
    download("first", "compressed.json.gz", packed)
    download("plain", "plain.json", previous.encode())
    download("legacy", "legacy.json", future.encode())
    put({PLAIN: previous})
    download("first", "plain.json", previous.encode())
    put({OLD: future})
    download("first", "legacy.json", future.encode())
    # Never silently fall back from a damaged primary or an explicitly missing slot.
    for broken in ["civic-gzip:!broken", "civic-gzip:eHl6"]:
        put({PACKED: broken, OLD: previous})
        download("first", "compressed-raw-storage.txt", broken.encode())
        expect(note).to_contain_text("raw storage text")
    selector.select_option("plain")
    backup.click()
    expect(note).to_contain_text("No stored quicksave")
    put({})
    selector.select_option("first")
    backup.click()
    expect(note).to_contain_text("No stored quicksave")
    assert game.call("save") == live
    # Pre-upgrade backup: re-open an actual exported V9 fixture through the file
    # picker. The current game migrates in memory, but the old bytes stay put.
    fixtures = Path(__file__).resolve().parents[2] / "engine/prism/game/tests/saves/formats.jsonl"
    old_city = json.loads(fixtures.read_text().splitlines()[0])["save"]
    assert old_city["saveVersion"] == 9
    old_text = json.dumps(old_city, indent=1) + "\n"
    put({OLD: old_text})
    backed_up = download("legacy", "legacy.json", old_text.encode())
    before = snapshot()
    # Capture the exact canonical save when the player sees the load notice,
    # before the next animation frame advances this unmodified 1x fixture.
    page.evaluate("""() => {
      window.backupAtOpen = null;
      const notice = document.querySelector('#notification');
      const observer = new MutationObserver(() => {
        if (!notice.textContent.includes('City from the file opened at tick ')) return;
        const saved = JSON.parse(window.__civicApp.save());
        window.backupAtOpen = {
          message: notice.textContent, clock: saved.clock,
          seed: saved.seed, format: saved.saveFormat
        };
        observer.disconnect();
      });
      observer.observe(notice, {subtree: true, childList: true, characterData: true});
    }""")
    area.locator("#city-file").set_input_files(
        {"name": "backup.json", "mimeType": "application/json", "buffer": backed_up}
    )
    page.wait_for_function(
        """() => !!document.querySelector('[data-file-do="open"]') || window.backupAtOpen"""
    )
    confirm = area.locator('[data-file-do="open"]')
    if confirm.is_visible():
        confirm.click()
    page.wait_for_function("!!window.backupAtOpen")
    opened = page.evaluate("window.backupAtOpen")
    assert opened == {
        "message": f"City from the file opened at tick {old_city['clock']['tick']}.",
        "clock": old_city["clock"], "seed": old_city["seed"], "format": 2,
    }
    current = json.loads(game.call("save"))
    assert current["saveFormat"] == 2 and current["seed"] == old_city["seed"]
    assert snapshot() == before


if __name__ == "__main__":
    for size in [(1600, 1000), (1024, 650)]:
        with open_game(width=size[0], height=size[1]) as game:
            check(game)
        print(f"Original quicksave backup and file restore passed at {size}")
