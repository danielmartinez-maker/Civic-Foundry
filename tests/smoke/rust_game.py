"""Opens the game in Rust in a browser, for the smokes named rust_*_smoke.py."""

from __future__ import annotations

import json
import mimetypes
import os
from contextlib import contextmanager
from pathlib import Path
from urllib.parse import urlparse

from playwright.sync_api import Page, sync_playwright

ROOT = Path(__file__).resolve().parents[2]
# Where `npm run build` puts the game.
GAME = Path(os.environ.get("CIVIC_FOUNDRY_GAME", ROOT / "dist")).resolve()
ORIGIN = "http://civic.test"
# Browsers only offer graphics cards to pages from safe places, which this name is.
CARD_ORIGIN = "http://localhost"
# With these, browsers let a page from a safe place share memory with a thread.
ISOLATED = {
    "Cross-Origin-Opener-Policy": "same-origin",
    "Cross-Origin-Embedder-Policy": "require-corp",
}
# An emulated graphics card, which says nothing about speed.
CARD = [
    "--enable-unsafe-webgpu",
    "--use-webgpu-adapter=swiftshader",
    "--enable-features=Vulkan",
    # Otherwise the browser cannot show what the emulated card drew, and stops the card.
    "--use-angle=vulkan",
]
# With the switch for emulated cards, Chrome 140 has an early form of this setting and refuses the
# one of today. It is always the default here, and browsers without the switch ignore it.
WITHOUT_SWIZZLE = """
  const { createView } = GPUTexture.prototype;
  GPUTexture.prototype.createView = function ({ swizzle, ...rest } = {}) {
    return createView.call(this, rest);
  };
"""
# The browser of CI cannot show what an emulated card draws, and then stops the card. The game draws
# on a texture instead of the canvas, which tests read with `window.__drawn()`.
OFF_SCREEN = """
  const own = new WeakMap();
  let shown;
  GPUCanvasContext.prototype.configure = function (how) { own.set(this, { how }); };
  GPUCanvasContext.prototype.getCurrentTexture = function () {
    const it = own.get(this);
    const { width, height } = this.canvas;
    if (it.texture?.width !== width || it.texture?.height !== height) {
      const { device, format, usage } = it.how;
      it.texture = device.createTexture({
        size: [width, height], format, usage: usage | GPUTextureUsage.COPY_SRC,
      });
    }
    return (shown = { device: it.how.device, texture: it.texture }).texture;
  };
  // A canvas on the page makes it wait for the card. Without one, pictures would pile up.
  const next = window.requestAnimationFrame.bind(window);
  window.requestAnimationFrame = draw => next(async () => {
    await shown?.device.queue.onSubmittedWorkDone().catch(() => {});
    draw(performance.now());
  });
  window.__stopCard = () => shown.device.destroy();
  window.__drawn = async () => {
    const { device, texture } = shown;
    const { width, height, format } = texture;
    const row = Math.ceil((width * 4) / 256) * 256;
    const usage = GPUBufferUsage.COPY_DST | GPUBufferUsage.MAP_READ;
    const buffer = device.createBuffer({ size: row * height, usage });
    const encoder = device.createCommandEncoder();
    encoder.copyTextureToBuffer({ texture }, { buffer, bytesPerRow: row }, [width, height]);
    device.queue.submit([encoder.finish()]);
    await buffer.mapAsync(GPUMapMode.READ);
    let text = "";
    const bytes = new Uint8Array(buffer.getMappedRange());
    for (let at = 0; at < bytes.length; at += 8192) {
      text += String.fromCharCode(...bytes.subarray(at, at + 8192));
    }
    buffer.destroy();
    return { width, height, row, isBlueFirst: format.startsWith("bgra"), bytes: btoa(text) };
  };
"""
SHEETS = 36
STANDS_STILL = (
    "() => window.__civicApp && !JSON.parse(window.__civicApp.state()).isChanging"
)
HAS_SHEETS = "() => window.__civicApp && !JSON.parse(window.__civicApp.state()).isLoading"


def serve(route) -> None:
    path = (GAME / (urlparse(route.request.url).path.lstrip("/") or "index.html")).resolve()
    if GAME not in path.parents or not path.is_file():
        route.fulfill(status=404, body="not found")
        return
    kind = "application/wasm" if path.suffix == ".wasm" else mimetypes.guess_type(path.name)[0]
    route.fulfill(
        status=200, body=path.read_bytes(),
        headers={
            "Content-Type": kind or "application/octet-stream",
            # Elsewhere browsers complain about them.
            **(ISOLATED if route.request.url.startswith(CARD_ORIGIN) else {}),
        },
    )


