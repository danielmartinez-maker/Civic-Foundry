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
    if (this.nextTransactionId >= Number.MAX_SAFE_INTEGER) throw new Error('property transaction ID space exhausted');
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

export type RealEstateNamedAccount = 'lenders' | 'municipal' | 'region' | 'households';
const NAMED_ACCOUNTS: readonly RealEstateNamedAccount[] = Object.freeze(['lenders', 'municipal', 'region', 'households']);
type OwnerRecord = { ownerId: string; kind: OwnerKind; cash: number; debt: number; constructionDebtCents: number; purchases: number; sales: number };
export type RealEstateSnapshot = Readonly<{
  owners: readonly Readonly<OwnerRecord>[];
  balances: Readonly<Record<RealEstateNamedAccount, number>>;
  /** Sequence number of the last property transaction posted to the ledger. */
  lastPostedTransaction: number;
  transfers: number;
  transferVolume: number;
  transferTaxes: number;
}>;
export type OwnerView = Readonly<{ ownerId: string; kind: OwnerKind; cash: number; debt: number; constructionDebtCents: number; purchases: number; sales: number }>;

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
    this.owners.set(ownerId, { ownerId, kind, cash: 0, debt: 0, constructionDebtCents: 0, purchases: 0, sales: 0 });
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

  /**
   * Households pay an owner: rent on leased units, or the price of homes bought.
   * Proceeds repay the owner's general debt first; construction debt is never touched.
   */
  collectFromHouseholds(ownerId: string, amount: number): void {
    const owner = this.owners.get(ownerId);
    if (!owner) throw new Error(`unknown property owner: ${ownerId}`);
    this.move('households', owner, Math.max(0, Math.round(amount)));
    const repay = Math.min(owner.debt, Math.max(0, owner.cash));
    if (repay > 0) {
      this.move(owner, 'lenders', repay);
      owner.debt -= repay;
    }
  }

  /**
   * 7R.9: an owner pays households (relocation assistance or a buyout). Lenders finance any
   * shortfall as the owner's debt, as they do for property purchases.
   */
  payHouseholds(ownerId: string, amount: number): void {
    const owner = this.owners.get(ownerId);
    if (!owner) throw new Error(`unknown property owner: ${ownerId}`);
    const cents = Math.max(0, Math.round(amount));
    const shortfall = Math.max(0, cents - owner.cash);
    if (shortfall > 0) {
      this.move('lenders', owner, shortfall);
      owner.debt += shortfall;
    }
    this.move(owner, 'households', cents);
  }

  /** Matched replacement funding and payoff; neither account receives cash-out. */
  settleMortgageRefinance(principal: number): boolean {
    const lender = this.balances.get('lenders') ?? 0;
    const households = this.balances.get('households') ?? 0;
    if (!Number.isSafeInteger(principal) || principal <= 0 ||
        !Number.isSafeInteger(lender - principal) ||
        !Number.isSafeInteger(households + principal)) return false;
    this.lendToHouseholds(principal);
    this.repayLenders(principal);
    return true;
  }

  /** 7R.5: lenders fund a household mortgage; households repay lenders. */
  lendToHouseholds(amount: number): void {
    this.move('lenders', 'households', Math.max(0, Math.round(amount)));
  }

  repayLenders(amount: number): void {
    this.move('households', 'lenders', Math.max(0, Math.round(amount)));
  }

  /**
   * 7R.6: a construction loan draw. Lenders advance the developer cash and the developer's
   * construction debt rises by the same cents, so the finance book and the ledger agree.
   * Construction debt is its own persisted sub-account, separate from general ledger
   * `debt`: sale and rent auto-repayment repay only general debt and can therefore never
   * consume construction debt mid-build.
   */
  drawDevelopmentLoan(developerId: string, amountCents: number): void {
    const cents = Math.max(0, Math.round(amountCents));
    if (cents <= 0) return;
    const developer = this.developerRecord(developerId);
    this.move('lenders', developer, cents);
    developer.constructionDebtCents += cents;
  }

  /**
   * 7R.6: construction interest capitalized into the loan. No cash moves: the pro forma's
   * loan already finances the carry, so funding it in cash now would count it twice. The
   * charge raises only the developer's construction debt, which is not a ledger cash
   * balance, so the cash ledger still sums to zero; the interest settles in cash when the
   * loan is repaid.
   */
  chargeDevelopmentInterest(developerId: string, amountCents: number): void {
    const cents = Math.max(0, Math.round(amountCents));
    if (cents <= 0) return;
    const developer = this.developerRecord(developerId);
    developer.constructionDebtCents += cents;
  }

  /**
   * 7R.6: the developer repays drawn principal and capitalized interest to the lenders in
   * cash, drawn out of the cash the draws advanced plus the developer's own funds for the
   * interest. Repaying more than the recorded construction debt is an accounting break,
   * not a clamp: it throws and leaves every balance untouched.
   */
  repayDevelopmentLoan(developerId: string, amountCents: number): void {
    const cents = Math.max(0, Math.round(amountCents));
    if (cents <= 0) return;
    // Look up an existing owner only: registering an unknown developer here would
    // mutate the owner map before the validation below could reject the repayment.
    const developer = this.owners.get(developerId);
    if (!developer) throw new Error(`construction loan repayment of ${cents} cents exceeds ${developerId} construction debt of 0 cents`);
    if (cents > developer.constructionDebtCents) throw new Error(`construction loan repayment of ${cents} cents exceeds ${developerId} construction debt of ${developer.constructionDebtCents} cents`);
    this.move(developer, 'lenders', cents);
    developer.constructionDebtCents -= cents;
  }

  private developerRecord(developerId: string): OwnerRecord {
    if (this.kindOf(developerId) === undefined) this.registerOwner(developerId, 'developer');
    return this.owners.get(developerId)!;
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
      // Construction debt (Save V22) is persisted per owner; a snapshot without it
      // predates the sub-account (V21 and older) and migrates at zero, alongside the
      // zero posted balances its projects restore at. A present value must be a
      // non-negative safe integer number of cents.
      const constructionDebtCents = (raw as unknown as Record<string, unknown>).constructionDebtCents === undefined ? 0 : integer((raw as unknown as Record<string, unknown>).constructionDebtCents, 'construction debt', 0);
      owners.set(raw.ownerId, { ownerId: raw.ownerId, kind: raw.kind, cash: integer(raw.cash, 'cash'), debt: integer(raw.debt, 'debt', 0), constructionDebtCents, purchases: integer(raw.purchases, 'purchases', 0), sales: integer(raw.sales, 'sales', 0) });
    }
    // The households account arrived with the 7R.3/7R.4 markets: a V14 ledger has none and reads as zero.
    const balances = new Map<RealEstateNamedAccount, number>(NAMED_ACCOUNTS.map((name) => [name, integer(name === 'households' ? (snapshot.balances[name] ?? 0) : snapshot.balances[name], `balance ${name}`)]));
    let total = 0;
    for (const value of balances.values()) total += value;
    for (const owner of owners.values()) total += owner.cash;
    if (total !== 0) throw new Error('real estate ledger does not balance');
    // Every candidate value is parsed before any live state is replaced, so a
    // rejected snapshot leaves the ledger exactly as it was.
    const lastPosted = integer(snapshot.lastPostedTransaction, 'lastPostedTransaction', 0);
    const transfers = integer(snapshot.transfers, 'transfers', 0);
    const transferVolume = integer(snapshot.transferVolume, 'transferVolume', 0);
    const transferTaxes = integer(snapshot.transferTaxes, 'transferTaxes', 0);
    this.owners = owners;
    this.balances = balances;
    this.lastPosted = lastPosted;
    this.transfers = transfers;
    this.transferVolume = transferVolume;
    this.transferTaxes = transferTaxes;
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


// ---- 7R.3 rental market and 7R.4 for-sale market.
// Each residential building has a listing. Its landlord posts a rent premium over the
// appraised market rent, which households see when they rank homes, and reprices it
// from realized vacancy. Owners list unsold homes at an asking price built from the
// appraisal, the transaction-based price index and their own premium; buyers offer
// less when many homes are listed, and sellers accept down to their reservation. New
// renters are leases signed and new owner-occupiers are homes sold, so a unit can be
// leased or sold only once. Rent and sale proceeds post to the property ledger.
import { PROPERTY_MARKET_RULES } from '../../data/economy.ts';

const PREMIUM_SCALE = 10_000;
type Listing = { buildingId: string; rentPremium: number; pricePremium: number; rented: number; owned: number; leases: number; sales: number };
/** A cycle's home sales in one building, at a price per home in cents. */
export type HomeSale = Readonly<{ buildingId: string; units: number; pricePerUnit: number }>;
type ComparableSale = { tick: number; buildingId: string; units: number; pricePerUnit: number; appraisalPerUnit: number };
export type PropertyMarketsSnapshot = Readonly<{
  listings: readonly Readonly<Listing>[];
  comparables: readonly Readonly<ComparableSale>[];
  /** Home price index × 10 000. */
  priceIndex: number;
  leasesSigned: number;
  homesSold: number;
  rentCollected: number;
  saleVolume: number;
}>;
export type ListingView = Readonly<{
  buildingId: string;
  rentPremium: number;
  pricePremium: number;
  askingPricePerUnit: number;
  leases: number;
  sales: number;
}>;
export type MarketBuildingInput = Readonly<{
  stock: BuildingUnits;
  /** The rent households currently see: the appraisal times the landlord's premium. */
  postedRent: number;
  /** Purchase price per unit implied by the posted rent. */
  impliedPricePerUnit: number;
  /** The registered owner who collects rent and sale proceeds, if the building is held. */
  ownerId: string | undefined;
}>;

export class PropertyMarkets {
  private listings = new Map<string, Listing>();
  private comparables: ComparableSale[] = [];
  private priceIndex = PREMIUM_SCALE;
  private leasesSigned = 0;
  private homesSold = 0;
  private rentCollected = 0;
  private saleVolume = 0;

  /** Rent premium a building's landlord posts; 1 for a building not yet listed. */
  rentPremium(buildingId: string): number {
    return (this.listings.get(buildingId)?.rentPremium ?? PREMIUM_SCALE) / PREMIUM_SCALE;
  }

