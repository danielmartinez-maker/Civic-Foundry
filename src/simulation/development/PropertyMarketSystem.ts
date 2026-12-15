export type PropertyTransactionPurpose = 'sale' | 'redevelopment' | 'assembly' | 'renovation';

export type PropertyHoldingSeed = Readonly<{
  parcelId: string;
  ownerId: string;
  reservationValue: number;
}>;

export type PropertyTransactionInput = Readonly<{
  tick: number;
  parcelIds: readonly string[];
  buyerId: string;
  sellerId: string;
  purpose: PropertyTransactionPurpose;
  price: number;
  landValue: number;
  improvementValue: number;
}>;

export type PropertyTransaction = Readonly<{
  id: string;
  tick: number;
  parcelIds: readonly string[];
  buyerId: string;
  sellerId: string;
  purpose: PropertyTransactionPurpose;
  price: number;
  landValue: number;
  improvementValue: number;
}>;

export type PropertyMarketSnapshot = Readonly<{
  holdings: readonly PropertyHoldingSeed[];
  transactions: readonly PropertyTransaction[];
  nextTransactionId: number;
}>;

export type PropertyMarketRestoreOptions = Readonly<{
  isHistoricalParcelId?: (parcelId: string) => boolean;
}>;

type PropertyHolding = {
  parcelId: string;
  ownerId: string;
  reservationValue: number;
};

const TRANSACTION_PURPOSES: readonly PropertyTransactionPurpose[] = Object.freeze([
  'sale',
  'redevelopment',
  'assembly',
  'renovation',
]);

export class PropertyMarketSystem {
  private readonly holdings = new Map<string, PropertyHolding>();
  private readonly transactions: PropertyTransaction[] = [];
  private nextTransactionId = 1;

  constructor(seeds: readonly PropertyHoldingSeed[] = []) {
    const normalized = validateHoldings(seeds);
    for (const seed of normalized) this.holdings.set(seed.parcelId, { ...seed });
  }

  ownerOf(parcelId: string): string | undefined {
    validateEntityId('parcelId', parcelId);
    return this.holdings.get(parcelId)?.ownerId;
  }

  reservationValue(parcelId: string): number | undefined {
    validateEntityId('parcelId', parcelId);
    return this.holdings.get(parcelId)?.reservationValue;
  }

  /**
   * Records a new current holding for a live parcel. The caller is responsible for
   * proving the parcel exists in `CadastralGraph`; duplicate holdings are rejected.
   */
  registerHolding(seed: PropertyHoldingSeed): void {
    const [holding] = validateHoldings([seed]);
    if (this.holdings.has(holding!.parcelId)) throw new Error(`duplicate property holding: ${holding!.parcelId}`);
    this.holdings.set(holding!.parcelId, { ...holding! });
  }

  /**
   * Releases a current holding that carries no recorded transaction history. Holdings
   * referenced by a transaction are permanent so historical rows never dangle.
   */
  releaseHolding(parcelId: string): void {
    validateEntityId('parcelId', parcelId);
    if (!this.holdings.has(parcelId)) throw new Error(`property parcel has no owner record: ${parcelId}`);
    if (this.hasTransactionHistory(parcelId)) throw new Error(`property holding has transaction history: ${parcelId}`);
    this.holdings.delete(parcelId);
  }

  /** Updates the seller reservation value used by acquisition and assembly economics. */
  revalue(parcelId: string, reservationValue: number): void {
    validateEntityId('parcelId', parcelId);
    validateNonNegative('reservationValue', reservationValue);
    const holding = this.holdings.get(parcelId);
    if (!holding) throw new Error(`property parcel has no owner record: ${parcelId}`);
    holding.reservationValue = reservationValue;
  }

  hasTransactionHistory(parcelId: string): boolean {
    return this.transactions.some((transaction) => transaction.parcelIds.includes(parcelId));
  }

