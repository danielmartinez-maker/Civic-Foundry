# School districts

Draw a **Policy area** over the homes and both kinds of schools you want it to serve.
Inspect a tile in that area, set **School enrollment** to **District residents only**, and
choose **Set rules**. A pupil's home and the school's own tile must both be inside that
same district. The street route can go outside it. Districts do not create classrooms,
teachers or seats. With more pupils than funded seats, schools favor the shortest journeys
as usual. A district without a reachable local school leaves those pupils without a local
seat, even if a school outside has room. The rest of the city shares open schools.

The next service pass, at most ten ticks later, updates the seat and access readings.
Use the City schools panel and individual school Inspectors to see actual enrollment
against funded seats. School trips use the same assignments; there is no separate travel
roster. School buses shorten valid trips but do not change who can enroll. The existing
graduation calculation uses elementary school quality and whether older children get to
high school; the city does not award a degree or create more skilled workers merely
because an area was drawn. Removing a district or restoring **Citywide** reopens its
schools without touching the buildings. Presets replace the area rules shown in the form.

Ordinary policy areas are open and do not affect education. The optional format-2
`areas[].localSchools` boolean is omitted when false and defaults to false in older
saves. A boundary change discards the old trip assignments; they are recalculated from
roads and real capacity. An existing saved trip across a restricted school boundary is
refused. No new saved pupil, school, district geometry, or education ledger is added.

The existing `Areas` authority owns the opt-in rule; `city/src/coverage.rs` uses it both
for proximity and shared capacity. Elementary and high-school enrollment, routes and
graduation all call that allocator. Individual exam results and additional school types
are separate work.
