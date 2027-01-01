//! A campaign for districts with a bad name, as saves have it: `imageCampaign`, absent if the
//! city runs none.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedImageCampaign {
    pub is_run: bool,
}
