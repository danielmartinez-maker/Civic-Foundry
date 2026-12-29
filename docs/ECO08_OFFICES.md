# Offices, customers and jobs that are missing

## What changes for players

- **Offices** open in the largest commercial buildings, and in some of the middle ones. They need people with good schooling: more than half of their jobs are for high skills. A city without high schools and colleges cannot fill them.
- **Shops share their customers.** 100 people keep one shop of the usual size busy, and twice as many shops sell half as much each. Before, each shop sold as if it were the only one.
- **Demand for shops and factories is measured** by the jobs that are there and those that the city needs. A city with too many shops asks for no more.
- The Economy panel counts professional jobs, and care and education, which are the staff of clinics, hospitals and schools.

## Rules

- A city needs 6 jobs in shops, 3 in warehouses, 10 in offices and 25 in factories for every 100 people, and at least 8 of each group before anyone comes. Firms that still look for a chance to open count, as their buildings are there.
- Only shops with staff take customers from others. Each has at least a tenth of the customers of the only shop in a small town, and at most twice as many.
- An office has 20 jobs. Its customers pay $1.60 for each filled job in each cycle, less with bad supplies or services, and more in a cluster. The money comes from the region.

## Saves

Firms can have the kind `office` and the trade `professional_services`. Older versions of the game refuse a save with one. The format stays 2.

## Where it is

`job_gaps` and `kind_for` in `engine/prism/city/src/economy/firms.rs`, `Trade::fees` for what offices earn, `Economy::shoppers` for customers, and `demand` in `city/src/demand.rs`.