  transact(input: PropertyTransactionInput): PropertyTransaction {
    const parcelIds = validateTransaction(input, this.holdings);
    const transaction: PropertyTransaction = Object.freeze({
      id: `property:tx:${this.nextTransactionId}`,
      tick: input.tick,
      parcelIds: Object.freeze(parcelIds),
      buyerId: input.buyerId,
      sellerId: input.sellerId,
      purpose: input.purpose,
      price: input.price,
      landValue: input.landValue,
      improvementValue: input.improvementValue,
    });

    for (const parcelId of parcelIds) {
      const holding = this.holdings.get(parcelId)!;
      holding.ownerId = input.buyerId;
    }
    this.nextTransactionId += 1;
    this.transactions.push(transaction);
    return transaction;
  }

  listTransactions(): readonly PropertyTransaction[] {
    return Object.freeze(this.transactions.map(cloneTransaction));
  }

  snapshot(): PropertyMarketSnapshot {
    const holdings = [...this.holdings.values()]
      .sort((left, right) => left.parcelId.localeCompare(right.parcelId))
      .map((holding) => Object.freeze({ ...holding }));
    return Object.freeze({
      holdings: Object.freeze(holdings),
      transactions: Object.freeze(this.transactions.map(cloneTransaction)),
      nextTransactionId: this.nextTransactionId,
    });
  }

  restore(snapshot: PropertyMarketSnapshot, options: PropertyMarketRestoreOptions = {}): void {
    if (!snapshot || typeof snapshot !== 'object') throw new Error('property market snapshot must be an object');
    const holdings = validateHoldings(snapshot.holdings);
    const transactions = validateTransactionHistory(
      snapshot.transactions,
      holdings,
      options.isHistoricalParcelId ?? (() => false),
    );
    if (!Number.isInteger(snapshot.nextTransactionId) || snapshot.nextTransactionId !== transactions.length + 1) {
      throw new Error('property market next transaction id must follow transaction history');
    }

    this.holdings.clear();
    for (const holding of holdings) this.holdings.set(holding.parcelId, { ...holding });
    this.transactions.splice(0, this.transactions.length, ...transactions);
    this.nextTransactionId = snapshot.nextTransactionId;
  }
}

function validateHoldings(input: readonly PropertyHoldingSeed[]): PropertyHoldingSeed[] {
  if (!Array.isArray(input)) throw new Error('property holdings must be an array');
  const seen = new Set<string>();
  const holdings = input.map((seed) => {
    if (!seed || typeof seed !== 'object') throw new Error('property holding must be an object');
    validateEntityId('parcelId', seed.parcelId);
    validateEntityId('ownerId', seed.ownerId);
    validateNonNegative('reservationValue', seed.reservationValue);
    if (seen.has(seed.parcelId)) throw new Error(`duplicate property holding: ${seed.parcelId}`);
    seen.add(seed.parcelId);
    return Object.freeze({ ...seed });
  });
  holdings.sort((left, right) => left.parcelId.localeCompare(right.parcelId));
  return holdings;
}