  /** One market cycle over every residential building, in building order. */
  clear(buildings: readonly MarketBuildingInput[], tick: number, ledger: RealEstateRegistry): readonly HomeSale[] {
    const rules = PROPERTY_MARKET_RULES;
    const live = new Set<string>();
    const sales: HomeSale[] = [];
    for (const input of [...buildings].sort((a, b) => a.stock.buildingId.localeCompare(b.stock.buildingId))) {
      const { stock } = input;
      live.add(stock.buildingId);
      let listing = this.listings.get(stock.buildingId);
      if (!listing) {
        // First sight: occupancy already in place is not counted as new leases or sales.
        listing = { buildingId: stock.buildingId, rentPremium: PREMIUM_SCALE, pricePremium: PREMIUM_SCALE, rented: stock.states.rented, owned: stock.states.owner_occupied, leases: 0, sales: 0 };
        this.listings.set(stock.buildingId, listing);
        continue;
      }
      const rentPremium = listing.rentPremium / PREMIUM_SCALE;
      const appraisalPerUnit = input.impliedPricePerUnit / Math.max(1e-9, rentPremium);
      // Rental market: realized leases, rent roll and repricing from vacancy.
      const leases = Math.max(0, stock.states.rented - listing.rented);
      listing.leases += leases;
      this.leasesSigned += leases;
      const rent = Math.round(stock.states.rented * input.postedRent * 100);
      if (rent > 0 && input.ownerId) {
        ledger.collectFromHouseholds(input.ownerId, rent);
        this.rentCollected += rent;
      }
      const rentalStock = stock.states.rented + stock.states.listed_for_rent;
      if (rentalStock > 0) {
        const vacancy = stock.states.listed_for_rent / rentalStock;
        let next = rentPremium;
        if (vacancy > rules.rentalVacancyCeiling) next *= 1 - Math.min(rules.maxRepricingStep, (vacancy - rules.rentalVacancyCeiling) * 0.25 + 0.005);
        else if (vacancy < rules.rentalVacancyFloor) next *= 1 + rules.tightMarketRaise;
        listing.rentPremium = Math.round(Math.max(rules.minPremium, Math.min(rules.maxPremium, next)) * PREMIUM_SCALE);
      }
      // For-sale market: homes newly owner-occupied were sold at a negotiated price.
      const sold = Math.max(0, stock.states.owner_occupied - listing.owned);
      const saleStock = stock.states.owner_occupied + stock.states.listed_for_sale;
      const listedShare = saleStock > 0 ? stock.states.listed_for_sale / saleStock : 0;
      const pricePremium = listing.pricePremium / PREMIUM_SCALE;
      const asking = appraisalPerUnit * (this.priceIndex / PREMIUM_SCALE) * pricePremium;
      if (sold > 0) {
        const offer = asking * (1 - rules.offerDiscountPerListedShare * listedShare);
        const price = Math.max(asking * rules.sellerReservationShare, offer);
        const pricePerUnit = Math.round(price * 100);
        const proceeds = pricePerUnit * sold;
        // Only a sale whose proceeds actually move on the ledger is recorded:
        // an ownerless building has no seller to collect (as with rent above),
        // so it feeds no comparable, counter, listing sale or mortgage sale.
        if (input.ownerId && proceeds > 0) {
          ledger.collectFromHouseholds(input.ownerId, proceeds);
          this.comparables.push({ tick, buildingId: stock.buildingId, units: sold, pricePerUnit, appraisalPerUnit: Math.max(1, Math.round(appraisalPerUnit * 100)) });
          if (this.comparables.length > rules.comparablesKept) this.comparables.splice(0, this.comparables.length - rules.comparablesKept);
          listing.sales += sold;
          this.homesSold += sold;
          sales.push(Object.freeze({ buildingId: stock.buildingId, units: sold, pricePerUnit }));
          this.saleVolume += proceeds;
        }
      }
      let nextPrice = pricePremium;
      if (listedShare > rules.saleListingCeiling) nextPrice *= 1 - rules.salePremiumStep;
      else if (stock.states.listed_for_sale === 0 && sold > 0) nextPrice *= 1 + rules.salePremiumStep;
      listing.pricePremium = Math.round(Math.max(rules.minPremium, Math.min(rules.maxPremium, nextPrice)) * PREMIUM_SCALE);
      listing.rented = stock.states.rented;
      listing.owned = stock.states.owner_occupied;
    }
    for (const buildingId of [...this.listings.keys()]) if (!live.has(buildingId)) this.listings.delete(buildingId);
    this.priceIndex = this.computeIndex();
    return sales;
  }

  /**
   * Median sale-to-appraisal ratio of recent comparables. With few sales the index
   * leans on the appraisal (ratio 1), reaching full weight at the comparables threshold.
   */
  private computeIndex(): number {
    const rules = PROPERTY_MARKET_RULES;
    if (this.comparables.length === 0) return PREMIUM_SCALE;
    const ratios = this.comparables.map((sale) => sale.pricePerUnit / sale.appraisalPerUnit).sort((a, b) => a - b);
    const middle = Math.floor(ratios.length / 2);
    const median = ratios.length % 2 === 1 ? ratios[middle]! : (ratios[middle - 1]! + ratios[middle]!) / 2;
    const weight = Math.min(1, this.comparables.length / rules.comparablesForFullWeight);
    const index = Math.max(rules.minPriceIndex, Math.min(rules.maxPriceIndex, weight * median + (1 - weight)));
    return Math.round(index * PREMIUM_SCALE);
  }

  listingView(buildingId: string, impliedPricePerUnit: number): ListingView | undefined {
    const listing = this.listings.get(buildingId);
    if (!listing) return undefined;
    const rentPremium = listing.rentPremium / PREMIUM_SCALE;
    const pricePremium = listing.pricePremium / PREMIUM_SCALE;
    return Object.freeze({ buildingId, rentPremium, pricePremium, askingPricePerUnit: (impliedPricePerUnit / rentPremium) * (this.priceIndex / PREMIUM_SCALE) * pricePremium, leases: listing.leases, sales: listing.sales });
  }

  summary(): Readonly<{ priceIndex: number; averageRentPremium: number; listings: number; comparables: number; leasesSigned: number; homesSold: number; rentCollected: number; saleVolume: number }> {
    const listings = [...this.listings.values()];
    const averageRentPremium = listings.length === 0 ? 1 : listings.reduce((sum, item) => sum + item.rentPremium, 0) / listings.length / PREMIUM_SCALE;
    return Object.freeze({ priceIndex: this.priceIndex / PREMIUM_SCALE, averageRentPremium, listings: listings.length, comparables: this.comparables.length, leasesSigned: this.leasesSigned, homesSold: this.homesSold, rentCollected: this.rentCollected / 100, saleVolume: this.saleVolume / 100 });
  }

  snapshot(): PropertyMarketsSnapshot {
    return {
      listings: [...this.listings.values()].sort((a, b) => a.buildingId.localeCompare(b.buildingId)).map((listing) => ({ ...listing })),
      comparables: this.comparables.map((sale) => ({ ...sale })),
      priceIndex: this.priceIndex,
      leasesSigned: this.leasesSigned,
      homesSold: this.homesSold,
      rentCollected: this.rentCollected,
      saleVolume: this.saleVolume,
    };
  }

  restore(snapshot: PropertyMarketsSnapshot): void {
    const rules = PROPERTY_MARKET_RULES;
    const integer = (value: unknown, label: string, min = 0, max = Number.MAX_SAFE_INTEGER): number => {
      if (typeof value !== 'number' || !Number.isSafeInteger(value) || value < min || value > max) throw new Error(`invalid property markets ${label}`);
      return value;
    };
    if (!snapshot || !Array.isArray(snapshot.listings) || !Array.isArray(snapshot.comparables)) throw new Error('invalid property markets snapshot');
    const premiumMin = Math.round(rules.minPremium * PREMIUM_SCALE);
    const premiumMax = Math.round(rules.maxPremium * PREMIUM_SCALE);
    const listings = new Map<string, Listing>();
    for (const raw of snapshot.listings as readonly Readonly<Listing>[]) {
      if (typeof raw?.buildingId !== 'string' || raw.buildingId.length === 0 || listings.has(raw.buildingId)) throw new Error('invalid property markets listing building');
      listings.set(raw.buildingId, { buildingId: raw.buildingId, rentPremium: integer(raw.rentPremium, 'rent premium', premiumMin, premiumMax), pricePremium: integer(raw.pricePremium, 'price premium', premiumMin, premiumMax), rented: integer(raw.rented, 'rented'), owned: integer(raw.owned, 'owned'), leases: integer(raw.leases, 'leases'), sales: integer(raw.sales, 'sales') });
    }
    if (snapshot.comparables.length > rules.comparablesKept) throw new Error('invalid property markets comparables');
    const comparables = (snapshot.comparables as readonly Readonly<ComparableSale>[]).map((raw) => {
      if (typeof raw?.buildingId !== 'string') throw new Error('invalid property markets comparable');
      return { tick: integer(raw.tick, 'comparable tick'), buildingId: raw.buildingId, units: integer(raw.units, 'comparable units', 1), pricePerUnit: integer(raw.pricePerUnit, 'comparable price'), appraisalPerUnit: integer(raw.appraisalPerUnit, 'comparable appraisal', 1) };
    });
    this.listings = listings;
    this.comparables = comparables;
    this.priceIndex = integer(snapshot.priceIndex, 'price index', Math.round(rules.minPriceIndex * PREMIUM_SCALE), Math.round(rules.maxPriceIndex * PREMIUM_SCALE));
    this.leasesSigned = integer(snapshot.leasesSigned, 'leases signed');
    this.homesSold = integer(snapshot.homesSold, 'homes sold');
    this.rentCollected = integer(snapshot.rentCollected, 'rent collected');
    this.saleVolume = integer(snapshot.saleVolume, 'sale volume');
  }
}

// ---- 7R.5 Mortgages and household finance.
import { MORTGAGE_RULES } from '../../data/economy.ts';
import { HOUSING_BANDS, HOUSING_BAND_PROFILES, type HousingIncomeBand } from '../housing/HousingEconomics.ts';

const RATE_SCALE = 1_000_000;
type Mortgage = { loanId: string; buildingId: string; band: HousingIncomeBand; principal: number; balance: number; rate: number; payment: number; originatedTick: number; monthsPaid: number };
type BandCounts = Record<HousingIncomeBand, number>;
export type MortgageSnapshot = Readonly<{
  loans: readonly Readonly<Mortgage>[];
  nextLoan: number;
  originated: number;
  originatedVolume: number;
  cashPurchases: number;
  rejectedApplications: Readonly<BandCounts>;
  interestPaid: number;
  principalRepaid: number;
  prepaid: number;
}>;
export type MortgageUnderwriting = Readonly<{ qualified: boolean; loan: number; downPayment: number; rate: number; payment: number; carrying: number; debtToIncome: number }>;
export type OwnerCostView = Readonly<{ loans: number; outstanding: number; averageRate: number; financing: number; propertyTax: number; insurance: number; maintenance: number; total: number }>;
const zeroBands = (): BandCounts => ({ lower: 0, middle: 0, upper: 0 });

