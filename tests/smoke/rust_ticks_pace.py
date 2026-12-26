"""Measures how smoothly a big city runs with its ticks on a thread and on the page.

Not part of the smokes: it says something only on a quiet machine. Make cities first:

    cd engine/prism && cargo run --release --example pace -- 2 <folder>
    python tests/smoke/rust_ticks_pace.py <folder>/city-10000.json

By default nothing is drawn, as emulated graphics would take most of the time. With
`--draws`, they stand for a very slow card.
"""

from __future__ import annotations

import argparse
import json
from pathlib import Path
from statistics import median

from rust_game import open_game

WITHOUT_DRAWING = "WebGL2RenderingContext.prototype.drawArrays = () => {};"
# How many frames there are in some seconds, and the longest time between two.
WATCH = """(seconds) => new Promise(done => {
  const times = [];
  const look = time => {
    times.push(time);
    if (time - times[0] < seconds * 1000) return requestAnimationFrame(look);
    const gaps = times.slice(1).map((it, at) => it - times[at]);
    done([gaps.length / (time - times[0]) * 1000, Math.max(...gaps), (time - times[0]) / 1000]);
  };
  requestAnimationFrame(look);
})"""


def run(save: str, speed: float, seconds: float, has_thread: bool, draws: bool) -> dict:
    prepare = None if draws else lambda page: page.add_init_script(WITHOUT_DRAWING)
    with open_game(1600, 1000, has_thread=has_thread, prepare=prepare, may_fail=True) as game:
        page = game.page
        page.set_default_timeout(120_000)
        game.call("load", save)
        state = game.state()
        assert state["hasThread"] == has_thread, state
        game.call("lookAt", state["width"] // 2, state["height"] // 2)
        page.wait_for_timeout(1500)
        game.call("setSpeed", speed)
        page.wait_for_timeout(500)
        before = game.state()["tick"]
        frames, gap, took = page.evaluate(WATCH, seconds)
        ticks = game.state()["tick"] - before
    return {"frames": frames, "gap": gap, "ticks": ticks / took}


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("city", type=Path)
    parser.add_argument("--speed", type=float, default=1)
    parser.add_argument("--seconds", type=float, default=10)
    parser.add_argument("--runs", type=int, default=5)
    parser.add_argument("--draws", action="store_true")
    asked = parser.parse_args()
    save = json.loads(asked.city.read_text())
    save["clock"]["speed"] = 0
    text = json.dumps(save)
    found = {False: [], True: []}
    for _ in range(asked.runs):
        # In turns, so that a busy moment of the machine hurts both.
        for has_thread, runs in found.items():
            runs.append(run(text, asked.speed, asked.seconds, has_thread, asked.draws))
    print(f"{asked.city.name}, speed {asked.speed:g}, "
          f"{'emulated graphics' if asked.draws else 'nothing drawn'}")
    middle = {}
    for has_thread, runs in found.items():
        middle[has_thread] = {key: median(it[key] for it in runs) for key in runs[0]}
        each = ", ".join(f"{it['frames']:.1f}/{it['gap']:.0f}/{it['ticks']:.1f}" for it in runs)
        it = middle[has_thread]
        print(f"  {'thread' if has_thread else 'page  '}: {it['frames']:5.1f} frames/s, longest gap "
              f"{it['gap']:5.0f} ms, {it['ticks']:5.1f} ticks/s   ({each})")
    page, thread = middle[False], middle[True]
    print(f"  {thread['frames'] / page['frames']:.2f} times the frames, "
          f"{thread['ticks'] / page['ticks']:.0%} of the ticks", flush=True)


if __name__ == "__main__":
    main()