function validateTransactionHistory(
  input: readonly PropertyTransaction[],
  holdings: readonly PropertyHoldingSeed[],
  isHistoricalParcelId: (parcelId: string) => boolean,
): PropertyTransaction[] {
  if (!Array.isArray(input)) throw new Error('property transactions must be an array');
  const liveParcelIds = new Set(holdings.map((holding) => holding.parcelId));
  return input.map((transaction, index) => {
    if (!transaction || typeof transaction !== 'object') throw new Error('property transaction must be an object');
    const expectedId = `property:tx:${index + 1}`;
    if (transaction.id !== expectedId) throw new Error(`invalid property transaction id: ${transaction.id}`);
    if (!Number.isInteger(transaction.tick) || transaction.tick < 0) throw new Error('transaction tick must be a non-negative integer');
    validateEntityId('buyerId', transaction.buyerId);
    validateEntityId('sellerId', transaction.sellerId);
    if (transaction.buyerId === transaction.sellerId) throw new Error('buyer and seller must be different');
    if (!TRANSACTION_PURPOSES.includes(transaction.purpose)) throw new Error(`invalid property transaction purpose: ${transaction.purpose}`);
    validateNonNegative('price', transaction.price);
    validateNonNegative('landValue', transaction.landValue);
    validateNonNegative('improvementValue', transaction.improvementValue);
    if (Math.abs(transaction.price - (transaction.landValue + transaction.improvementValue)) > 0.01) {
      throw new Error('transaction price must equal land value plus improvement value');
    }
    if (!Array.isArray(transaction.parcelIds) || transaction.parcelIds.length === 0) {
      throw new Error('property transaction requires at least one parcel');
    }
    const seen = new Set<string>();
    const parcelIds = [...transaction.parcelIds];
    for (const parcelId of parcelIds) {
      validateEntityId('parcelId', parcelId);
      if (seen.has(parcelId)) throw new Error(`duplicate parcel in property transaction: ${parcelId}`);
      seen.add(parcelId);
      if (!liveParcelIds.has(parcelId) && !isHistoricalParcelId(parcelId)) {
        throw new Error(`property transaction references missing holding or historical parcel: ${parcelId}`);
      }
    }
    parcelIds.sort((left, right) => left.localeCompare(right));
    return Object.freeze({ ...transaction, parcelIds: Object.freeze(parcelIds) });
  });
}

function validateTransaction(
  input: PropertyTransactionInput,
  holdings: ReadonlyMap<string, PropertyHolding>,
): string[] {
  if (!Number.isInteger(input.tick) || input.tick < 0) throw new Error('transaction tick must be a non-negative integer');
  validateEntityId('buyerId', input.buyerId);
  validateEntityId('sellerId', input.sellerId);
  if (input.buyerId === input.sellerId) throw new Error('buyer and seller must be different');
  if (!TRANSACTION_PURPOSES.includes(input.purpose)) throw new Error(`invalid property transaction purpose: ${input.purpose}`);
  validateNonNegative('price', input.price);
  validateNonNegative('landValue', input.landValue);
  validateNonNegative('improvementValue', input.improvementValue);
  if (Math.abs(input.price - (input.landValue + input.improvementValue)) > 0.01) {
    throw new Error('transaction price must equal land value plus improvement value');
  }
  if (!Array.isArray(input.parcelIds) || input.parcelIds.length === 0) {
    throw new Error('property transaction requires at least one parcel');
  }

  const seen = new Set<string>();
  const parcelIds = [...input.parcelIds];
  for (const parcelId of parcelIds) {
    validateEntityId('parcelId', parcelId);
    if (seen.has(parcelId)) throw new Error(`duplicate parcel in property transaction: ${parcelId}`);
    seen.add(parcelId);
    const holding = holdings.get(parcelId);
    if (!holding) throw new Error(`property parcel has no owner record: ${parcelId}`);
    if (holding.ownerId !== input.sellerId) {
      throw new Error(`property seller does not own parcel ${parcelId}: ${holding.ownerId}`);
    }
  }

  parcelIds.sort((a, b) => a.localeCompare(b));
  return parcelIds;
}

function cloneTransaction(transaction: PropertyTransaction): PropertyTransaction {
  return Object.freeze({ ...transaction, parcelIds: Object.freeze([...transaction.parcelIds]) });
}

function validateEntityId(name: string, value: string): void {
  if (typeof value !== 'string' || value.trim().length === 0) throw new Error(`${name} must be non-empty`);
}

function validateNonNegative(name: string, value: number): void {
  if (!Number.isFinite(value) || value < 0) throw new Error(`${name} must be finite and non-negative`);
}

