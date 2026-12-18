# ECO-02: installed production capacity

Inspect an operating business to see its rated output (or retail sales) per
production cycle. Existing expansion and contraction now change that rating:
a 16-job light workshop is rated for about 2.29 manufactured units per cycle,
versus 2 at the standard 14 jobs. Actual throughput still depends on filled
jobs, utilities, services, materials, room in storage and retail demand.

The live EconomyScheduler uses the existing firm-owned capacity and the
existing inventory recipes. It adds no CapEx bill or other money movement.
Storage and replenishment policy remain unchanged. Save files already store
job capacity, so no save version, new field, or migration is needed. The
frozen V7 comparison continues to use its original production rules.

Equipment wear, explicit equipment purchases and sector-specific intermediate
stocks are not implemented by this slice.