/** Money in integer cents; yearly rates in parts per million, as stored by MortgageBook. */
type RefinanceQuoteBase = Readonly<{ loanId: string; buildingId: string; balance: number; currentRate: number; currentMonthlyPayment: number }>;
export type MortgageRefinanceOffer = RefinanceQuoteBase & Readonly<{
  eligible: true; newRate: number; newMonthlyPayment: number; payoffMonths: number; interestSaved: number;
}>;
export type MortgageRefinanceQuote = MortgageRefinanceOffer | (RefinanceQuoteBase & Readonly<{ eligible: false; reason: string }>);
export type MortgageRefinanceQuotePage = Readonly<{ total: number; pageCount: number; page: number; quotes: readonly MortgageRefinanceQuote[] }>;
export type MortgageRefinanceResult = Readonly<{ok: true; loanId: string}> | Readonly<{ok: false; reason: string}>;

function mortgageInterest(balance: number, rate: number): number {
  return Math.round((balance * rate) / RATE_SCALE / 12);
}

/** Bounded exact payment projection using the same cent rounding as monthly service. */
function projectMortgage(balance: number, rate: number, payment: number, limit: number, balloon: boolean): { months: number; interest: number } | undefined {
  let totalInterest = 0;
  for (let month = 1; month <= limit; month++) {
    const interest = mortgageInterest(balance, rate);
    const due = balance + interest;
    totalInterest += interest;
    if (!Number.isSafeInteger(due) || !Number.isSafeInteger(totalInterest)) return undefined;
    if ((balloon && month === limit) || payment >= due) return { months: month, interest: totalInterest };
    if (payment <= interest) {
      // A valid grandfathered note may pay interest only until its final settlement.
      if (!balloon || payment < interest) return undefined;
    }
    balance = due - payment;
  }
  return undefined;
}


/** Level monthly payment on a loan, in the loan's units. */
export function amortizedPayment(principal: number, annualRate: number, months: number): number {
  const monthly = annualRate / 12;
  if (monthly === 0) return principal / months;
  const growth = Math.pow(1 + monthly, months);
  return (principal * monthly * growth) / (growth - 1);
}

/** Monthly tax, insurance and maintenance on a home of this price. */
export function carryingCost(price: number): Readonly<{ propertyTax: number; insurance: number; maintenance: number }> {
  return Object.freeze({ propertyTax: (price * MORTGAGE_RULES.propertyTaxRate) / 12, insurance: (price * MORTGAGE_RULES.insuranceRate) / 12, maintenance: (price * MORTGAGE_RULES.maintenanceRate) / 12 });
}

/**
 * Underwrites one household of a band for a home at a price (both in dollars). The loan is the
 * band's target loan-to-value, cut to what the debt-to-income limit allows; the household must
 * cover the rest from savings.
 */
export function underwrite(band: HousingIncomeBand, price: number, marketRate: number): MortgageUnderwriting {
  const rules = MORTGAGE_RULES;
  const income = HOUSING_BAND_PROFILES[band].monthlyIncome;
  const carry = carryingCost(price);
  const carrying = carry.propertyTax + carry.insurance + carry.maintenance;
  const targetLtv = Math.min(rules.maxLoanToValue, rules.targetLoanToValue[band]);
  const rateFor = (ltv: number): number => marketRate + rules.baseSpread + (ltv > rules.highLoanToValue ? rules.highLoanToValueSpread : 0);
  const affordablePayment = Math.max(0, income * rules.maxDebtToIncome - carrying);
  let loan = price * targetLtv;
  let rate = rateFor(targetLtv);
  const unitPayment = amortizedPayment(1, rate, rules.termMonths);
  if (loan * unitPayment > affordablePayment) loan = affordablePayment / unitPayment;
  if (price > 0 && loan / price <= rules.highLoanToValue) rate = rateFor(loan / price);
  loan = Math.max(0, Math.min(loan, affordablePayment / amortizedPayment(1, rate, rules.termMonths)));
  const payment = amortizedPayment(loan, rate, rules.termMonths);
  const downPayment = price - loan;
  const qualified = downPayment <= income * rules.savingsMonths[band] + 1e-9;
  return Object.freeze({ qualified, loan, downPayment, rate, payment, carrying, debtToIncome: (payment + carrying) / income });
}

/**
 * 7R.5 household mortgage book. Each home sale is matched to buyer households by the city's
 * owner mix; a buyer that does not qualify gives way to the next higher band, and a home no band
 * can finance is bought with cash. Lenders fund loans and households repay them monthly through
 * the property ledger, so it still balances. A building keeps no more loans than owner-occupied
 * homes: when owners leave, the newest loans are paid off at resale.
 */
export class MortgageBook {
  private loans: Mortgage[] = [];
  private nextLoan = 1;
  private originated = 0;
  private originatedVolume = 0;
  private cashPurchases = 0;
  private rejected = zeroBands();
  private interestPaid = 0;
  private principalRepaid = 0;
  private prepaid = 0;

  /**
   * One monthly cycle: service existing loans, pay off loans beyond each building's owner-occupied
   * homes, then finance the cycle's sales.
   */
  cycle(input: Readonly<{ tick: number; marketRate: number; sales: readonly HomeSale[]; ownedHomes: ReadonlyMap<string, number>; buyerMix: Readonly<BandCounts>; ledger: RealEstateRegistry }>): void {
    const { ledger } = input;
    for (const loan of this.loans) {
      const interest = mortgageInterest(loan.balance, loan.rate);
      // The last scheduled payment settles whatever cent rounding left on the balance.
      const payment = loan.monthsPaid + 1 >= MORTGAGE_RULES.termMonths ? loan.balance + interest : Math.min(loan.payment, loan.balance + interest);
      const principal = payment - interest;
      ledger.repayLenders(payment);
      loan.balance -= principal;
      loan.monthsPaid += 1;
      this.interestPaid += interest;
      this.principalRepaid += principal;
    }
    this.loans = this.loans.filter((loan) => loan.balance > 0);
    const byBuilding = new Map<string, Mortgage[]>();
    for (const loan of this.loans) byBuilding.set(loan.buildingId, [...(byBuilding.get(loan.buildingId) ?? []), loan]);
    const payOff = new Set<Mortgage>();
    for (const [buildingId, loans] of byBuilding) {
      const excess = loans.length - (input.ownedHomes.get(buildingId) ?? 0);
      if (excess > 0) for (const loan of loans.slice(loans.length - excess)) payOff.add(loan);
    }
    for (const loan of payOff) {
      ledger.repayLenders(loan.balance);
      this.principalRepaid += loan.balance;
      this.prepaid += 1;
    }
    this.loans = this.loans.filter((loan) => !payOff.has(loan));
    for (const sale of [...input.sales].sort((a, b) => a.buildingId.localeCompare(b.buildingId))) {
      const buyers = apportionBands(sale.units, input.buyerMix);
      for (const band of HOUSING_BANDS) for (let i = 0; i < buyers[band]; i++) this.finance(sale, band, input.tick, input.marketRate, ledger);
    }
  }

  private finance(sale: HomeSale, firstBand: HousingIncomeBand, tick: number, marketRate: number, ledger: RealEstateRegistry): void {
    const price = sale.pricePerUnit / 100;
    for (const band of HOUSING_BANDS.slice(HOUSING_BANDS.indexOf(firstBand))) {
      const terms = underwrite(band, price, marketRate);
      if (!terms.qualified) {
        this.rejected[band] += 1;
        continue;
      }
      const principal = Math.round(terms.loan * 100);
      if (principal <= 0) break;
      ledger.lendToHouseholds(principal);
      this.loans.push({ loanId: `mortgage:${this.nextLoan++}`, buildingId: sale.buildingId, band, principal, balance: principal, rate: Math.round(terms.rate * RATE_SCALE), payment: Math.max(1, Math.round(terms.payment * 100)), originatedTick: tick, monthsPaid: 0 });
      this.originated += 1;
      this.originatedVolume += principal;
      return;
    }
    this.cashPurchases += 1;
  }

  /** Available only on an identified live loan, with the same payoff horizon or less. */
  quoteRefinance(buildingId: string, loanId: string, appraisal: number, marketRate: number): MortgageRefinanceQuote | undefined {
    const loan = this.loans.find((item) => item.buildingId === buildingId && item.loanId === loanId);
    return loan ? this.refinanceQuote(loan, appraisal, marketRate) : undefined;
  }

  /** Only the expanded, selected page computes schedules (at most twelve). */
  refinanceQuotePage(buildingId: string, appraisal: number, marketRate: number, requestedPage: number, expanded: boolean): MortgageRefinanceQuotePage {
    const pageSize = 12;
    const loans = this.loans.filter((loan) => loan.buildingId === buildingId);
    const pageCount = Math.max(1, Math.ceil(loans.length / pageSize));
    const page = Number.isSafeInteger(requestedPage) ? Math.min(pageCount - 1, Math.max(0, requestedPage)) : 0;
    return { total: loans.length, pageCount, page, quotes: expanded
      ? loans.slice(page * pageSize, (page + 1) * pageSize)
        .map((loan) => this.refinanceQuote(loan, appraisal, marketRate))
      : [] };
  }

  private refinanceQuote(loan: Mortgage, appraisal: number, marketRate: number): MortgageRefinanceQuote {
    const quote = { loanId: loan.loanId, buildingId: loan.buildingId, balance: loan.balance, currentRate: loan.rate, currentMonthlyPayment: loan.payment };
    const reject = (reason: string): MortgageRefinanceQuote => Object.freeze({ ...quote, eligible: false, reason });
    if (!Number.isFinite(appraisal) || appraisal <= 0 ||
        !Number.isFinite(marketRate) || marketRate <= 0 || marketRate > 1) return reject('Current market appraisal or rate is unavailable.');
    const rules = MORTGAGE_RULES;
    const ltv = loan.balance / 100 / appraisal;
    if (ltv > rules.maxLoanToValue) return reject('Outstanding principal exceeds the loan-to-value limit.');
    const rate = Math.round((marketRate + rules.baseSpread +
      (ltv > rules.highLoanToValue ? rules.highLoanToValueSpread : 0)) * RATE_SCALE);
    if (rate >= loan.rate) return reject('The current market cannot lower this rate.');
    const old = projectMortgage(loan.balance, loan.rate, loan.payment, rules.termMonths - loan.monthsPaid, true);
    if (!old) return reject('The current payoff schedule could not be verified.');

    let low = mortgageInterest(loan.balance, rate) + 1;
    let high = loan.payment - 1;
    if (low > high || !projectMortgage(loan.balance, rate, high, old.months, false))
      return reject('Lower payments would extend the current payoff.');
    while (low < high) {
      const midpoint = low + Math.floor((high - low) / 2);
      if (projectMortgage(loan.balance, rate, midpoint, old.months, false)) high = midpoint;
      else low = midpoint + 1;
    }
    const replacement = projectMortgage(loan.balance, rate, low, old.months, false);
    if (!replacement || replacement.interest >= old.interest) return reject('The replacement would not save interest.');
    const carrying = carryingCost(appraisal);
    if (low / 100 + carrying.propertyTax + carrying.insurance + carrying.maintenance >
        HOUSING_BAND_PROFILES[loan.band].monthlyIncome * rules.maxDebtToIncome + 1e-9)
      return reject('Replacement payment and carrying costs exceed the debt-to-income limit.');
    return Object.freeze({ ...quote, eligible: true, newRate: rate, newMonthlyPayment: low, payoffMonths: replacement.months, interestSaved: old.interest - replacement.interest });
  }