// ---- 7R.1 ownership, 7R.2 housing units and the property ledger.
// Every holder of a parcel is a registered owner of one kind. Every sale recorded in
// the property market posts to a ledger in integer cents: the buyer pays the price to
// the seller and a transfer tax to the municipality, lenders finance any shortfall, and
// sellers repay their debt from the proceeds. The ledger always sums to zero.
import {
  OWNER_KINDS,
  REAL_ESTATE_RULES,
  type OwnerKind,
  type UnitQuality,
  type UnitState,
  type UnitType,
} from '../../data/economy.ts';
import type { BuildingIntensity } from '../../data/buildings.ts';

export type ResidentialStockInput = Readonly<{
  buildingId: string;
  intensity: BuildingIntensity;
  /** Resident capacity of the building. */
  capacity: number;
  ownerResidents: number;
  renterResidents: number;
  /** Share of the building's capacity offered for rent; the rest is offered for sale. */
  rentalShare: number;
  /** False while the building is under construction, renovation or otherwise out of use. */
  available: boolean;
  /** False when the building has no tenure economics (no asking rent or price) to list at. */
  marketable: boolean;
  /** Lifecycle condition, 0..100. */
  condition: number;
}>;
export type BuildingUnits = Readonly<{
  buildingId: string;
  unitType: UnitType;
  quality: UnitQuality;
  units: number;
  states: Readonly<Record<UnitState, number>>;
}>;

const zeroStates = (): Record<UnitState, number> => ({ owner_occupied: 0, rented: 0, listed_for_rent: 0, listed_for_sale: 0, vacant: 0, unavailable: 0 });

/**
 * Weighted units for one residential building. Every unit is in exactly one state: a
 * unit holding any resident is occupied (owner or renter); the rest are listed by the
 * building's tenure mix, vacant off-market, or unavailable while the building is out of use.
 */
export function residentialUnits(input: ResidentialStockInput): BuildingUnits {
  const rules = REAL_ESTATE_RULES;
  const finite = (value: number) => (Number.isFinite(value) ? Math.max(0, value) : 0);
  const units = Math.max(1, Math.round(finite(input.capacity) / rules.residentsPerUnit));
  const states = zeroStates();
  states.owner_occupied = Math.min(units, Math.ceil(finite(input.ownerResidents) / rules.residentsPerUnit - 1e-9));
  states.rented = Math.min(units - states.owner_occupied, Math.ceil(finite(input.renterResidents) / rules.residentsPerUnit - 1e-9));
  const free = units - states.owner_occupied - states.rented;
  if (!input.available) states.unavailable = free;
  else if (!input.marketable) states.vacant = free;
  else {
    const share = Math.max(0, Math.min(1, finite(input.rentalShare)));
    states.listed_for_rent = Math.round(free * share);
    states.listed_for_sale = free - states.listed_for_rent;
  }
  const condition = finite(input.condition);
  const quality: UnitQuality = condition < rules.basicConditionBelow ? 'basic' : condition >= rules.premiumConditionFrom ? 'premium' : 'standard';
  return Object.freeze({ buildingId: input.buildingId, unitType: rules.unitTypeByIntensity[input.intensity], quality, units, states: Object.freeze(states) });
}

export type RealEstateNamedAccount = 'lenders' | 'municipal' | 'region';
const NAMED_ACCOUNTS: readonly RealEstateNamedAccount[] = Object.freeze(['lenders', 'municipal', 'region']);
type OwnerRecord = { ownerId: string; kind: OwnerKind; cash: number; debt: number; purchases: number; sales: number };
export type RealEstateSnapshot = Readonly<{
  owners: readonly Readonly<OwnerRecord>[];
  balances: Readonly<Record<RealEstateNamedAccount, number>>;
  /** Sequence number of the last property transaction posted to the ledger. */
  lastPostedTransaction: number;
  transfers: number;
  transferVolume: number;
  transferTaxes: number;
}>;
export type OwnerView = Readonly<{ ownerId: string; kind: OwnerKind; cash: number; debt: number; purchases: number; sales: number }>;

export function transactionSequence(id: string): number {
  const match = /^property:tx:(\d+)$/.exec(id);
  if (!match) throw new Error(`invalid property transaction id: ${id}`);
  return Number(match[1]);
}

