import { writeFileSync } from "node:fs";
import { format } from "prettier";
import { hashPropertyMarkets } from "../../src/native/ShadowSimulationRunner.ts";
import {
  PropertyMarketSystem,
  PropertyMarkets,
  RealEstateRegistry,
} from "../../src/simulation/development/PropertyMarketSystem.ts";

const propertyMarket = new PropertyMarketSystem([
  { parcelId: "parcel:z", ownerId: "seller", reservationValue: 1200.125 },
  { parcelId: "parcel:a", ownerId: "seller", reservationValue: 700.5 },
]);
const propertyMarkets = new PropertyMarkets();
const registry = new RealEstateRegistry();
registry.registerOwner("seller", "landlord");
const snapshot = () => ({
  property: propertyMarket.snapshot(),
  markets: propertyMarkets.snapshot(),
});
const hash = () => {
  const result = hashPropertyMarkets({ propertyMarket, propertyMarkets });
  return Object.fromEntries(
    Object.entries({ value: result.value, ...result.sections }).map(
      ([key, value]) => [key, value.toString()],
    ),
  );
};
const initial = snapshot();
const initialHash = hash();
propertyMarket.transact({
  tick: 5,
  parcelIds: ["parcel:z", "parcel:a"],
  buyerId: "buyer",
  sellerId: "seller",
  purpose: "sale",
  price: 2000.25,
  landValue: 1500.25,
  improvementValue: 500,
});
function input(owned, forSale) {
  return {
    stock: {
      buildingId: "building:1",
      unitType: "standard",
      quality: "standard",
      units: 4,
      states: {
        owner_occupied: owned,
        rented: 0,
        listed_for_rent: 0,
        listed_for_sale: forSale,
        vacant: 0,
        unavailable: 0,
      },
    },
    postedRent: 1000,
    impliedPricePerUnit: 100000,
    ownerId: "seller",
  };
}
propertyMarkets.clear([input(0, 4)], 0, registry);
propertyMarkets.clear([input(2, 2)], 1, registry);
const afterSale = snapshot();
const afterSaleHash = hash();
for (const [file, content] of Object.entries({
  "inputs.json": { initial, afterSale },
  "hashes.json": { initial: initialHash, afterSale: afterSaleHash },
})) {
  writeFileSync(
    new URL(
      `../../tests/fixtures/prism-propertymarkets/${file}`,
      import.meta.url,
    ),
    await format(JSON.stringify(content), { parser: "json" }),
  );
}
