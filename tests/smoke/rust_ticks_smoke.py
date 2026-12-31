"""Plays cities with their ticks on a thread, and compares them with the same ticks on the page."""

from __future__ import annotations

import json
import sys

from rust_game import CARD_ORIGIN, ISOLATED, ROOT, Game, open_game

TOWNS = ROOT / "engine/prism/game/tests/saves/towns.jsonl"
# Does something in the middle of a frame's work, and tells at which tick it did.
ACT = """([kind, tool, from, to]) => {
  const game = window.__civicApp;
  const { tick } = JSON.parse(game.state());
  let answer = "done";
  try {
    if (kind === "use") {
      const cell = it => new Uint32Array(it);
      answer = game.useTool(tool, cell(from), cell(to));
    } else document.querySelector(`[data-do="${kind}"]`).click();
  } catch (error) { answer = String(error); }
  return [tick, answer, JSON.parse(game.state()).tick];
}"""
# Waits until a job is under way, which the next frame would bring back.
JOB_IS_SENT = """() => {
  const { jobs, answers } = JSON.parse(window.__civicApp.state());
  return jobs > answers;
}"""


def town(name: str) -> dict:
    for line in TOWNS.read_text().splitlines():
        found = json.loads(line)
        if found["name"] == name:
            return found["save"]
    raise LookupError(name)


def paused(save: dict) -> dict:
    return {**save, "clock": {**save["clock"], "speed": 0}}


def load(game: Game, save: dict) -> None:
    game.call("load", json.dumps(paused(save)))


def without_speed(save: dict) -> dict:
    return {**save, "clock": {"tick": save["clock"]["tick"]}}


def hold_up(game: Game, milliseconds: int) -> None:
    """Keeps the page busy, as a slow frame does."""
    game.page.evaluate("(ms) => { const end = Date.now() + ms; while (Date.now() < end); }", milliseconds)


def wait_for_helpers(game: Game) -> int:
    """All but two processors help the thread, and never more than seven."""
    wanted = game.page.evaluate(
        "() => Math.max(0, Math.min(7, navigator.hardwareConcurrency - 2))",
    )
    game.page.wait_for_function(
        "wanted => JSON.parse(window.__civicApp.state()).helpers === wanted", arg=wanted,
    )
    return wanted


def check_same_results(name: str) -> None:
    save = town(name)
    width, height = save["terrain"]["width"], save["terrain"]["height"]
    acts = []
    for at in range(1, 9):
        x, y = at * 3 % (width - 2), at * 5 % (height - 2)
        acts.append(("use", "bulldoze", [x, y], [x, y]))
        acts.append(("use", "road-local", [x, y], [x + 1, y]))
        # Refused: there is no such place, or there is a street already.
        acts.append(("use", "road-local", [x, y], [x + 1, y]))
        if at % 4 == 0:
            acts.append(("undo", "", [], []))
        if at == 8:
            acts.append(("redo", "", [], []))
    told = []
    with open_game(1000, 700) as game:
        assert game.state()["hasThread"], "there is no thread"
        wait_for_helpers(game)
        load(game, save)
        game.call("setSpeed", 4)
        for place, act in enumerate(acts):
            if place % 3 == 0:
                hold_up(game, 300)
            else:
                game.page.wait_for_timeout(30 + 17 * place % 90)
            if place % 5 == 2:
                game.call("setSpeed", 0)
                game.page.wait_for_timeout(60)
                game.call("setSpeed", 1 + place % 4)
            if place % 2:
                game.page.wait_for_function(JOB_IS_SENT)
            told.append(game.page.evaluate(ACT, list(act)))
        game.page.wait_for_timeout(500)
        game.call("setSpeed", 0)
        end = game.state()
        played = game.save()
    assert end["thrownAway"] > 0, end
    assert end["longestJob"] > 1, end
    accepted = [answer for _, answer, _ in told if "." in answer and "Error" not in answer]
    assert accepted and len(accepted) < len(told), told

    with open_game(1000, 700, has_thread=False) as game:
        assert not game.state()["hasThread"]
        load(game, save)
        for act, before in zip(acts, told):
            game.call("step", before[0] - game.state()["tick"])
            again = game.page.evaluate(ACT, list(act))
            assert again == before, (act, before, again)
        game.call("step", end["tick"] - game.state()["tick"])
        stepped = game.save()
    played, stepped = without_speed(played), without_speed(stepped)
    differs = [key for key in played if played[key] != stepped.get(key)]
    assert played == stepped, differs
    print(f"{name}: {end['tick'] - save['clock']['tick']} ticks in {end['jobs']} jobs, "
          f"{end['thrownAway']} thrown away, up to {end['longestJob']} at once")


def check_pause(game: Game) -> None:
    load(game, town("builders 1"))
    for _ in range(5):
        game.call("setSpeed", 4)
        hold_up(game, 300)
        # Between a job and its answer.
        tick = game.page.evaluate("""() => new Promise(done => {
          const look = () => {
            const { jobs, answers, tick } = JSON.parse(window.__civicApp.state());
            if (jobs === answers) return requestAnimationFrame(look);
            window.__civicApp.setSpeed(0);
            done(tick);
          };
          requestAnimationFrame(look);
        })""")
        game.page.wait_for_timeout(200)
        assert game.state()["tick"] == tick, (tick, game.state()["tick"])
    game.call("setSpeed", 1)
    game.page.wait_for_timeout(500)
    assert game.state()["tick"] > tick, "time stands still after a pause"


