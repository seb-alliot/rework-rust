//! What this page answers, as sent in JSON.

use runique::prelude::Serialize;
use runique::prelude::serde_json::Map;
use runique::prelude::serde_json::Value;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownReaction {
    pub emoji: Map<String, Value>,
    pub count: i64,
    #[serde(rename = "count_details")]
    pub count_details: ShownReactionCountDetails,
    pub me: bool,
    #[serde(rename = "me_burst")]
    pub me_burst: bool,
    #[serde(rename = "burst_colors")]
    pub burst_colors: Value,
}

#[derive(Serialize)]
pub struct ShownReactionCountDetails {
    pub burst: i64,
    pub normal: i64,
}
