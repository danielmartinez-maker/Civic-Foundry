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
