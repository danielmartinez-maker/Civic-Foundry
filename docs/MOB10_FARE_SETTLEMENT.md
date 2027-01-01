# MOB-10: Fare settlement reconciliation

In Transit, select **Check fare settlement** to see a sample at the current simulation tick. Net fares are the operations ledger after refunds. The cumulative settlement cursor tracks fare revenue already recognized by the city. Net fares above that cursor are pending credit at the next fiscal settlement. A refund recorded after a credit can leave net fares below the cursor; future fare earnings first make up that offset, so a re-earned fare is not credited twice.

The panel separately sums positive transit fare revenue in the Treasury's recent cash audit window (at most 128 postings). It identifies a truncated window or a mismatch without assuming how much a prior version posted. The button does not settle fares, and loading or starting another city clears the previous sample.

The existing transit and Treasury owners, current fare policies and save format are unchanged. Integrated transfer entitlements and discount windows are handled by [the fare policy](MOB10_INTEGRATED_FARES.md). Operator splits remain future work.
