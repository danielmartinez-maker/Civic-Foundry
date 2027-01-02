# Construction openings

In **City → Inspections**, choose **Inspect construction openings**. The heading gives the tick you inspected. Open a row for its start tick, scheduled physical opening, and planned capacity. Use **Next sites** for later openings. Run the inspection again to refresh it.

The total covers every lot still under construction. Dates break ties by map cell, so two inspections of an unchanged city show the same order. Counts describe places the planned buildings can hold, not promised tenants or hires. Roads, utilities and tunnels are not lot buildings and do not appear.

A financed project can have two dates. The construction ledger schedules its loan and crew against its own project dimensions. The physical lot opens at the tick recorded on the building. In the saved **builders 1** city, the site at (0, 2) has a finance date of 50 but an opening tick of 115. A lot without a linked loan still appears. A past-due historical site continues to appear as **Opening due** until the simulation opens it.

**Ownership and cost.** The desk reads `Buildings::on_lots` and joins at most eight visible rows to property awards via `City::works_at`. The simulation continues to open completed lots through `City::advance_projects`; the desk does not affect that order. It scans and sorts only when a player asks. No extra tick work, money, orders, or save fields. Inspector staffing and enforcement against worn buildings remain separate.

## Commissioning gate (PIN 36223)

In the Inspector, require commissioning inspection on one actual lot under construction. The original completion date stays intact, but physical opening cannot occur until clearance. Clearance is only available at or after that date and lets the site open on the next simulation tick. The existing financing milestone and Treasury are unchanged; no invented inspection fee, physical defects or certification of building safety is modeled. Demolished or replaced sites cannot inherit a hold or be cleared using a stale identity.

The Buildings owner stores the optional `commissioningRequired` boolean on its existing saved lot record, omitted when false. A true flag on an occupied lot is invalid. The next-opening cache excludes held lots and is invalidated on hold/clear, so a past-due held site does not force repeated scans. Each accepted edit is journaled. The construction openings desk distinguishes pending clearance. Remaining material gates, inspection failure criteria, and tunneling are separate work.