class Game:
    """The page and `window.__civicApp` on it."""

    def __init__(self, page: Page, errors: list[str] | None = None) -> None:
        # What the browser reported so far.
        self.errors = errors if errors is not None else []
        self.page = page

    def call(self, method: str, *values):
        return self.page.evaluate(
            "([method, values]) => window.__civicApp[method](...values)", [method, list(values)],
        )

    def state(self) -> dict:
        return json.loads(self.call("state"))

    def save(self) -> dict:
        return json.loads(self.call("save"))

    def load(self, save: dict) -> None:
        self.call("load", json.dumps(save))
        self.settle()

    def settle(self) -> None:
        """Waits until the game has drawn what changed, with all pictures that it needs.

        New buildings bounce for a moment, and old ones sink into the ground.
        """
        frames = (
            "() => new Promise(done => requestAnimationFrame("
            "() => requestAnimationFrame(() => requestAnimationFrame(done))))"
        )
        self.page.evaluate(frames)
        self.page.wait_for_function(HAS_SHEETS)
        self.page.wait_for_function(STANDS_STILL)
        self.page.evaluate(frames)

    def open_plain(self, width: int, height: int, seed: int, funds: float) -> None:
        self.call("openPlain", width, height, seed, funds)
        self.settle()

    def use(self, tool: str, start: tuple[int, int], end: tuple[int, int] | None = None) -> None:
        """Drags a tool over the map without the pointer. Fails if the game refuses."""
        self.page.evaluate(
            """([tool, from, to]) => {
              const cell = it => new Uint32Array(it);
              window.__civicApp.useTool(tool, cell(from), cell(to));
            }""",
            [tool, list(start), list(end or start)],
        )

    def step(self, ticks: int) -> None:
        self.call("step", ticks)
        self.settle()

    def on_page(self, x: float, y: float) -> tuple[float, float]:
        """The middle of a cell on the page."""
        point = self.page.evaluate("([x, y]) => [...window.__civicApp.point(x, y)]", [x, y])
        box = self.page.get_by_test_id("world-canvas").bounding_box()
        assert box, "the map has no place on the page"
        return box["x"] + point[0], box["y"] + point[1]

    def click_cell(self, x: int, y: int) -> None:
        """Clicks a cell with the pointer, after moving it to where no panel covers it."""
        self.call("lookAt", x, y)
        self.settle()
        at = self.on_page(x, y)
        covered_by = self.page.evaluate("([x, y]) => document.elementFromPoint(x, y)?.id", at)
        assert covered_by == "world", (covered_by, at)
        self.page.mouse.click(*at)

    def notice(self) -> str:
        return self.page.locator("#notification").text_content() or ""


@contextmanager
def open_game(
    width: int = 1680, height: int = 1050, start: str | None = "play", may_fail: bool = False,
    has_card: bool = False, has_thread: bool = True, prepare=None,
):
    """A city on a page, started with a button of the menu, or with the menu still open.

    Fails at the end if the browser reported an error, unless it `may_fail`.
    3D needs a page that `has_card`. Ticks run on a thread, as in the Windows app, unless
    the page has none.
    `prepare` gets the page before it opens the game.
    """
    if not (GAME / "game").is_dir():
        raise RuntimeError(f"there is no build of the game in Rust in {GAME}")
    errors: list[str] = []
    with sync_playwright() as playwright:
        browser = playwright.chromium.launch(
            executable_path=os.environ.get("CIVIC_FOUNDRY_CHROMIUM"), headless=True,
            args=["--no-sandbox", "--disable-dev-shm-usage", *(CARD if has_card else [])],
        )
        page = browser.new_page(viewport={"width": width, "height": height})
        if has_card:
            page.add_init_script(WITHOUT_SWIZZLE + OFF_SCREEN)
        page.on("pageerror", lambda error: errors.append(str(error)))
        page.on(
            "console",
            lambda message: errors.append(message.text) if message.type == "error" else None,
        )
        origin = CARD_ORIGIN if has_card or has_thread else ORIGIN
        page.route(origin + "/**", serve)
        if prepare:
            prepare(page)
        page.goto(origin + "/")
        page.wait_for_function(
            "() => window.__civicApp && JSON.parse(window.__civicApp.state()).sheets > 0",
        )
        page.wait_for_function(HAS_SHEETS)
        if start is not None:
            page.locator(f'#city-menu [data-do="{start}"]').click()
        yield Game(page, errors)
        browser.close()
    assert may_fail or not errors, errors
