# Going to school and free meals

A seat at a school is not enough: pupils also have to be there. On a usual day some stay at home.

| Reason                                   | How many of them stay at home |
| ---------------------------------------- | ----------------------------- |
| Chance                                   | 3 of 100 pupils               |
| [Poverty](SOC01_POVERTY.md) at home      | 20 of 100 of them             |
| A family under [stress](SOC04_STRESS.md) | 15 of 100 of them             |
| [Flu](HLT03_FLU.md)                      | Everyone who is sick          |

**What it does.** Those who miss school learn less. If 85% are there, only 85% as many pupils finish school as the schools of the city could teach, and schools help households with low incomes only that much to [rise](SOC04_MOBILITY.md). So poverty lasts longer where children stay away because of it.

**What the city can do.** It can pay for free meals at schools, in the City panel. They bring back 60% of those who stay at home as they are poor, and cost $40 a month for each pupil with a seat. Less poverty, less stress and vaccinations against the flu help too.

**What players see.** The City panel says how many pupils there are, how many stay at home and why, and what meals cost. The Inspector says the same for a building where pupils live, and at a school how many are there on a usual day in the whole city.

While [schools are closed because of the flu](HLT03_FLU.md), pupils learn at home, half as much.

**When it counts.** At the end of each month. A new city counts everyone as there until then.

**Who owns it.** `Attendance` in `engine/prism/city/src/attendance.rs` owns whether there are meals, the share of pupils who were at school, and what the city owes for meals. Seats and teachers stay with the schools, and poverty, stress and flu with their own systems. `City::graduates` reads the result. The save has it in `attendance`, see [Save format](SAVE_FORMAT.md#attendance).

**Not there yet.** Grades of single pupils, exams, school districts, and secondary schools of their own.