  /**
   * Replace (never extend) the loan using its exact outstanding balance. Gross funding and
   * payoff offset; acquisition, net principal-repaid and prepayment metrics do not count
   * this refinancing as a sale or a release of household debt.
   */
  refinance(expected: MortgageRefinanceOffer, appraisal: number, marketRate: number, tick: number, ledger: RealEstateRegistry): MortgageRefinanceResult {
    const live = this.quoteRefinance(expected.buildingId, expected.loanId, appraisal, marketRate);
    if (!live?.eligible) return { ok: false, reason: live?.reason ?? 'The selected loan is no longer active.' };
    if (live.balance !== expected.balance || live.newRate !== expected.newRate ||
        live.newMonthlyPayment !== expected.newMonthlyPayment || live.payoffMonths !== expected.payoffMonths ||
        live.interestSaved !== expected.interestSaved)
      return { ok: false, reason: 'The quote changed. Review the current terms before refinancing.' };
    const index = this.loans.findIndex((loan) => loan.loanId === live.loanId);
    const previous = this.loans[index];
    if (!previous || !Number.isSafeInteger(tick) || tick < previous.originatedTick || this.nextLoan >= Number.MAX_SAFE_INTEGER ||
        !ledger.settleMortgageRefinance(live.balance))
      return { ok: false, reason: 'The replacement could not be settled safely.' };
    const loanId = `mortgage:${this.nextLoan++}`;
    this.loans.splice(index, 1);
    this.loans.push({ loanId, buildingId: live.buildingId, band: previous.band, principal: live.balance, balance: live.balance, rate: live.newRate, payment: live.newMonthlyPayment, originatedTick: tick, monthsPaid: 0 });
    return { ok: true, loanId };
  }

  /** Current modeled per-home appraisal versus active loans, not a delinquency or foreclosure test. */
  equityExposure(buildingId: string, appraisal: number) {
    const loans = this.loans.filter((loan) => loan.buildingId === buildingId);
    if (loans.length === 0) return Object.freeze({ loans: 0, status: 'no-loans' as const });
    if (!Number.isFinite(appraisal) || appraisal <= 0)
      return Object.freeze({ loans: loans.length, status: 'appraisal-unavailable' as const });
    let outstanding = 0;
    let underwater = 0;
    let aboveUnderwritingLimit = 0;
    for (const loan of loans) {
      const balance = loan.balance / 100;
      outstanding += balance;
      if (balance > appraisal) underwater++;
      if (balance / appraisal > MORTGAGE_RULES.maxLoanToValue) aboveUnderwritingLimit++;
    }
    return Object.freeze({
      status: 'measured' as const, loans: loans.length, appraisal, outstanding,
      estimatedEquity: appraisal * loans.length - outstanding, underwater, aboveUnderwritingLimit,
    });
  }

  /** Monthly owner cost of a building's financed homes, or of an unfinanced home at this price. */
  ownerCost(buildingId: string, pricePerUnit: number): OwnerCostView {
    const loans = this.loans.filter((loan) => loan.buildingId === buildingId);
    const carry = carryingCost(pricePerUnit);
    const financing = loans.length === 0 ? 0 : loans.reduce((sum, loan) => sum + loan.payment, 0) / loans.length / 100;
    const outstanding = loans.reduce((sum, loan) => sum + loan.balance, 0) / 100;
    const averageRate = loans.length === 0 ? 0 : loans.reduce((sum, loan) => sum + loan.rate, 0) / loans.length / RATE_SCALE;
    return Object.freeze({ loans: loans.length, outstanding, averageRate, financing, ...carry, total: financing + carry.propertyTax + carry.insurance + carry.maintenance });
  }

  summary(): Readonly<{ activeLoans: number; outstanding: number; averageRate: number; originated: number; originatedVolume: number; cashPurchases: number; rejectedApplications: Readonly<BandCounts>; interestPaid: number; principalRepaid: number; prepaid: number }> {
    const outstanding = this.loans.reduce((sum, loan) => sum + loan.balance, 0);
    const averageRate = outstanding === 0 ? 0 : this.loans.reduce((sum, loan) => sum + loan.rate * loan.balance, 0) / outstanding / RATE_SCALE;
    return Object.freeze({ activeLoans: this.loans.length, outstanding: outstanding / 100, averageRate, originated: this.originated, originatedVolume: this.originatedVolume / 100, cashPurchases: this.cashPurchases, rejectedApplications: Object.freeze({ ...this.rejected }), interestPaid: this.interestPaid / 100, principalRepaid: this.principalRepaid / 100, prepaid: this.prepaid });
  }

  /** 7R.9: owner-occupants bought out of a building repay every loan on it. Returns the loans repaid. */
  payOffBuilding(buildingId: string, ledger: RealEstateRegistry): number {
    const loans = this.loans.filter((loan) => loan.buildingId === buildingId);
    for (const loan of loans) {
      ledger.repayLenders(loan.balance);
      this.principalRepaid += loan.balance;
      this.prepaid += 1;
    }
    this.loans = this.loans.filter((loan) => loan.buildingId !== buildingId);
    return loans.length;
  }

  /** Total outstanding household mortgage debt, in cents. */
  outstandingCents(): number {
    return this.loans.reduce((sum, loan) => sum + loan.balance, 0);
  }

  snapshot(): MortgageSnapshot {
    return { loans: this.loans.map((loan) => ({ ...loan })), nextLoan: this.nextLoan, originated: this.originated, originatedVolume: this.originatedVolume, cashPurchases: this.cashPurchases, rejectedApplications: { ...this.rejected }, interestPaid: this.interestPaid, principalRepaid: this.principalRepaid, prepaid: this.prepaid };
  }

  restore(snapshot: MortgageSnapshot): void {
    const integer = (value: unknown, label: string, min = 0, max = Number.MAX_SAFE_INTEGER): number => {
      if (typeof value !== 'number' || !Number.isSafeInteger(value) || value < min || value > max) throw new Error(`invalid mortgage ${label}`);
      return value;
    };
    if (!snapshot || !Array.isArray(snapshot.loans) || typeof snapshot.rejectedApplications !== 'object' || snapshot.rejectedApplications === null) throw new Error('invalid mortgage snapshot');
    const nextLoan = integer(snapshot.nextLoan, 'next loan', 1);
    const seen = new Set<string>();
    const loans = (snapshot.loans as readonly Readonly<Mortgage>[]).map((raw) => {
      const match = typeof raw?.loanId === 'string' ? /^mortgage:(\d+)$/.exec(raw.loanId) : null;
      if (!match || seen.has(raw.loanId) || Number(match[1]) >= nextLoan) throw new Error('invalid mortgage loan id');
      seen.add(raw.loanId);
      if (typeof raw.buildingId !== 'string' || raw.buildingId.length === 0) throw new Error('invalid mortgage building');
      if (!HOUSING_BANDS.includes(raw.band)) throw new Error('invalid mortgage band');
      const principal = integer(raw.principal, 'principal', 1);
      const rate = integer(raw.rate, 'rate', 0, RATE_SCALE);
      const payment = integer(raw.payment, 'payment', 1);
      // The level payment underwritten at origination always covers the first month's
      // interest on the principal; a smaller payment would negative-amortize in service
      // (balance grows past principal), so such a loan can only be forged.
      if (payment < Math.round((principal * rate) / RATE_SCALE / 12)) throw new Error('invalid mortgage payment below first-month interest');
      return { loanId: raw.loanId, buildingId: raw.buildingId, band: raw.band, principal, balance: integer(raw.balance, 'balance', 1, principal), rate, payment, originatedTick: integer(raw.originatedTick, 'origination tick'), monthsPaid: integer(raw.monthsPaid, 'months paid', 0, MORTGAGE_RULES.termMonths * 2) };
    });
    const rejected = zeroBands();
    for (const band of HOUSING_BANDS) rejected[band] = integer(snapshot.rejectedApplications[band], `rejections ${band}`);
    this.loans = loans;
    this.nextLoan = nextLoan;
    this.originated = integer(snapshot.originated, 'originated');
    this.originatedVolume = integer(snapshot.originatedVolume, 'originated volume');
    this.cashPurchases = integer(snapshot.cashPurchases, 'cash purchases');
    this.rejected = rejected;
    this.interestPaid = integer(snapshot.interestPaid, 'interest paid');
    this.principalRepaid = integer(snapshot.principalRepaid, 'principal repaid');
    this.prepaid = integer(snapshot.prepaid, 'prepaid');
  }
}

/** Splits buyers across income bands by the city's owner mix, by largest remainder. */
function apportionBands(units: number, mix: Readonly<BandCounts>): BandCounts {
  const result = zeroBands();
  const total = HOUSING_BANDS.reduce((sum, band) => sum + Math.max(0, mix[band]), 0);
  if (units <= 0) return result;
  if (total <= 0) {
    result.middle = units;
    return result;
  }
  const shares = HOUSING_BANDS.map((band, index) => {
    const exact = (Math.max(0, mix[band]) / total) * units;
    return { band, index, floor: Math.floor(exact), rest: exact - Math.floor(exact) };
  });
  let left = units - shares.reduce((sum, item) => sum + item.floor, 0);
  for (const item of shares) result[item.band] = item.floor;
  for (const item of [...shares].sort((a, b) => b.rest - a.rest || a.index - b.index)) {
    if (left <= 0) break;
    result[item.band] += 1;
    left -= 1;
  }
  return result;
}

// ---- 7R.6/7R.7 Developer finance, lenders and contractors.
import { DEVELOPMENT_FINANCE_RULES, type ContractorProfile, type LenderProfile } from '../../data/economy.ts';
import type { DevelopmentAward, DevelopmentFeasibilityResult, PhysicalDevelopmentFeasibilityResult } from './DevelopmentTypes.ts';

