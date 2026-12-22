# Economy, Housing & Firms

[← Wiki Home](Home.md)

## Current baseline

**Status: Playable and largely Transitional.**

The current compatibility layer includes population, employment, taxation, treasury, utilities, firms, production, inventories, imports/exports, freight, housing affordability, renter/owner tenure, persistent relocation, developer capital allocation, redevelopment safeguards, and related municipal-service interactions.

Urban Fabric 2.0 already supplies canonical parcel/building/property foundations beneath this layer.

## Economy 2.0, slice 1 (6R.1–6R.3)

- **Sectors.** `SECTORS` in `src/data/economy.ts` catalogues the 16 sectors in the master design. For each it gives a skill mix, an input-output recipe (intermediate inputs, labor, energy, logistics, space), price and wage multipliers, rent, capex and energy intensity. Ten of them run as city firms on the V7 goods flows:
  - retail firms become retail or hospitality;
  - wholesale firms become wholesale or logistics;
  - light industry becomes food processing or construction materials;
  - assembly plants become steel, machinery or automotive.

  Agriculture is gateway supply. Healthcare and education are civic institutions. Finance, professional services, software and culture are catalogued for the office-firm slice.
- **Firm accounts.** `FirmAccountsSystem` gives each firm cash, debt and a profit-and-loss statement. Every lifecycle cycle it posts the firm's accruals as double-entry transfers in integer cents to households, landlords, utilities, lenders, the municipality and the region. The ledger therefore always sums to zero. Lenders finance negative cash. A firm whose debt passes its credit limit (six payroll cycles plus the value of its stock) is insolvent and closes.
- **Labor by skill, occupation and location (6R.4).** `SkilledLaborMarket` replaces the single labor pool in the live core. The workforce, still half the population scaled by access and utilities, is split into pools by the buildings people live in. Lower, middle and upper income bands supply low-, mid- and high-skill workers.
  - Each firm's jobs are split by its sector's skill mix.
  - Workers fill jobs at or below their own skill, within 40 cells of home, nearest homes first.
  - Allocation never exceeds a pool's workers or a firm's jobs.
  - Open jobs are reported as skill shortages or as out of commuting range.
  - Each sector belongs to an occupation group (sales & service, production, logistics, professional, care & education).
  - Clearing is a pure function of saved state, so no save change is needed.
- **Entrepreneurship and business dynamics (6R.5).** A forming firm's founder scores the opportunity, replacing the old constant `sectorGap`. Half the score is the market gap for the line of business:
  - retail: retail jobs against 0.06 per resident;
  - wholesale: one wholesaler per two retailers;
  - industry: industrial jobs against what the export market absorbs.

  The other half is how well idle local workers fit the sector. The firm enters the candidate sector its idle workers fit best. At each lifecycle settlement:
  - a fully staffed, profitable firm with cash to spare pays capex to add 2 jobs, up to twice its base capacity;
  - a firm with half its jobs vacant sheds 2, down to half its base.
- **Supplier choice (6R.6).** Buyers rank suppliers by the delivered price at their door:
  - the seller's unit price: its sector price, or the regional import price (1.15× base plus gateway handling);
  - plus transport over the congested route;
  - plus a risk premium when the seller's spare stock barely covers the order.

  Congestion therefore changes who supplies whom. A shipment's logistics accounting still uses the route cost.
- **Compatibility.** Only the live core keeps firm accounts, the skilled labor market, entrepreneurs and supplier choice. All four are functions of saved state, so they added no saved state beyond the V13 accounts. The V7 oracle is unchanged. V12 saves migrate with zero balances.

## Economy 2.0 target

The mature economy is intended to use configurable sectors linked by input-output production. Firms consume intermediate inputs, labor, capital, energy, and logistics rather than producing from disconnected global bonuses.

Firm accounts can track revenue, COGS, payroll, rent, utilities, logistics, taxes, interest, capex, cash, debt, and profit/loss. Material transfers should reconcile through an economic ledger.

Labor matching should consider skills, occupation, location/accessibility, wages, available workers, and employer demand. Firms may form, hire, expand, contract, relocate, automate, become distressed, recover, or close.

Supplier choice should consider delivered generalized cost, including production price, distance, congestion, reliability, and inventory risk.

## Real-estate capitalism

**Status: Implemented; acceptance review pending (7R).** Registered owners, a balanced property ledger, weighted housing units, rents, home sales, mortgages, development finance, contractor crews, planning permits and displacement safeguards are live. See the 7R entry in the [root README](../../README.md#current-runtime). The text below is the original target, kept for its remaining scope.

Properties may be owned by households, landlords, developers, firms, institutional investors, or government. Future systems can model explicit/weighted housing units, rental listings and leases, for-sale markets, comparables/appraisal, mortgages, developer underwriting, lenders, contractors, approvals, construction capacity, and displacement safeguards.

Developer finance may include acquisition, demolition, hard/soft cost, fees, financing, interest carry, schedule, lease-up/sales, NOI, value, debt/equity, IRR, equity multiple, and lender constraints.

## Households and demographics

**Status: in progress (8).** Residents live in weighted households with ages, education, activity, cars, savings and debt. Births, deaths, graduation, retirement and leaving home are live. Persistent individual people are not. The text below is the original target.

Long-term state should move beyond one aggregate population count toward weighted people/cohorts and households with age, education, occupation, employment, income, health, tenure, vehicles, savings/debt, dependents, preferences, and relocation constraints.

Lifecycle processes can include schooling, graduation, household formation, employment changes, migration, retirement, birth, and death.

## Cross-domain invariants

Money should reconcile; inventory cannot go negative; labor allocation cannot exceed workers/jobs; housing occupancy cannot exceed capacity; property ownership cannot conflict; developer capital cannot be spent twice; and congestion should affect delivered cost where relevant.
