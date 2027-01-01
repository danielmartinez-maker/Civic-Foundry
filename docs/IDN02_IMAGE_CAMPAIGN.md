# A campaign for districts with a bad name

People talk about [districts](IDN02_REPUTATION.md), and a bad name makes homes and land there worth less long after life there got better. The city can run a campaign for all districts with a bad name. Players choose that in the City panel.

**What it changes.** A bad name gets better three times as fast, but never better than what life in the district deserves. Where life is still worse than people say, the name gets worse as fast as before. Good names are not affected.

**What it costs.** $150 a month for each district with a bad name, and nothing if there is none.

**What players see.** The City panel says how many districts have a bad name and what the campaign costs.

**Who owns it.** `ImageCampaign` in `engine/prism/city/src/city/image_campaign.rs` has the choice. `Reputations` still owns the names.

**Saves.** The optional field [`imageCampaign`](SAVE_FORMAT.md#image-campaign). Older cities run none.

**Not there yet.** Campaigns for single districts, rules on architecture, and names that players write. The numbers are first guesses.