/** A development project's pro forma, in dollars. */
export type ProForma = Readonly<{
  landAcquisition: number;
  demolition: number;
  hardCost: number;
  sitePreparation: number;
  softCost: number;
  fees: number;
  interestCarry: number;
  totalCost: number;
  scheduleTicks: number;
  delayTicks: number;
  leaseUpTicks: number;
  netOperatingIncome: number;
  capRate: number;
  value: number;
  loan: number;
  equity: number;
  rate: number;
  debtServiceCoverage: number;
  irr: number;
  equityMultiple: number;
}>;
export type FinancingDecision = Readonly<{ admitted: boolean; reason: 'financed' | 'no-contractor' | 'no-lender' | 'no-equity'; lenderId?: string; contractorId?: string; crews: number; escalation: number; proForma?: ProForma }>;
type Project = { awardId: string; buildingId: string; developerId: string; lenderId: string; contractorId: string; crews: number; startTick: number; completionTick: number; escalation: number; proForma: Record<keyof ProForma, number>; postedDrawCents: number; postedInterestCents: number };
export type DevelopmentFinanceSnapshot = Readonly<{
  projects: readonly Readonly<Project>[];
  admitted: number;
  completed: number;
  cancelled: number;
  deferredForContractors: number;
  refusedFinancing: number;
  refusedEquity: number;
}>;
export type DevelopmentFinanceInput = Readonly<{
  award: DevelopmentAward;
  opportunity: DevelopmentFeasibilityResult;
  constructionTicks: number;
  marketRate: number;
  developerLeverage: number;
  developerCapital: number;
}>;
const PRO_FORMA_KEYS: readonly (keyof ProForma)[] = Object.freeze(['landAcquisition', 'demolition', 'hardCost', 'sitePreparation', 'softCost', 'fees', 'interestCarry', 'totalCost', 'scheduleTicks', 'delayTicks', 'leaseUpTicks', 'netOperatingIncome', 'capRate', 'value', 'loan', 'equity', 'rate', 'debtServiceCoverage', 'irr', 'equityMultiple']);

/** Crews a project of this hard cost occupies, within what the largest contractor fields. */
export function crewsFor(hardCost: number): number {
  const largest = Math.max(...DEVELOPMENT_FINANCE_RULES.contractors.map((contractor) => contractor.crews));
  return Math.max(1, Math.min(largest, Math.ceil(hardCost / DEVELOPMENT_FINANCE_RULES.crewValue)));
}

/** Labor and material escalation, and the share of schedule lost, at a city-wide crew use. */
export function constructionBoom(utilization: number): Readonly<{ escalation: number; delayShare: number }> {
  const rules = DEVELOPMENT_FINANCE_RULES;
  const pressure = Math.max(0, Math.min(1, (utilization - rules.boomThreshold) / (1 - rules.boomThreshold)));
  return Object.freeze({ escalation: rules.maxEscalation * pressure * pressure, delayShare: rules.maxDelayShare * pressure });
}

/**
 * Builds a project's pro forma for a contractor bid and a lender's terms. The developer borrows
 * its leverage on cost, cut to the lender's loan-to-cost limit.
 */
export function proForma(input: DevelopmentFinanceInput, contractor: ContractorProfile, escalation: number, delayShare: number, lender: LenderProfile, stretch = false): ProForma {
  const rules = DEVELOPMENT_FINANCE_RULES;
  const physical = input.opportunity as Partial<PhysicalDevelopmentFeasibilityResult>;
  const hardCost = input.opportunity.hardConstructionCost * (1 + contractor.markup) * (1 + escalation);
  const delayTicks = Math.round(input.constructionTicks * delayShare);
  const scheduleTicks = input.constructionTicks + delayTicks;
  const landAcquisition = input.opportunity.landValue;
  const demolition = (physical.demolitionCost ?? 0) + (physical.relocationCost ?? 0);
  const sitePreparation = input.opportunity.sitePreparationCost;
  const softCost = input.opportunity.softCosts;
  const fees = hardCost * rules.permitFeeRate;
  const rate = input.marketRate + lender.spread;
  const beforeCarry = landAcquisition + demolition + hardCost + sitePreparation + softCost + fees;
  // A stretch loan lends up to the lender's own limit when the developer is short of equity.
  const leverage = stretch ? lender.maxLoanToCost : Math.min(input.developerLeverage, lender.maxLoanToCost);
  // Carry is itself financed: solve total = beforeCarry + loan * rate * years * draw, loan = leverage * total.
  const carryFactor = rate * (scheduleTicks / rules.ticksPerYear) * rules.averageDrawShare;
  const totalCost = beforeCarry / Math.max(1e-9, 1 - leverage * carryFactor);
  const loan = totalCost * leverage;
  const interestCarry = loan * carryFactor;
  const equity = totalCost - loan;
  const annualDebtService = amortizedPayment(loan, rate, rules.amortizationYears * 12) * 12;
  const debtServiceCoverage = annualDebtService > 0 ? input.opportunity.netOperatingIncome / annualDebtService : Number.POSITIVE_INFINITY;
  const value = input.opportunity.stabilizedValue;
  const equityMultiple = equity > 0 ? Math.max(0, value - loan) / equity : 0;
  const years = (scheduleTicks + rules.leaseUpTicks) / rules.ticksPerYear;
  const irr = equityMultiple > 0 ? Math.pow(equityMultiple, 1 / Math.max(1e-9, years)) - 1 : -1;
  return Object.freeze({ landAcquisition, demolition, hardCost, sitePreparation, softCost, fees, interestCarry, totalCost, scheduleTicks, delayTicks, leaseUpTicks: rules.leaseUpTicks, netOperatingIncome: input.opportunity.netOperatingIncome, capRate: input.opportunity.capRate, value, loan, equity, rate, debtServiceCoverage: Math.min(debtServiceCoverage, 999), irr, equityMultiple });
}

/**
 * Completion targets in integer cents: the loan and its carry are each rounded to cents
 * first, and the cash draws are the loan cents net of the carry cents. Splitting the
 * already-rounded loan cents — rather than rounding each dollar curve separately — makes
 * completion debt equal round(loan × 100) exactly for every loan/carry pair; rounding
 * (loan − carry) and carry separately can be a cent out (loan 10.004, carry 9.996 would
 * post 1 + 1000 = 1001 cents against a 1000-cent loan). Save hydration rejects any posted
 * balance above its completion target.
 */
export function developmentPostedTargetsCents(proForma: Readonly<Pick<ProForma, 'loan' | 'interestCarry'>>): Readonly<{ drawCents: number; interestCents: number }> {
  const loanCents = Math.max(0, Math.round(proForma.loan * 100));
  const interestCents = Math.min(loanCents, Math.max(0, Math.round(proForma.interestCarry * 100)));
  return Object.freeze({ drawCents: loanCents - interestCents, interestCents });
}

/**
 * Posted draw and interest targets at a tick, in integer cents: the completion targets
 * scaled by the elapsed fraction (draws linearly, interest with its square). Targets
 * never fall as the tick advances, so a genuine posted balance is never above the
 * target at any later tick; Save V22 hydration checks balances against the target at
 * the most recent registry pass.
 */
export function developmentPostedCentsAt(proForma: Readonly<Pick<ProForma, 'loan' | 'interestCarry' | 'scheduleTicks'>>, startTick: number, tick: number): Readonly<{ drawCents: number; interestCents: number }> {
  const schedule = proForma.scheduleTicks;
  const fraction = schedule <= 0 ? (tick >= startTick ? 1 : 0) : Math.max(0, Math.min(1, (tick - startTick) / schedule));
  const targets = developmentPostedTargetsCents(proForma);
  return Object.freeze({ drawCents: Math.round(targets.drawCents * fraction), interestCents: Math.round(targets.interestCents * fraction * fraction) });
}

/**
 * Cash principal drawn by a tick, in cents. The pro forma loan already includes the interest
 * carry (loan = leverage × totalCost, and totalCost includes the carry), so the cash draws
 * fund only the loan net of the carry, linearly over the build; the carry itself arrives as
 * capitalized interest below and is settled in cash at repayment. The draw target is the
 * rounded draw balance scaled by the elapsed fraction: a non-negative constant times a
 * fraction that never falls, rounded — so it is non-negative and non-decreasing in the tick
 * for every carry share, including carries above half the loan, where a total-minus-interest
 * curve could turn down. Total debt at completion is therefore the pro forma loan exactly.
 */
function drawnCentsAt(project: Project, tick: number): number {
  return developmentPostedCentsAt(project.proForma, project.startTick, tick).drawCents;
}

/**
 * Interest accrued by a tick, in cents. Interest rides on the drawn balance, so it accrues
 * with the square of the elapsed fraction and reaches the pro forma's interest carry exactly
 * at completion, matching the half-drawn average the carry was priced on. Like the draw
 * target it is a rounded non-negative constant times a non-decreasing fraction.
 */
function interestCentsAt(project: Project, tick: number): number {
  return developmentPostedCentsAt(project.proForma, project.startTick, tick).interestCents;
}

/**
 * 7R.6/7R.7 development finance book. Every developer award needs a contractor with free crews
 * and a lender whose loan-to-cost, coverage and exposure limits it meets; the developer covers
 * the remaining equity. Projects that fail are deferred or refused, and the developer recovers
 * its capital in full. A construction boom raises hard costs and stretches schedules, which the
 * pro forma prices in. Crews free up at completion; loans are repaid when the developer's
 * commitment is released.
 *
 * On the live core every registry pass advances the book into the property ledger: cash
 * draws move lenders-to-developer and interest capitalizes into the developer's
 * construction debt with no cash movement. Each project persists the cents actually
 * posted (`postedDrawCents`,
 * `postedInterestCents`, Save V22); a pass posts only target less posted, so it is
 * idempotent at any tick alignment, projects loaded mid-build from older saves catch up
 * exactly once from zero, and closing a project repays exactly what was posted to it.
 */
export class DevelopmentFinanceBook {
  private projects = new Map<string, Project>();
  private admitted = 0;
  private completed = 0;
  private cancelled = 0;
  private deferredForContractors = 0;
  private refusedFinancing = 0;
  private refusedEquity = 0;

  /** Crews building at this tick, per contractor. */
  crewsInUse(tick: number): Map<string, number> {
    const used = new Map<string, number>(DEVELOPMENT_FINANCE_RULES.contractors.map((contractor) => [contractor.id, 0]));
    for (const project of this.projects.values()) if (project.completionTick > tick) used.set(project.contractorId, (used.get(project.contractorId) ?? 0) + project.crews);
    return used;
  }

  /** Outstanding construction loans per lender, in dollars. */
  lenderExposure(): Map<string, number> {
    const exposure = new Map<string, number>(DEVELOPMENT_FINANCE_RULES.lenders.map((lender) => [lender.id, 0]));
    for (const project of this.projects.values()) exposure.set(project.lenderId, (exposure.get(project.lenderId) ?? 0) + project.proForma.loan);
    return exposure;
  }

