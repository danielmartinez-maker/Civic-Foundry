import { writeFileSync } from "node:fs";
import { format } from "prettier";
import { hashRealEstate } from "../../src/native/ShadowSimulationRunner.ts";
import { RealEstateRegistry } from "../../src/simulation/development/PropertyMarketSystem.ts";

const realEstate = new RealEstateRegistry();
realEstate.registerOwner("owner:z", "landlord");
realEstate.registerOwner("owner:a", "household");
function hash() {
  const result = hashRealEstate({ realEstate });
  return Object.fromEntries(
    Object.entries({ value: result.value, ...result.sections }).map(
      ([key, value]) => [key, value.toString()],
    ),
  );
}
const initial = realEstate.snapshot();
const initialHash = hash();
realEstate.postTransactions(
  [
    {
      id: "property:tx:1",
      tick: 1,
      parcelIds: ["parcel:1"],
      buyerId: "owner:a",
      sellerId: "owner:z",
      purpose: "sale",
      price: 1000,
      landValue: 1000,
      improvementValue: 0,
    },
  ],
  () => "household",
);
const afterSale = realEstate.snapshot();
const afterSaleHash = hash();
for (const [file, content] of Object.entries({
  "inputs.json": { initial, afterSale },
  "hashes.json": { initial: initialHash, afterSale: afterSaleHash },
})) {
  writeFileSync(
    new URL(`../../tests/fixtures/prism-realestate/${file}`, import.meta.url),
    await format(JSON.stringify(content), { parser: "json" }),
  );
}
