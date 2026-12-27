//! The protection levels, and what each of them sets.
use std::sync::LazyLock;

use runique::prelude::serde_json::{Value, json};

/// A level: its id, its icon, whether it is the advised one.
pub struct Level {
    pub id: &'static str,
    pub(super) icon: &'static str,
    pub(super) is_recommended: bool,
    pub filters: Value,
    pub raid: Value,
}

/// The levels, made once for the page.
pub(super) static LEVELS: LazyLock<[Level; 3]> = LazyLock::new(levels);

/// Also those of the setup of a server (`onboarding/quick_setup.rs`).
pub fn levels() -> [Level; 3] {
    [
        Level {
            id: "light",
            icon: "shield",
            is_recommended: false,
            filters: json!({
                "spamEnabled": true, "spamLimit": 8, "spamIntervalSeconds": 5, "spamAction": "WARN",
                "linksEnabled": false, "linksAction": "DELETE_AND_WARN",
                "capsEnabled": false, "capsThresholdPercent": 80, "capsMinLength": 10,
                "emojisEnabled": false, "emojisLimit": 15,
                "mentionsEnabled": true, "mentionsLimit": 8,
                "ghostPingEnabled": false, "ghostPingAction": "ALERT",
                "antiEveryoneEnabled": true, "antiEveryoneAction": "DELETE_AND_WARN",
                "profanityEnabled": false, "profanityAction": "BLOCK", "profanityTimeoutSec": 60,
                "inviteFilterEnabled": false, "inviteFilterAction": "BLOCK", "inviteFilterTimeoutSec": 60,
            }),
            raid: json!({
                "antiRaidEnabled": false, "antiRaidJoinThreshold": 15, "antiRaidJoinWindowSec": 60, "antiRaidAction": "LOCK", "antiRaidAutoDisableMinutes": 30,
                "scamFilterEnabled": true, "scamFilterAction": "DELETE", "scamFilterTimeoutMin": 60,
                "scamImageFilterEnabled": false,
            }),
        },
        Level {
            id: "standard",
            icon: "shield-check",
            is_recommended: true,
            filters: json!({
                "spamEnabled": true, "spamLimit": 5, "spamIntervalSeconds": 5, "spamAction": "TIMEOUT",
                "linksEnabled": true, "linksAction": "DELETE_AND_WARN",
                "capsEnabled": true, "capsThresholdPercent": 80, "capsMinLength": 10,
                "emojisEnabled": true, "emojisLimit": 10,
                "mentionsEnabled": true, "mentionsLimit": 5,
                "ghostPingEnabled": true, "ghostPingAction": "ALERT",
                "antiEveryoneEnabled": true, "antiEveryoneAction": "DELETE_AND_WARN",
                "profanityEnabled": true, "profanityAction": "BLOCK", "profanityTimeoutSec": 60,
                "inviteFilterEnabled": true, "inviteFilterAction": "BLOCK", "inviteFilterTimeoutSec": 60,
            }),
            raid: json!({
                "antiRaidEnabled": true, "antiRaidJoinThreshold": 10, "antiRaidJoinWindowSec": 60, "antiRaidAction": "LOCK", "antiRaidAutoDisableMinutes": 30,
                "scamFilterEnabled": true, "scamFilterAction": "DELETE_AND_TIMEOUT", "scamFilterTimeoutMin": 60,
                "scamImageFilterEnabled": true,
            }),
        },
        Level {
            id: "strict",
            icon: "shield-alert",
            is_recommended: false,
            filters: json!({
                "spamEnabled": true, "spamLimit": 3, "spamIntervalSeconds": 5, "spamAction": "TIMEOUT",
                "linksEnabled": true, "linksAction": "DELETE_AND_WARN",
                "capsEnabled": true, "capsThresholdPercent": 60, "capsMinLength": 8,
                "emojisEnabled": true, "emojisLimit": 5,
                "mentionsEnabled": true, "mentionsLimit": 3,
                "ghostPingEnabled": true, "ghostPingAction": "WARN",
                "antiEveryoneEnabled": true, "antiEveryoneAction": "DELETE_AND_WARN",
                "profanityEnabled": true, "profanityAction": "BLOCK", "profanityTimeoutSec": 300,
                "inviteFilterEnabled": true, "inviteFilterAction": "BLOCK", "inviteFilterTimeoutSec": 300,
            }),
            raid: json!({
                "antiRaidEnabled": true, "antiRaidJoinThreshold": 5, "antiRaidJoinWindowSec": 60, "antiRaidAction": "LOCK", "antiRaidAutoDisableMinutes": 60,
                "scamFilterEnabled": true, "scamFilterAction": "DELETE_AND_TIMEOUT", "scamFilterTimeoutMin": 180,
                "scamImageFilterEnabled": true,
            }),
        },
    ]
}
