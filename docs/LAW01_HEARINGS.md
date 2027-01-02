# Public hearings

Before anyone builds next to them, neighbors want to be heard. The city can hold a hearing for each private project.

**What it does.** A project that asks for a permit while the city holds hearings waits 60 ticks for its zoning step instead of 10, which is 1 month longer. Buildings that are larger than zoning wants always had a hearing, so nothing changes for them. Projects that already asked go on as before.

**What it changes.** After 3 months of hearings, residents feel heard and get angry later. They [march](POL05_PROTESTS.md) only if fewer than 30% of the adults of a district approve of the city, not 35%, and only after 5 such months in a row, not 3. If the city stops, all of that ends at once, and trust has to grow again.

**What it costs.** $300 for each new project, with the next monthly settlement, as part of the costs of services. And the city grows more slowly.

**What players see.** The City panel has the choice, how many projects wait for a permit, and what hearings change before and after the choice.

**Who owns it.** `Hearings` in `engine/prism/city/src/hearings.rs` owns since when the city holds them and the unpaid bill. `Permits` owns how long a project waits, and `Protests` when people march.

**Saves.** The optional field [`hearings`](SAVE_FORMAT.md#hearings). Older cities hold none.

**Site-specific hearing.** In City → Public hearings, choose **Sample pending permits** while paused. Select one existing ordinary permit with a real occupied orthogonally adjacent home (up to 16 current choices). New-build permits use their actual cadastral parcel and its first buildable lot; redevelopment permits retain their existing lot-cell identity. If the parcel or lot is no longer available, the request is refused. Before its zoning decision, the city can schedule a hearing once. It delays the zoning, review, permit and expiry dates by 50 ticks for a normal filing, or 25 ticks when the original filing was accelerated. This does not change the initial filing, open the blanket policy or grant its trust effect. It uses the same $300 hearing bill and monthly service settlement as the existing blanket policy. Already heard, variance, late, stale, missing-site or no-neighbor requests are refused without changes. The snapshot is read-only; sample again after time or land edits. The only new saved value is the optional permit `siteHearingTick`, omitted at default, checked against the original and current tick.

**Verification.** The browser smoke uses the real development auction, not a fabricated permit or edited save. A 40×24 plain city grows its first occupied house at (10, 11) at tick 210; the player zones a new apartment parcel at (10, 10) on a separate road frontage. The developer files `parcel:10,10|residential_apartment` at tick 214, and the player samples at tick 215, inside the original 15-tick filing window (zoning tick 229). The genuine hearing moves zoning, review, permit and expiry by 50 ticks and adds the $300 unpaid bill only once. Five-tick sampling covers the actual 10/15-tick windows; a commercial parcel in the small town did not attract bids. Tests check the current parcel and occupied neighbor, unchanged sampling, keyboard focus, exact undo/redo, save/reload and duplicate refusal.

**Not there yet.** Comprehensive plans, objections of single neighbors, and hearings about what the city builds itself.
