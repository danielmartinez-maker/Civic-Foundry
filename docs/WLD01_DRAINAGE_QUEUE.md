# WLD-01 / 17325: drainage queue scaling

Drainage graph construction processes ready cells in ascending index order using a numeric min-heap. This preserves the original deterministic topological ordering, receiver graph, watershed inputs and save representation while avoiding repeated array shifts and sorted insertions. Other large-world generation costs remain.

A reference test independently selects the smallest ready cell from the receiver graph. An opt-in `CIVIC_DRAINAGE_BUDGET_MS` diagnostic covers a 400 × 400 all-outlet field. On this machine it measured 14,309 ms before the change and 104 ms afterward (complete test timing after the change); individual runs depend on hardware and load and are not a general performance guarantee.
