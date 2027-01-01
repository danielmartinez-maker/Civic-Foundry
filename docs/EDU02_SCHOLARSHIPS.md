# Scholarships

The city can let workers from poor homes come to the [college](EDU02_COLLEGE.md) for free, while all others pay the [fee](EDU02_TUITION.md). The player chooses this in the Inspector of the college, next to the fee.

**Who gets one.** The same share of the workers who want to learn as there are poor households in the city, from [incomes and poverty](SOC01_POVERTY.md). A fee does not keep these workers away any more. Without a fee, nobody needs a scholarship.

**What it costs.** Students with a scholarship bring no money, so the city pays more of the upkeep. If the college was not full before, more students come in return.

**What players see.** The form says how large the share of the poor is, and what each fee would bring with or without scholarships. The Inspector shows how many students have one.

**Who owns it.** The choice is a part of the college in `Training`, in `engine/prism/city/src/college.rs`.

**Saves.** The optional fields [`scholarships` and `helped`](SAVE_FORMAT.md#scholarships) of the college.

**Not there yet.** Which homes the students come from, scholarships for the best, and money to live on. The numbers are first guesses.