  /** Underwrites one award at a tick; an admitted award becomes a tracked project. */
  underwrite(input: DevelopmentFinanceInput): FinancingDecision {
    const rules = DEVELOPMENT_FINANCE_RULES;
    const tick = input.award.awardTick;
    const used = this.crewsInUse(tick);
    const capacity = rules.contractors.reduce((sum, contractor) => sum + contractor.crews, 0);
    const busy = [...used.values()].reduce((sum, crews) => sum + crews, 0);
    const crews = crewsFor(input.opportunity.hardConstructionCost);
    const boom = constructionBoom((busy + crews) / capacity);
    const contractor = [...rules.contractors]
      .filter((item) => item.crews - (used.get(item.id) ?? 0) >= crews)
      .sort((a, b) => a.markup - b.markup || a.id.localeCompare(b.id))[0];
    if (!contractor) {
      this.deferredForContractors += 1;
      return Object.freeze({ admitted: false, reason: 'no-contractor', crews, escalation: boom.escalation });
    }
    const exposure = this.lenderExposure();
    let refusedForEquity = false;
    for (const lender of [...rules.lenders].sort((a, b) => a.spread - b.spread || a.id.localeCompare(b.id))) {
      let terms = proForma(input, contractor, boom.escalation, boom.delayShare, lender);
      if (terms.equity - input.award.requiredEquity > input.developerCapital) terms = proForma(input, contractor, boom.escalation, boom.delayShare, lender, true);
      if (terms.debtServiceCoverage < lender.minDebtServiceCoverage) continue;
      if ((exposure.get(lender.id) ?? 0) + terms.loan > lender.maxExposure) continue;
      // The developer already set aside the V7 equity; any more must come from free capital.
      if (terms.equity - input.award.requiredEquity > input.developerCapital) {
        refusedForEquity = true;
        continue;
      }
      this.projects.set(input.award.awardId, { awardId: input.award.awardId, buildingId: input.award.buildingId, developerId: input.award.developerId, lenderId: lender.id, contractorId: contractor.id, crews, startTick: tick, completionTick: tick + terms.scheduleTicks, escalation: boom.escalation, proForma: { ...terms }, postedDrawCents: 0, postedInterestCents: 0 });
      this.admitted += 1;
      return Object.freeze({ admitted: true, reason: 'financed', lenderId: lender.id, contractorId: contractor.id, crews, escalation: boom.escalation, proForma: terms });
    }
    if (refusedForEquity) this.refusedEquity += 1;
    else this.refusedFinancing += 1;
    return Object.freeze({ admitted: false, reason: refusedForEquity ? 'no-equity' : 'no-lender', contractorId: contractor.id, crews, escalation: boom.escalation });
  }

  /**
   * One registry pass of construction finance: for each live project, in award order, post
   * the draw and interest targets at this tick less what was already posted, and record the
   * new posted balances. Posting is the difference from persisted state, not from an assumed
   * previous pass, so repeating a tick posts nothing and misaligned ticks simply catch up
   * to their target. Projects that are no longer live are not advanced; on the live core
   * they have already been settled and removed when their commitment left the market, so
   * no posting can land on a released project.
   */
  advance(tick: number, ledger: RealEstateRegistry, liveAwardIds: ReadonlySet<string>): void {
    for (const project of [...this.projects.values()].sort((a, b) => a.awardId.localeCompare(b.awardId))) {
      if (!liveAwardIds.has(project.awardId)) continue;
      const drawTarget = drawnCentsAt(project, tick);
      const drawDelta = drawTarget - project.postedDrawCents;
      if (drawDelta > 0) {
        ledger.drawDevelopmentLoan(project.developerId, drawDelta);
        project.postedDrawCents = drawTarget;
      }
      const interestTarget = interestCentsAt(project, tick);
      const interestDelta = interestTarget - project.postedInterestCents;
      if (interestDelta > 0) {
        ledger.chargeDevelopmentInterest(project.developerId, interestDelta);
        project.postedInterestCents = interestTarget;
      }
    }
  }

  /** Posted draws plus posted capitalized interest over every tracked project, in cents. */
  outstandingCents(): number {
    let total = 0;
    for (const project of this.projects.values()) total += project.postedDrawCents + project.postedInterestCents;
    return total;
  }

  /**
   * Settles one project at the moment its developer commitment is released or cancelled:
   * repays exactly the balances posted to it through the ledger — never a recomputed
   * cumulative figure, so a project loaded mid-build repays only what this ledger
   * actually advanced it — then removes the project and counts it completed when the
   * settlement tick reaches the lender finish unless a bulldoze removed a building
   * still physically under construction. The repayment runs first, so a rejected
   * repayment leaves the project tracked. Equity holds do not infer occupancy. Returns
   * false when no project is tracked for the award (a commitment cancelled before
   * financing closed has nothing to settle).
   */
  settleProject(awardId: string, tick: number, ledger: RealEstateRegistry, incompleteConstruction = false): boolean {
    const project = this.projects.get(awardId);
    if (!project) return false;
    ledger.repayDevelopmentLoan(project.developerId, project.postedDrawCents + project.postedInterestCents);
    if (!incompleteConstruction && tick >= project.completionTick) this.completed += 1;
    else this.cancelled += 1;
    this.projects.delete(awardId);
    return true;
  }

  /**
   * Closes projects whose developer commitment has been released or cancelled. Projects are
   * keyed by award id, which a commitment keeps across saves even when its building id is
   * re-projected onto the legacy building. With a ledger, each closing project repays
   * exactly the balances posted to it — never a recomputed cumulative figure — so a project
   * loaded mid-build repays only what this ledger actually advanced it. On the live core
   * commitments settle their projects at release time (see `settleProject`), so this
   * registry-pass sweep normally finds nothing left to close.
   */
  reconcile(liveAwardIds: ReadonlySet<string>, tick: number, ledger?: RealEstateRegistry): void {
    for (const [awardId, project] of [...this.projects].sort(([a], [b]) => a.localeCompare(b))) {
      if (liveAwardIds.has(awardId)) continue;
      if (ledger) this.settleProject(awardId, tick, ledger);
      else {
        if (tick >= project.completionTick) this.completed += 1;
        else this.cancelled += 1;
        this.projects.delete(awardId);
      }
    }
  }

  project(awardId: string): Readonly<{ lenderId: string; contractorId: string; crews: number; escalation: number; completionTick: number; proForma: ProForma }> | undefined {
    const project = this.projects.get(awardId);
    return project ? Object.freeze({ lenderId: project.lenderId, contractorId: project.contractorId, crews: project.crews, escalation: project.escalation, completionTick: project.completionTick, proForma: Object.freeze({ ...project.proForma }) as ProForma }) : undefined;
  }

  summary(tick: number): Readonly<{ activeProjects: number; constructionLoans: number; crewsInUse: number; crewCapacity: number; escalation: number; admitted: number; completed: number; cancelled: number; deferredForContractors: number; refusedFinancing: number; refusedEquity: number }> {
    const crewCapacity = DEVELOPMENT_FINANCE_RULES.contractors.reduce((sum, contractor) => sum + contractor.crews, 0);
    const crewsInUse = [...this.crewsInUse(tick).values()].reduce((sum, crews) => sum + crews, 0);
    const constructionLoans = [...this.lenderExposure().values()].reduce((sum, loan) => sum + loan, 0);
    return Object.freeze({ activeProjects: this.projects.size, constructionLoans, crewsInUse, crewCapacity, escalation: constructionBoom(crewsInUse / crewCapacity).escalation, admitted: this.admitted, completed: this.completed, cancelled: this.cancelled, deferredForContractors: this.deferredForContractors, refusedFinancing: this.refusedFinancing, refusedEquity: this.refusedEquity });
  }

  snapshot(): DevelopmentFinanceSnapshot {
    return {
      projects: [...this.projects.values()].sort((a, b) => a.awardId.localeCompare(b.awardId)).map((project) => ({ ...project, proForma: { ...project.proForma } })),
      admitted: this.admitted,
      completed: this.completed,
      cancelled: this.cancelled,
      deferredForContractors: this.deferredForContractors,
      refusedFinancing: this.refusedFinancing,
      refusedEquity: this.refusedEquity,
    };
  }

