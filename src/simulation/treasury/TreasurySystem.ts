import { ROAD_DEFINITIONS } from "../../data/roads.ts";
import { SERVICE_DEFINITIONS } from "../../data/services.ts";
import {
  TRANSIT_DEPOT_DEFINITIONS,
  TRANSIT_STOP_DEFINITIONS,
} from "../../data/transit.ts";
import { UTILITY_DEFINITIONS } from "../../data/utilities.ts";

export type TreasuryTransaction = Readonly<{
  amount: number;
  reason: string;
  balanceAfter: number;
}>;

export const CASH_AUDIT_POSTING_LIMIT = 128;

export type CashAuditPosting = Readonly<
  TreasuryTransaction & {
    sequence: number;
    expectedBalance: number | null;
    reconciles: boolean | null;
  }
>;

export type RecentCashAudit = Readonly<{
  totalPostings: number;
  openingBalance: number | null;
  openingSource: "no-postings" | "inferred" | "previous-posting";
  postedCredits: number;
  postedDebits: number;
  postedNet: number;
  closingBalance: number | null;
  liveBalance: number;
  liveBalanceMatches: boolean | null;
  postings: readonly CashAuditPosting[];
}>;

const cashCategories = [
  "operations",
  "capital-receipts",
  "capital-works",
  "renewals",
  "unclassified",
] as const;
type CashCategory = (typeof cashCategories)[number];

const capitalDebits = new Set([
  "Terrain earthworks",
  ...Object.keys(ROAD_DEFINITIONS).map((type) => `Build ${type} road`),
  ...Object.keys(UTILITY_DEFINITIONS).map((type) => `Build ${type}`),
  ...[
    ...Object.values(SERVICE_DEFINITIONS),
    ...Object.values(TRANSIT_DEPOT_DEFINITIONS),
    ...Object.values(TRANSIT_STOP_DEFINITIONS),
  ].map(({ label }) => `Build ${label}`),
]);
const renewalDebits = new Set([
  "road resurfacing",
  ...Object.values(SERVICE_DEFINITIONS).flatMap(({ label }) => [
    `Overhaul ${label} building`,
    `Replace ${label} fleet`,
  ]),
]);

function categoryFor({ amount, reason }: TreasuryTransaction): CashCategory {
  if (
    (amount >= 0 &&
      (reason === "Recurring tax revenue" ||
        reason === "Transit fare revenue")) ||
    (amount <= 0 && reason === "Operating costs")
  )
    return "operations";
  if (amount >= 0 && reason === "Regional starter roads grant")
    return "capital-receipts";
  if (amount <= 0 && capitalDebits.has(reason)) return "capital-works";
  if (amount <= 0 && renewalDebits.has(reason)) return "renewals";
  return "unclassified";
}

/** Classify the existing audit window only; this does not create a second ledger. */
export function summarizeMunicipalCash(audit: RecentCashAudit) {
  const categories = cashCategories.map((id) => ({
    id,
    credits: 0,
    debits: 0,
    net: 0,
    postings: 0,
  }));
  const byId = new Map(categories.map((row) => [row.id, row]));
  let mismatches = 0;
  for (const posting of audit.postings) {
    const row = byId.get(categoryFor(posting))!;
    if (posting.amount >= 0) row.credits += posting.amount;
    else row.debits -= posting.amount;
    row.net += posting.amount;
    row.postings++;
    if (posting.reconciles === false) mismatches++;
  }
  return {
    categories,
    firstSequence: audit.postings[0]?.sequence ?? null,
    lastSequence: audit.postings.at(-1)?.sequence ?? null,
    inferredOpening: audit.openingSource === "inferred",
    verified:
      audit.liveBalanceMatches === null
        ? null
        : audit.liveBalanceMatches && mismatches === 0,
  };
}

export class TreasurySystem {
  balance: number;
  readonly transactions: TreasuryTransaction[] = [];

  constructor(startingBalance: number) {
    if (!Number.isFinite(startingBalance) || startingBalance < 0)
      throw new Error("invalid starting balance");
    this.balance = startingBalance;
  }

  tryDebit(amount: number, reason: string): boolean {
    if (!Number.isFinite(amount) || amount < 0)
      throw new Error("invalid debit");
    if (amount > this.balance) return false;
    this.balance -= amount;
    this.transactions.push({
      amount: -amount,
      reason,
      balanceAfter: this.balance,
    });
    return true;
  }

  credit(amount: number, reason: string): void {
    if (!Number.isFinite(amount) || amount < 0)
      throw new Error("invalid credit");
    this.balance += amount;
    this.transactions.push({ amount, reason, balanceAfter: this.balance });
  }

  /** Reconcile only the recent window, without changing the ledger or live cash. */
  auditRecentCash(): RecentCashAudit {
    const totalPostings = this.transactions.length;
    const offset = Math.max(0, totalPostings - CASH_AUDIT_POSTING_LIMIT);
    let priorBalance = this.transactions[offset - 1]?.balanceAfter ?? null;
    const first = this.transactions[offset];
    const openingSource =
      priorBalance !== null
        ? "previous-posting"
        : first
          ? "inferred"
          : "no-postings";
    const openingBalance =
      priorBalance ?? (first ? first.balanceAfter - first.amount : null);
    let postedCredits = 0;
    let postedDebits = 0;
    let postedNet = 0;
    const postings = this.transactions.slice(offset).map((posting, index) => {
      const expectedBalance =
        priorBalance === null ? null : priorBalance + posting.amount;
      const reconciles =
        expectedBalance === null
          ? null
          : expectedBalance === posting.balanceAfter;
      priorBalance = posting.balanceAfter;
      if (posting.amount >= 0) postedCredits += posting.amount;
      else postedDebits -= posting.amount;
      postedNet += posting.amount;
      return {
        ...posting,
        sequence: offset + index + 1,
        expectedBalance,
        reconciles,
      };
    });
    const closingBalance = postings.at(-1)?.balanceAfter ?? null;
    return {
      totalPostings,
      openingBalance,
      openingSource,
      postedCredits,
      postedDebits,
      postedNet,
      closingBalance,
      liveBalance: this.balance,
      liveBalanceMatches:
        closingBalance === null ? null : closingBalance === this.balance,
      postings,
    };
  }

  restore(balance: number, transactions: readonly TreasuryTransaction[]): void {
    if (!Number.isFinite(balance) || balance < 0)
      throw new Error("invalid treasury restore");
    // Copy in order without converting an unbounded ledger into call arguments.
    // Preserve the ledger identity, including when the caller restores it in place.
    this.balance = balance;
    this.transactions.length = transactions.length;
    for (const [index, transaction] of transactions.entries()) {
      this.transactions[index] = { ...transaction };
    }
  }
}