export class RealEstateRegistry {
  private owners = new Map<string, OwnerRecord>();
  private balances = new Map<RealEstateNamedAccount, number>(NAMED_ACCOUNTS.map((name) => [name, 0]));
  private lastPosted = 0;
  private transfers = 0;
  private transferVolume = 0;
  private transferTaxes = 0;

  /** Registers an owner on first sight. Its kind is fixed from then on; opening balances are zero. */
  registerOwner(ownerId: string, kind: OwnerKind): void {
    if (this.owners.has(ownerId)) return;
    if (!OWNER_KINDS.includes(kind)) throw new Error(`invalid owner kind: ${String(kind)}`);
    this.owners.set(ownerId, { ownerId, kind, cash: 0, debt: 0, purchases: 0, sales: 0 });
  }

  /** The newest transaction sequence in a list, 0 when there is none. */
  static latestSequence(transactions: readonly PropertyTransaction[]): number {
    return transactions.reduce((max, transaction) => Math.max(max, transactionSequence(transaction.id)), 0);
  }

  kindOf(ownerId: string): OwnerKind | undefined {
    return this.owners.get(ownerId)?.kind;
  }

  /** Marks every transaction up to this sequence as already posted: history is not replayed. */
  adoptHistory(lastSequence: number): void {
    this.lastPosted = Math.max(this.lastPosted, Math.max(0, Math.floor(lastSequence)));
  }

  /**
   * Posts every recorded transaction newer than the last posted one, in sequence order.
   * Only committed transactions reach this point, so a rejected mutation never posts.
   */
  postTransactions(transactions: readonly PropertyTransaction[], classify: (ownerId: string) => OwnerKind): number {
    let posted = 0;
    const pending = transactions.map((transaction) => ({ transaction, sequence: transactionSequence(transaction.id) })).filter((item) => item.sequence > this.lastPosted).sort((a, b) => a.sequence - b.sequence);
    for (const { transaction, sequence } of pending) {
      this.registerOwner(transaction.buyerId, classify(transaction.buyerId));
      this.registerOwner(transaction.sellerId, classify(transaction.sellerId));
      const buyer = this.owners.get(transaction.buyerId)!;
      const seller = this.owners.get(transaction.sellerId)!;
      const price = Math.max(0, Math.round(transaction.price * 100));
      const tax = Math.round(price * REAL_ESTATE_RULES.transferTaxRate);
      const shortfall = Math.max(0, price + tax - buyer.cash);
      if (shortfall > 0) {
        this.move('lenders', buyer, shortfall);
        buyer.debt += shortfall;
      }
      this.move(buyer, seller, price);
      this.move(buyer, 'municipal', tax);
      const repay = Math.min(seller.debt, Math.max(0, seller.cash));
      if (repay > 0) {
        this.move(seller, 'lenders', repay);
        seller.debt -= repay;
      }
      buyer.purchases++;
      seller.sales++;
      this.transfers++;
      this.transferVolume += price;
      this.transferTaxes += tax;
      this.lastPosted = sequence;
      posted++;
    }
    return posted;
  }

  ownerView(ownerId: string): OwnerView | undefined {
    const owner = this.owners.get(ownerId);
    return owner ? Object.freeze({ ...owner, cash: owner.cash / 100, debt: owner.debt / 100 }) : undefined;
  }

  kindCounts(): Readonly<Record<OwnerKind, number>> {
    const counts = Object.fromEntries(OWNER_KINDS.map((kind) => [kind, 0])) as Record<OwnerKind, number>;
    for (const owner of this.owners.values()) counts[owner.kind]++;
    return Object.freeze(counts);
  }

