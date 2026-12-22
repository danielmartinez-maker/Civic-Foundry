import assert from "node:assert/strict";
import { creditSummary } from "./credit.mjs";
import { serializeCore } from "../../src/save/save.ts";
import { SimulationCore } from "../../src/simulation/core/SimulationCore.ts";

export function checkOperatingCredit(engine) {
  for (const [cashBalance, grade] of [
    [99, 3],
    [100, 4],
  ]) {
    assert.equal(
      engine.operatingGrade({
        facilityOperatingCost: 100,
        unpaidOperatingCost: 0,
        netRecurringBalance: 0,
        cashBalance,
      }),
      grade,
    );
  }
  const core = new SimulationCore({ width: 20, height: 20 });
  function read() {
    const city = engine.loadCity(JSON.stringify(serializeCore(core)));
    try {
      const before = city.finances(1);
      const report = city.operatingCredit();
      const s = before.settlement;
      assert.equal(
        engine.operatingGrade(s),
        ["Unrated", "Distressed", "Watch", "Stable", "Strong"].indexOf(
          report.grade,
        ),
      );
      const summary = creditSummary(city);
      assert.ok(summary.includes(report.grade));
      if (report.grade === "Distressed") {
        assert.match(summary, /paid 80, unpaid 240/);
        assert.match(summary, /4\.5240%/);
      }
      assert.deepEqual(city.operatingCredit(), report);
      assert.deepEqual(city.finances(1), before);
      return report;
    } finally {
      engine.freeCity(city);
    }
  }
  assert.equal(read().grade, "Unrated");
  let placed = false;
  for (let y = 1; y < 19 && !placed; y++) {
    for (let x = 1; x < 18 && !placed; x++) {
      if (
        core.buildRoad(
          [
            { x, y },
            { x: x + 1, y },
          ],
          "local",
        ).ok
      )
        placed = core.placeServiceFacility("clinic", x, y + 1).ok;
    }
  }
  assert.ok(placed);
  assert.ok(
    core.treasury.tryDebit(core.treasury.balance - 80, "Fixture expense"),
  );
  for (let i = 0; i < 100 && !core.economySnapshot.paidOperatingCost; i++)
    core.step(1);
  assert.deepEqual(read(), {
    grade: "Distressed",
    settlement: core.economySnapshot,
    recurringGap: 320,
    reserveGap: 320,
    rate: 0.045 + 240 / 1_000_000,
  });
  core.treasury.credit(10000, "Fixture grant");
  for (let i = 0; i < 100 && core.economySnapshot.unpaidOperatingCost; i++)
    core.step(1);
  assert.deepEqual(read(), {
    grade: "Watch",
    settlement: core.economySnapshot,
    recurringGap: 320,
    reserveGap: 0,
    rate: 0.045,
  });
}
