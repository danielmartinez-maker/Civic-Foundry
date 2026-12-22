import { readFile } from "node:fs/promises";
import { loadPrismEngine } from "./engine.mjs";

export function creditSummary(city) {
  const { grade, settlement, recurringGap, reserveGap, rate } =
    city.operatingCredit();
  const lines = [`Municipal operating credit — ${grade}`];
  if (grade === "Invalid")
    return "Operating credit unavailable. The settlement cannot be reconciled.";
  if (grade === "Unrated")
    return lines
      .concat("No operating bill in the latest settlement.")
      .join("\n");
  lines.push(
    `Last bill ${settlement.facilityOperatingCost}, paid ${settlement.paidOperatingCost}, unpaid ${settlement.unpaidOperatingCost}`,
    `Cash after settlement ${settlement.cashBalance}`,
    `Housing lending rate ${(rate * 100).toFixed(4)}%`,
  );
  if (recurringGap > 0)
    lines.push(
      `Raise recurring income or cut costs by ${recurringGap} per settlement to break even.`,
    );
  if (reserveGap > 0)
    lines.push(`Add ${reserveGap} to reserves to cover one full bill.`);
  return lines.join("\n");
}

if (import.meta.main) {
  const path = process.argv[2];
  if (!path) throw new Error("Provide a Civic Foundry JSON save path.");
  const engine = await loadPrismEngine();
  const city = engine.loadCity(await readFile(path, "utf8"));
  try {
    console.log(creditSummary(city));
  } finally {
    engine.freeCity(city);
  }
}