  summary(): Readonly<{ owners: number; transfers: number; transferVolume: number; transferTaxes: number; ownerDebt: number; lastPostedTransaction: number }> {
    let debt = 0;
    for (const owner of this.owners.values()) debt += owner.debt;
    return Object.freeze({ owners: this.owners.size, transfers: this.transfers, transferVolume: this.transferVolume / 100, transferTaxes: this.transferTaxes / 100, ownerDebt: debt / 100, lastPostedTransaction: this.lastPosted });
  }

  /** Sum of every ledger balance in cents: zero whenever the ledger is consistent. */
  ledgerTotalCents(): number {
    let total = 0;
    for (const value of this.balances.values()) total += value;
    for (const owner of this.owners.values()) total += owner.cash;
    return total;
  }

  snapshot(): RealEstateSnapshot {
    return {
      owners: [...this.owners.values()].sort((a, b) => a.ownerId.localeCompare(b.ownerId)).map((owner) => ({ ...owner })),
      balances: Object.fromEntries(NAMED_ACCOUNTS.map((name) => [name, this.balances.get(name) ?? 0])) as Record<RealEstateNamedAccount, number>,
      lastPostedTransaction: this.lastPosted,
      transfers: this.transfers,
      transferVolume: this.transferVolume,
      transferTaxes: this.transferTaxes,
    };
  }

  restore(snapshot: RealEstateSnapshot): void {
    const integer = (value: unknown, label: string, min = -Infinity): number => {
      if (typeof value !== 'number' || !Number.isSafeInteger(value) || value < min) throw new Error(`invalid real estate ${label}`);
      return value;
    };
    if (!snapshot || !Array.isArray(snapshot.owners) || typeof snapshot.balances !== 'object' || snapshot.balances === null) throw new Error('invalid real estate snapshot');
    const owners = new Map<string, OwnerRecord>();
    for (const raw of snapshot.owners as readonly Readonly<OwnerRecord>[]) {
      if (typeof raw?.ownerId !== 'string' || raw.ownerId.length === 0 || owners.has(raw.ownerId)) throw new Error('invalid real estate owner id');
      if (!OWNER_KINDS.includes(raw.kind)) throw new Error(`invalid real estate owner kind: ${String(raw.kind)}`);
      owners.set(raw.ownerId, { ownerId: raw.ownerId, kind: raw.kind, cash: integer(raw.cash, 'cash'), debt: integer(raw.debt, 'debt', 0), purchases: integer(raw.purchases, 'purchases', 0), sales: integer(raw.sales, 'sales', 0) });
    }
    const balances = new Map<RealEstateNamedAccount, number>(NAMED_ACCOUNTS.map((name) => [name, integer(snapshot.balances[name], `balance ${name}`)]));
    let total = 0;
    for (const value of balances.values()) total += value;
    for (const owner of owners.values()) total += owner.cash;
    if (total !== 0) throw new Error('real estate ledger does not balance');
    this.owners = owners;
    this.balances = balances;
    this.lastPosted = integer(snapshot.lastPostedTransaction, 'lastPostedTransaction', 0);
    this.transfers = integer(snapshot.transfers, 'transfers', 0);
    this.transferVolume = integer(snapshot.transferVolume, 'transferVolume', 0);
    this.transferTaxes = integer(snapshot.transferTaxes, 'transferTaxes', 0);
  }

  /** The ledger never claims a transaction the property market does not hold. */
  assertBoundTo(transactions: readonly PropertyTransaction[]): void {
    const latest = transactions.reduce((max, transaction) => Math.max(max, transactionSequence(transaction.id)), 0);
    if (this.lastPosted > latest) throw new Error('real estate ledger posted a transaction the property market does not hold');
  }

  private move(from: OwnerRecord | RealEstateNamedAccount, to: OwnerRecord | RealEstateNamedAccount, amount: number): void {
    if (amount <= 0) return;
    if (typeof from === 'string') this.balances.set(from, (this.balances.get(from) ?? 0) - amount);
    else from.cash -= amount;
    if (typeof to === 'string') this.balances.set(to, (this.balances.get(to) ?? 0) + amount);
    else to.cash += amount;
  }
}