  restore(snapshot: DevelopmentFinanceSnapshot): void {
    const rules = DEVELOPMENT_FINANCE_RULES;
    const count = (value: unknown, label: string, min = 0): number => {
      if (typeof value !== 'number' || !Number.isSafeInteger(value) || value < min) throw new Error(`invalid development finance ${label}`);
      return value;
    };
    if (!snapshot || !Array.isArray(snapshot.projects)) throw new Error('invalid development finance snapshot');
    const lenders = new Set(rules.lenders.map((lender) => lender.id));
    const contractors = new Map(rules.contractors.map((contractor) => [contractor.id, contractor] as const));
    const projects = new Map<string, Project>();
    for (const raw of snapshot.projects as readonly Readonly<Project>[]) {
      if (typeof raw?.awardId !== 'string' || raw.awardId.length === 0 || projects.has(raw.awardId)) throw new Error('invalid development finance project award');
      if (typeof raw.buildingId !== 'string' || typeof raw.developerId !== 'string') throw new Error('invalid development finance project building');
      if (!lenders.has(raw.lenderId)) throw new Error('invalid development finance lender');
      const contractor = contractors.get(raw.contractorId);
      if (!contractor) throw new Error('invalid development finance contractor');
      const crews = count(raw.crews, 'crews', 1);
      if (crews > contractor.crews) throw new Error('invalid development finance crews');
      const startTick = count(raw.startTick, 'start tick');
      const completionTick = count(raw.completionTick, 'completion tick', startTick);
      if (typeof raw.escalation !== 'number' || !(raw.escalation >= 0 && raw.escalation <= rules.maxEscalation)) throw new Error('invalid development finance escalation');
      if (!raw.proForma || typeof raw.proForma !== 'object') throw new Error('invalid development finance pro forma');
      const terms = {} as Record<keyof ProForma, number>;
      for (const key of PRO_FORMA_KEYS) {
        const value = (raw.proForma as Record<string, unknown>)[key];
        if (typeof value !== 'number' || !Number.isFinite(value)) throw new Error(`invalid development finance pro forma ${key}`);
        terms[key] = value;
      }
      if (terms.loan < 0 || terms.loan > terms.totalCost || terms.interestCarry < 0 || terms.interestCarry > terms.loan) throw new Error('invalid development finance loan');
      // Posted balances (Save V22) are what the ledger was actually advanced. A snapshot
      // without them predates the posting (V21 and older) and migrates at zero, so the
      // first pass after load posts the catch-up exactly once. A present balance must be
      // a non-negative safe integer no greater than its completion target.
      const targets = developmentPostedTargetsCents(terms);
      const postedBalance = (value: unknown, label: string, target: number): number => {
        if (value === undefined) return 0;
        if (typeof value !== 'number' || !Number.isSafeInteger(value) || value < 0 || value > target) throw new Error(`invalid development finance posted ${label}`);
        return value;
      };
      const postedDrawCents = postedBalance((raw as unknown as Record<string, unknown>).postedDrawCents, 'draw balance', targets.drawCents);
      const postedInterestCents = postedBalance((raw as unknown as Record<string, unknown>).postedInterestCents, 'interest balance', targets.interestCents);
      projects.set(raw.awardId, { awardId: raw.awardId, buildingId: raw.buildingId, developerId: raw.developerId, lenderId: raw.lenderId, contractorId: raw.contractorId, crews, startTick, completionTick, escalation: raw.escalation, proForma: terms, postedDrawCents, postedInterestCents });
    }
    // Aggregate caps no live admission sequence can exceed. Crews are checked per start
    // tick over the projects then under way, because underwrite admits only with free
    // crews; projects whose intervals do not overlap may sum past a cap while coexisting
    // in one snapshot. Exposure sums every project, as underwrite checks it. The limit
    // carries a sub-cent tolerance for float summation order.
    for (const [contractorId, contractor] of contractors) {
      const own = [...projects.values()].filter((project) => project.contractorId === contractorId);
      const starts = [...new Set(own.map((project) => project.startTick))].sort((a, b) => a - b);
      for (const tick of starts) {
        const inUse = own.reduce((sum, project) => sum + (project.startTick <= tick && tick < project.completionTick ? project.crews : 0), 0);
        if (inUse > contractor.crews) throw new Error('invalid development finance crews exceed contractor capacity');
      }
    }
    const exposure = new Map<string, number>(rules.lenders.map((lender) => [lender.id, 0]));
    for (const project of projects.values()) exposure.set(project.lenderId, (exposure.get(project.lenderId) ?? 0) + project.proForma.loan);
    for (const lender of rules.lenders) if ((exposure.get(lender.id) ?? 0) > lender.maxExposure + 1e-6) throw new Error('invalid development finance lender exposure exceeds limit');
    const admitted = count(snapshot.admitted, 'admitted');
    const completed = count(snapshot.completed, 'completed');
    const cancelled = count(snapshot.cancelled, 'cancelled');
    const deferredForContractors = count(snapshot.deferredForContractors, 'deferrals');
    const refusedFinancing = count(snapshot.refusedFinancing, 'refusals');
    const refusedEquity = count(snapshot.refusedEquity, 'equity refusals');
    if (completed + cancelled + projects.size > admitted) throw new Error('invalid development finance counts');
    this.projects = projects;
    this.admitted = admitted;
    this.completed = completed;
    this.cancelled = cancelled;
    this.deferredForContractors = deferredForContractors;
    this.refusedFinancing = refusedFinancing;
    this.refusedEquity = refusedEquity;
  }

}

// ---- 7R.8 Planning and approval.
import { PLANNING_RULES, PLANNING_STAGES, type PlanningStage } from '../../data/economy.ts';
import type { ZoneType } from '../core/types.ts';

const INTENSITY_ORDER: readonly BuildingIntensity[] = Object.freeze(['low', 'medium', 'high']);
type Entitlement = { key: string; lotId: string; definitionId: string; zone: ZoneType; variance: boolean; filedTick: number; zoningTick: number; reviewTick: number; permitTick: number; expiresTick: number };
type Approval = { awardId: string; key: string; variance: boolean; filedTick: number; permitTick: number; startTick: number };
export type PlanningSnapshot = Readonly<{
  entitlements: readonly Readonly<Entitlement>[];
  approvals: readonly Readonly<Approval>[];
  filed: number;
  variances: number;
  expired: number;
  started: number;
  financingFailed: number;
}>;
export type PlanningApplication = Readonly<{ lotId: string; definitionId: string; zone: ZoneType; intensity: BuildingIntensity; tick: number; densityBonus: boolean; permittingReduction: number }>;
export type EntitlementView = Readonly<{ key: string; lotId: string; definitionId: string; stage: PlanningStage; variance: boolean; filedTick: number; permitTick: number; expiresTick: number }>;

/** The entitlement key: approvals run with the land and the building type, not the developer. */
export function entitlementKey(lotId: string, definitionId: string): string {
  return `${lotId}|${definitionId}`;
}

/** Whether a building needs a variance hearing in its zone. */
export function needsVariance(zone: ZoneType, intensity: BuildingIntensity, densityBonus: boolean): boolean {
  if (zone === 'residential' && densityBonus) return false;
  return INTENSITY_ORDER.indexOf(intensity) > INTENSITY_ORDER.indexOf(PLANNING_RULES.byRightIntensity[zone]);
}

/**
 * 7R.8 planning pipeline. A developer award without an entitlement files an application and
 * waits; the application passes concept, a zoning check or variance hearing, planning review
 * and permit on a schedule fixed when it is filed. Once permitted, the next award for the same
 * lot and building type goes to financing close, and construction starts only if it is
 * financed. Permits lapse after their validity.
 */
export class PlanningPipeline {
  private entitlements = new Map<string, Entitlement>();
  private approvals = new Map<string, Approval>();
  private filed = 0;
  private variances = 0;
  private expired = 0;
  private started = 0;
  private financingFailed = 0;

  /** Files an application, scheduling every stage from the policy in force today. */
  file(application: PlanningApplication): EntitlementView {
    const rules = PLANNING_RULES;
    const key = entitlementKey(application.lotId, application.definitionId);
    const existing = this.entitlements.get(key);
    if (existing) return this.view(existing, application.tick);
    const variance = needsVariance(application.zone, application.intensity, application.densityBonus);
    const faster = 1 - Math.max(0, Math.min(0.5, application.permittingReduction));
    const zoningTick = application.tick + rules.conceptTicks + (variance ? rules.varianceTicks : rules.zoningTicks);
    const administrative = !variance && application.intensity === 'low';
    const reviewTick = zoningTick + (administrative ? 0 : Math.round(rules.reviewTicks * faster));
    const permitTick = reviewTick + Math.round(rules.permitTicks * faster);
    const entitlement: Entitlement = { key, lotId: application.lotId, definitionId: application.definitionId, zone: application.zone, variance, filedTick: application.tick, zoningTick, reviewTick, permitTick, expiresTick: permitTick + rules.permitValidTicks };
    this.entitlements.set(key, entitlement);
    this.filed += 1;
    if (variance) this.variances += 1;
    return this.view(entitlement, application.tick);
  }

  /** Lapses permits whose validity has run out. */
  sweep(tick: number): void {
    for (const [key, entitlement] of [...this.entitlements].sort(([a], [b]) => a.localeCompare(b))) {
      if (tick < entitlement.expiresTick) continue;
      this.entitlements.delete(key);
      this.expired += 1;
    }
  }

  entitlement(lotId: string, definitionId: string, tick: number): EntitlementView | undefined {
    const entitlement = this.entitlements.get(entitlementKey(lotId, definitionId));
    return entitlement ? this.view(entitlement, tick) : undefined;
  }

  /** Financing closed: construction starts and the entitlement is used. */
  startConstruction(lotId: string, definitionId: string, awardId: string, tick: number): void {
    const key = entitlementKey(lotId, definitionId);
    const entitlement = this.entitlements.get(key);
    if (!entitlement || tick < entitlement.permitTick) throw new Error(`no issued permit for ${key}`);
    this.entitlements.delete(key);
    this.approvals.set(awardId, { awardId, key, variance: entitlement.variance, filedTick: entitlement.filedTick, permitTick: entitlement.permitTick, startTick: tick });
    this.started += 1;
  }

  /** Financing did not close; the permit stays valid for a later award. */
  recordFinancingFailure(): void {
    this.financingFailed += 1;
  }

  /** Forgets approvals whose development has been released or cancelled. */
  reconcile(liveAwardIds: ReadonlySet<string>): void {
    for (const awardId of [...this.approvals.keys()].sort()) if (!liveAwardIds.has(awardId)) this.approvals.delete(awardId);
  }

  approval(awardId: string): Readonly<Approval> | undefined {
    const approval = this.approvals.get(awardId);
    return approval ? Object.freeze({ ...approval }) : undefined;
  }

  private view(entitlement: Entitlement, tick: number): EntitlementView {
    return Object.freeze({ key: entitlement.key, lotId: entitlement.lotId, definitionId: entitlement.definitionId, stage: stageAt(entitlement, tick), variance: entitlement.variance, filedTick: entitlement.filedTick, permitTick: entitlement.permitTick, expiresTick: entitlement.expiresTick });
  }

  summary(tick: number): Readonly<{ applications: number; byStage: Readonly<Record<PlanningStage, number>>; filed: number; variances: number; expired: number; started: number; financingFailed: number }> {
    const byStage = Object.fromEntries(PLANNING_STAGES.map((stage) => [stage, 0])) as Record<PlanningStage, number>;
    for (const entitlement of this.entitlements.values()) byStage[stageAt(entitlement, tick)] += 1;
    return Object.freeze({ applications: this.entitlements.size, byStage: Object.freeze(byStage), filed: this.filed, variances: this.variances, expired: this.expired, started: this.started, financingFailed: this.financingFailed });
  }

  snapshot(): PlanningSnapshot {
    return {
      entitlements: [...this.entitlements.values()].sort((a, b) => a.key.localeCompare(b.key)).map((item) => ({ ...item })),
      approvals: [...this.approvals.values()].sort((a, b) => a.awardId.localeCompare(b.awardId)).map((item) => ({ ...item })),
      filed: this.filed,
      variances: this.variances,
      expired: this.expired,
      started: this.started,
      financingFailed: this.financingFailed,
    };
  }

