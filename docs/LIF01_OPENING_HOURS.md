# Opening hours

The mayor decides until when shops, bars and restaurants may be open: until the evening, until midnight, or all night. The City panel has the choice under Nights out. It costs nothing.

| What changes                       | Until midnight | All night |
| ---------------------------------- | -------------- | --------- |
| What people spend in shops         | 6% more        | 10% more  |
| Visitors who want to come          | 10% more       | 20% more  |
| Crimes in the whole city           | 5% more        | 15% more  |
| Noise at home with 3 shops near it | 30             | 60        |

**Noise.** People hear shops up to 2 cells away. Noise is one of the things that put households under [stress](SOC04_STRESS.md), on the same scale as loud streets, where 100 is the most. Fewer shops nearby are less loud. So late hours suit cities whose shops are away from homes.

**Crime.** More crimes need more police. The [sentences](LAW05_JUSTICE.md) work as before.

**What players see.** Before the choice, what each of the hours would change, how many households would be under stress, and how many residents live close enough to hear shops. After it, the same compared with usual hours.

**Who owns it.** `City` holds the hours, and `engine/prism/city/src/nightlife.rs` has what they change. Sales, visitors, crime and stress stay with their own systems, which read it.

**In saves.** `openingHours`; see [the save format](SAVE_FORMAT.md#opening-hours).

**Not there yet.** Hours that differ by district, bars and clubs as buildings, people who walk home at night, and shops that do not want to be open. The numbers are first guesses.