def check_load(game: Game) -> None:
    """A job from before must not bring the old city back."""
    other = town("builders 3")
    load(game, other)
    expected = game.save()
    load(game, town("businesses"))
    game.call("setSpeed", 4)
    hold_up(game, 300)
    game.page.wait_for_function(JOB_IS_SENT)
    load(game, other)
    game.page.wait_for_timeout(300)
    assert game.save() == expected
    # Nor may its ticks go to the new city, which starts with none that are due.
    load(game, town("businesses"))
    game.call("setSpeed", 4)
    hold_up(game, 300)
    game.page.wait_for_function(JOB_IS_SENT)
    load(game, other)
    ticks = game.page.evaluate("""() => new Promise(done => {
      const app = window.__civicApp, tick = () => JSON.parse(app.state()).tick;
      const before = tick();
      app.setSpeed(0.001);
      setTimeout(() => done(tick() - before), 500);
    })""")
    game.call("setSpeed", 0)
    assert ticks == 0, f"{ticks} ticks of the old city"


def check_building_without_a_break(game: Game) -> None:
    load(game, town("builders 1"))
    game.call("setSpeed", 1)
    before = game.state()
    # Each frame, which is more often than anyone can.
    game.page.evaluate("""() => new Promise(done => {
      const end = performance.now() + 5000;
      const cell = new Uint32Array([1, 1]);
      const build = () => {
        try { window.__civicApp.useTool("bulldoze", cell, cell); } catch {}
        if (performance.now() < end) requestAnimationFrame(build); else done();
      };
      build();
    })""")
    after = game.state()
    assert after["thrownAway"] > before["thrownAway"], after
    ticks = after["tick"] - before["tick"]
    assert ticks >= 25, f"only {ticks} ticks in 5 seconds"


def check_broken_thread() -> None:
    script = CARD_ORIGIN + "/game/ticks.js"
    # Without the headers the browser would not even start it.
    says = lambda body: lambda route: route.fulfill(
        headers={"Content-Type": "text/javascript", **ISOLATED}, body=body,
    )
    answers = {
        "is missing": lambda route: route.fulfill(status=404, body=""),
        "breaks": says(
            "onmessage = () => { onmessage = () => { throw new Error('a test'); };"
            " postMessage('ready'); };",
        ),
        "never starts": says(""),
    }
    for how, answer in answers.items():
        prepare = lambda page: page.route(script, answer)
        with open_game(1000, 700, prepare=prepare, may_fail=True) as game:
            if how == "breaks":
                # With the first tick, which is lost.
                game.page.wait_for_function(
                    "() => JSON.parse(window.__civicApp.state()).speed === 0",
                )
                state = game.state()
                assert "Save this city now" in game.notice(), game.notice()
                assert not state["isBroken"] and not state["hasThread"], state
                assert game.save()["clock"]["tick"] == state["tick"]
            load(game, town("builders 1"))
            game.call("setSpeed", 1)
            game.page.wait_for_timeout(1000)
            game.call("setSpeed", 0)
            state = game.state()
            assert not state["hasThread"], (how, state)
            assert state["tick"] > 0, (how, state)
            assert game.save()["clock"]["tick"] == state["tick"]
        print(f"a thread that {how}: the game goes on")


def check_failing_tick() -> None:
    """The real thread, with a tick that fails there."""
    for how in ("error", "panic", "helper"):
        with open_game(1000, 700, may_fail=True) as game:
            if how == "helper" and not wait_for_helpers(game):
                print("there are no processors for helpers here")
                continue
            load(game, town("builders 1"))
            game.call("breakThread", how)
            game.call("setSpeed", 1)
            game.page.wait_for_function(
                "() => JSON.parse(window.__civicApp.state()).speed === 0",
            )
            state = game.state()
            assert "Save this city now" in game.notice(), game.notice()
            assert not state["isBroken"] and not state["hasThread"], state
            assert game.page.locator("#stopped").count() == 0
            assert "a test" in " ".join(game.errors), game.errors
            assert game.save()["clock"]["tick"] == state["tick"]
        print(f"a tick that fails on the thread ({how}): the city can be saved")


def check_without_threads() -> None:
    """Browsers that cannot share memory play the game as it was."""
    with open_game(1000, 700, has_thread=False) as game:
        page = game.page
        assert not game.state()["hasThread"], game.state()
        assert not page.workers, page.workers
        load(game, town("builders 1"))
        before = game.state()["tick"]
        game.call("setSpeed", 4)
        page.wait_for_function(
            "tick => JSON.parse(window.__civicApp.state()).tick > tick + 20", arg=before,
        )
        game.call("setSpeed", 0)
        assert game.state()["jobs"] == 0, game.state()
        played = game.save()
        load(game, town("builders 1"))
        game.step(played["clock"]["tick"] - before)
        again = game.save()
        again["clock"]["speed"] = played["clock"]["speed"]
        assert again == played


def check_memory() -> None:
    """What a city leaves behind serves the next one."""
    keep = """WebAssembly.Memory = class extends WebAssembly.Memory {
      constructor(...parts) { super(...parts); window.__memory = this; }
    };"""
    with open_game(1000, 700, prepare=lambda page: page.add_init_script(keep)) as game:
        sizes = []
        for _ in range(12):
            load(game, town("builders 1"))
            game.call("setSpeed", 4)
            game.page.wait_for_timeout(700)
            sizes.append(game.page.evaluate("window.__memory.buffer.byteLength"))
        assert sizes[-1] <= sizes[3] * 1.1, sizes
        print(f"memory after each city: {[round(it / 2**20) for it in sizes]} MiB")


def main() -> int:
    for name in ("builders 1", "businesses", "transit 1"):
        check_same_results(name)
    with open_game(1000, 700) as game:
        for check in (check_pause, check_load, check_building_without_a_break):
            check(game)
            print(f"{check.__name__}: passed")
    check_broken_thread()
    check_failing_tick()
    check_without_threads()
    check_memory()
    print("Ticks on a thread: passed")
    return 0


if __name__ == "__main__":
    sys.exit(main())