  restore(snapshot: PlanningSnapshot): void {
    const count = (value: unknown, label: string, min = 0): number => {
      if (typeof value !== 'number' || !Number.isSafeInteger(value) || value < min) throw new Error(`invalid planning ${label}`);
      return value;
    };
    if (!snapshot || !Array.isArray(snapshot.entitlements) || !Array.isArray(snapshot.approvals)) throw new Error('invalid planning snapshot');
    const entitlements = new Map<string, Entitlement>();
    for (const raw of snapshot.entitlements as readonly Readonly<Entitlement>[]) {
      if (typeof raw?.lotId !== 'string' || typeof raw.definitionId !== 'string' || raw.key !== entitlementKey(raw.lotId, raw.definitionId) || entitlements.has(raw.key)) throw new Error('invalid planning entitlement key');
      if (raw.zone !== 'residential' && raw.zone !== 'commercial' && raw.zone !== 'industrial') throw new Error('invalid planning zone');
      if (typeof raw.variance !== 'boolean') throw new Error('invalid planning variance');
      const filedTick = count(raw.filedTick, 'filed tick');
      const zoningTick = count(raw.zoningTick, 'zoning tick', filedTick);
      const reviewTick = count(raw.reviewTick, 'review tick', zoningTick);
      const permitTick = count(raw.permitTick, 'permit tick', reviewTick);
      const expiresTick = count(raw.expiresTick, 'expiry tick', permitTick);
      entitlements.set(raw.key, { key: raw.key, lotId: raw.lotId, definitionId: raw.definitionId, zone: raw.zone, variance: raw.variance, filedTick, zoningTick, reviewTick, permitTick, expiresTick });
    }
    const approvals = new Map<string, Approval>();
    for (const raw of snapshot.approvals as readonly Readonly<Approval>[]) {
      if (typeof raw?.awardId !== 'string' || raw.awardId.length === 0 || approvals.has(raw.awardId) || typeof raw.key !== 'string' || typeof raw.variance !== 'boolean') throw new Error('invalid planning approval');
      const filedTick = count(raw.filedTick, 'approval filed tick');
      const permitTick = count(raw.permitTick, 'approval permit tick', filedTick);
      approvals.set(raw.awardId, { awardId: raw.awardId, key: raw.key, variance: raw.variance, filedTick, permitTick, startTick: count(raw.startTick, 'approval start tick', permitTick) });
    }
    this.entitlements = entitlements;
    this.approvals = approvals;
    this.filed = count(snapshot.filed, 'filed');
    this.variances = count(snapshot.variances, 'variances');
    this.expired = count(snapshot.expired, 'expired');
    this.started = count(snapshot.started, 'started');
    this.financingFailed = count(snapshot.financingFailed, 'financing failures');
    if (this.variances > this.filed || this.started + this.expired + this.entitlements.size > this.filed) throw new Error('invalid planning counts');
  }
}

function stageAt(entitlement: Entitlement, tick: number): PlanningStage {
  if (tick < entitlement.filedTick + PLANNING_RULES.conceptTicks) return 'concept';
  if (tick < entitlement.zoningTick) return entitlement.variance ? 'variance' : 'zoning';
  if (tick < entitlement.reviewTick) return 'planning-review';
  if (tick < entitlement.permitTick) return 'permit';
  return 'financing';
}

// ---- 7R.9 Redevelopment and displacement safeguards.
import { REDEVELOPMENT_RULES } from '../../data/economy.ts';

export type RedevelopmentBlock = 'relocation-capacity' | 'lower-income-protection' | 'net-loss-of-homes';
/** What a redevelopment would displace, and what the rest of the city can absorb. */
export type DisplacementCheck = Readonly<{
  displacedRenters: number;
  displacedOwners: number;
  replacementUnits: number;
  openHomesElsewhere: number;
  affordableRentalsElsewhere: number;
  lowerIncomeRenterShare: number;
  lowerIncomeProtection: number;
}>;
type DisplacementCase = { tick: number; buildingId: string; awardId: string; displacedRenters: number; displacedOwners: number; assistance: number; buyouts: number; loansRepaid: number };
export type RedevelopmentSnapshot = Readonly<{
  cases: readonly Readonly<DisplacementCase>[];
  approved: number;
  blocked: Readonly<Record<RedevelopmentBlock, number>>;
  displacedRenters: number;
  displacedOwners: number;
  assistancePaid: number;
  buyoutsPaid: number;
}>;
const REDEVELOPMENT_BLOCKS: readonly RedevelopmentBlock[] = Object.freeze(['relocation-capacity', 'lower-income-protection', 'net-loss-of-homes']);

/**
 * The unit-level safeguard a redevelopment fails first, if any. Displaced households must fit in
 * homes open elsewhere; the lower-income share of displaced renters, scaled by the protection
 * policy, must fit in rentals they can afford; and a residential replacement may not hold fewer
 * homes than it displaces.
 */
export function redevelopmentBlock(check: DisplacementCheck): RedevelopmentBlock | undefined {
  const displaced = check.displacedRenters + check.displacedOwners;
  if (displaced === 0) return undefined;
  if (check.openHomesElsewhere < displaced * REDEVELOPMENT_RULES.relocationCoverage) return 'relocation-capacity';
  const lowerIncomeRenters = Math.ceil(check.displacedRenters * check.lowerIncomeRenterShare * check.lowerIncomeProtection);
  if (check.affordableRentalsElsewhere < lowerIncomeRenters) return 'lower-income-protection';
  if (check.replacementUnits < displaced) return 'net-loss-of-homes';
  return undefined;
}

/**
 * 7R.9 redevelopment record. The live core checks every redevelopment award against the unit
 * safeguards before planning; when one starts, the developer pays displaced renters' relocation
 * assistance and buys owner-occupants out, their mortgages are repaid, and the case is recorded.
 */
export class RedevelopmentSafeguards {
  private cases: DisplacementCase[] = [];
  private approved = 0;
  private blocked: Record<RedevelopmentBlock, number> = { 'relocation-capacity': 0, 'lower-income-protection': 0, 'net-loss-of-homes': 0 };
  private displacedRenters = 0;
  private displacedOwners = 0;
  private assistancePaid = 0;
  private buyoutsPaid = 0;

  /** Checks one award; a blocked award is counted and must not proceed. */
  screen(check: DisplacementCheck): RedevelopmentBlock | undefined {
    const block = redevelopmentBlock(check);
    if (block) this.blocked[block] += 1;
    return block;
  }

  /**
   * Settles a redevelopment that starts construction: assistance of months of posted rent per
   * displaced renter, a buyout above asking per owner-occupied home, and payoff of the building's
   * mortgages. All amounts move through the property ledger, which stays balanced.
   */
  settle(input: Readonly<{ tick: number; buildingId: string; awardId: string; developerId: string; displacedRenters: number; displacedOwners: number; postedRent: number; askingPrice: number }>, ledger: RealEstateRegistry, mortgages: MortgageBook): void {
    if (ledger.kindOf(input.developerId) === undefined) ledger.registerOwner(input.developerId, 'developer');
    // Record the clamped payment actually moved: payHouseholds clamps at zero
    // cents, so a negative component records (and is paid) as zero, never as a
    // negative case amount its own restore would reject.
    const assistance = Math.max(0, Math.round(input.displacedRenters * input.postedRent * REDEVELOPMENT_RULES.assistanceMonths * 100));
    const buyouts = Math.max(0, Math.round(input.displacedOwners * input.askingPrice * (1 + REDEVELOPMENT_RULES.buyoutPremium) * 100));
    if (assistance + buyouts > 0) ledger.payHouseholds(input.developerId, assistance + buyouts);
    const loansRepaid = input.displacedOwners > 0 ? mortgages.payOffBuilding(input.buildingId, ledger) : 0;
    this.cases.push({ tick: input.tick, buildingId: input.buildingId, awardId: input.awardId, displacedRenters: input.displacedRenters, displacedOwners: input.displacedOwners, assistance, buyouts, loansRepaid });
    if (this.cases.length > REDEVELOPMENT_RULES.casesKept) this.cases.splice(0, this.cases.length - REDEVELOPMENT_RULES.casesKept);
    this.approved += 1;
    this.displacedRenters += input.displacedRenters;
    this.displacedOwners += input.displacedOwners;
    this.assistancePaid += assistance;
    this.buyoutsPaid += buyouts;
  }

  latestCase(): Readonly<DisplacementCase> | undefined {
    const last = this.cases.at(-1);
    return last ? Object.freeze({ ...last }) : undefined;
  }

  caseFor(awardId: string): Readonly<DisplacementCase> | undefined {
    const found = this.cases.find((item) => item.awardId === awardId);
    return found ? Object.freeze({ ...found }) : undefined;
  }

  summary(): Readonly<{ approved: number; blocked: Readonly<Record<RedevelopmentBlock, number>>; displacedRenters: number; displacedOwners: number; assistancePaid: number; buyoutsPaid: number }> {
    return Object.freeze({ approved: this.approved, blocked: Object.freeze({ ...this.blocked }), displacedRenters: this.displacedRenters, displacedOwners: this.displacedOwners, assistancePaid: this.assistancePaid / 100, buyoutsPaid: this.buyoutsPaid / 100 });
  }

  snapshot(): RedevelopmentSnapshot {
    return { cases: this.cases.map((item) => ({ ...item })), approved: this.approved, blocked: { ...this.blocked }, displacedRenters: this.displacedRenters, displacedOwners: this.displacedOwners, assistancePaid: this.assistancePaid, buyoutsPaid: this.buyoutsPaid };
  }

  restore(snapshot: RedevelopmentSnapshot): void {
    const count = (value: unknown, label: string): number => {
      if (typeof value !== 'number' || !Number.isSafeInteger(value) || value < 0) throw new Error(`invalid redevelopment ${label}`);
      return value;
    };
    if (!snapshot || !Array.isArray(snapshot.cases) || typeof snapshot.blocked !== 'object' || snapshot.blocked === null) throw new Error('invalid redevelopment snapshot');
    if (snapshot.cases.length > REDEVELOPMENT_RULES.casesKept) throw new Error('invalid redevelopment cases');
    const cases = (snapshot.cases as readonly Readonly<DisplacementCase>[]).map((raw) => {
      if (typeof raw?.buildingId !== 'string' || typeof raw.awardId !== 'string') throw new Error('invalid redevelopment case');
      return { tick: count(raw.tick, 'case tick'), buildingId: raw.buildingId, awardId: raw.awardId, displacedRenters: count(raw.displacedRenters, 'case renters'), displacedOwners: count(raw.displacedOwners, 'case owners'), assistance: count(raw.assistance, 'case assistance'), buyouts: count(raw.buyouts, 'case buyouts'), loansRepaid: count(raw.loansRepaid, 'case loans') };
    });
    const blocked = { 'relocation-capacity': 0, 'lower-income-protection': 0, 'net-loss-of-homes': 0 } as Record<RedevelopmentBlock, number>;
    for (const block of REDEVELOPMENT_BLOCKS) blocked[block] = count(snapshot.blocked[block], `blocks ${block}`);
    const approved = count(snapshot.approved, 'approved');
    if (cases.length > approved) throw new Error('invalid redevelopment counts');
    this.cases = cases;
    this.approved = approved;
    this.blocked = blocked;
    this.displacedRenters = count(snapshot.displacedRenters, 'displaced renters');
    this.displacedOwners = count(snapshot.displacedOwners, 'displaced owners');
    this.assistancePaid = count(snapshot.assistancePaid, 'assistance');
    this.buyoutsPaid = count(snapshot.buyoutsPaid, 'buyouts');
  }
}
