//! A member suspected, as the bot gives it.
use chrono::{DateTime, Utc};
use runique::prelude::*;

/// A suspect, as `/detections` lists it.
#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Detection {
    pub id: String,
    pub username: Option<String>,
    pub display_name: Option<String>,
    pub avatar_url: Option<String>,
    pub(super) account_created_at: Option<DateTime<Utc>>,
    pub(super) guild_joined_at: Option<DateTime<Utc>>,
    pub(super) last_seen_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub(super) message_count: i64,
    #[serde(default)]
    pub(super) is_on_server: bool,
    pub(super) account_age_ms: Option<i64>,
    #[serde(default)]
    pub suspected_alts: Vec<Alt>,
    pub evidence: Option<Evidence>,
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Alt {
    pub user_id: String,
    pub username: Option<String>,
    pub avatar_url: Option<String>,
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Evidence {
    #[serde(default)]
    pub reasons: Vec<Reason>,
    #[serde(default)]
    pub total_score: i64,
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Reason {
    #[serde(rename = "type")]
    pub kind: String,
    pub label: String,
    pub score: i64,
    pub matched_user_id: Option<String>,
    pub detail: Option<String>,
}

impl Detection {
    pub fn score(&self) -> i64 {
        self.evidence
            .as_ref()
            .map_or(0, |evidence| evidence.total_score)
    }

    pub fn name(&self) -> &str {
        self.display_name
            .as_deref()
            .or(self.username.as_deref())
            .unwrap_or(&self.id)
    }

    pub(super) fn risk(&self) -> &'static str {
        risk_of(self.score())
    }

    pub(super) fn families(&self) -> Vec<&'static str> {
        let mut families: Vec<_> = self
            .evidence
            .iter()
            .flat_map(|evidence| &evidence.reasons)
            .filter_map(|reason| family_of(&reason.kind))
            .collect();
        families.sort_unstable();
        families.dedup();
        families
    }

    /// A reason's label, its mentions of an alt written with its name.
    pub(super) fn said(&self, label: &str) -> String {
        let mut said = label.to_string();
        for alt in &self.suspected_alts {
            if let Some(name) = &alt.username {
                said = said.replace(&format!("<@{}>", alt.user_id), &format!("@{name}"));
            }
        }
        said
    }
}

/// `high` from 60, `medium` from 30.
pub fn risk_of(score: i64) -> &'static str {
    match score {
        60.. => "high",
        30.. => "medium",
        _ => "low",
    }
}

/// The families of signals, in the order the filter lists them.
pub(super) const FAMILIES: [&str; 6] = [
    "arrival",
    "identity",
    "invites",
    "history",
    "behavior",
    "technical",
];

fn family_of(signal: &str) -> Option<&'static str> {
    Some(match signal {
        "young_account" | "creation_proximity" | "join_proximity" | "sequential_ids"
        | "repeat_rejoiner" | "no_profile_picture" => "arrival",
        "username_similarity" | "username_numeric_suffix" | "shared_avatar" | "shared_locale" => {
            "identity"
        }
        "invite_link" | "invite_loop" | "inviter_is_suspected_dc" | "same_inviter_multiple" => {
            "invites"
        }
        "banned_alt" | "shared_sanction_history" | "cross_server_alt" | "cross_server_link" => {
            "history"
        }
        "stylometry_match"
        | "ngram_match"
        | "activity_heatmap"
        | "temporal_exclusivity"
        | "cadence_match"
        | "daily_pattern"
        | "mention_network"
        | "never_interact"
        | "voice_alternation"
        | "low_activity_pair"
        | "role_pattern" => "behavior",
        "shared_ip" | "ip_subnet" | "device_fingerprint" | "oauth_connections" => "technical",
        _ => return None,
    })
}
