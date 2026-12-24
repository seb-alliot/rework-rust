//! What the bot answers about the members.
use runique::prelude::*;

/// What `/analytics/members/overview` answers.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Answer {
    pub(super) member_count: Option<f64>,
    pub(super) series: Vec<Day>,
    /// `None` until a first evening count exists.
    pub(super) tag: Option<TagAnswer>,
    pub(super) sources: Sources,
    pub(super) inviters: Vec<Inviter>,
    pub(super) newcomers: Newcomers,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Day {
    pub(super) date_key: String,
    pub(super) members: f64,
    pub(super) joined: f64,
    pub(super) left: f64,
    pub(super) peak_online: f64,
    pub(super) tag_holders: Option<f64>,
    pub(super) prev_members: f64,
    pub(super) prev_joined: f64,
    pub(super) prev_left: f64,
    pub(super) prev_peak_online: f64,
}

/// An estimate: Discord never ties an arrival to a tag.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct TagAnswer {
    pub(super) holders: f64,
    pub(super) gained: f64,
    pub(super) unknown_joins: f64,
    pub(super) unknown_share: Option<f64>,
    pub(super) days_measured: i64,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct Sources {
    pub(super) tracked: f64,
    pub(super) kinds: Vec<SourceKind>,
    pub(super) links: Vec<Link>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct SourceKind {
    pub(super) kind: String,
    pub(super) joined: f64,
    pub(super) retention: Option<f64>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Link {
    pub(super) code: String,
    pub(super) label: Option<String>,
    pub(super) inviter_tag: Option<String>,
    pub(super) joined: f64,
    pub(super) retention: Option<f64>,
    pub(super) is_vanity: bool,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Inviter {
    pub(super) user_id: String,
    pub(super) name: Option<String>,
    pub(super) avatar_url: Option<String>,
    pub(super) joined: f64,
    pub(super) previous: f64,
    pub(super) retention: Option<f64>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Newcomers {
    pub(super) joined: f64,
    pub(super) account_age: AccountAge,
    pub(super) onboarding: Option<Onboarding>,
    pub(super) left24h: Rate,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct AccountAge {
    pub(super) known: f64,
    pub(super) buckets: Vec<Bucket>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct Bucket {
    pub(super) key: String,
    pub(super) count: f64,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct Onboarding {
    pub(super) rate: Option<f64>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct Rate {
    pub(super) rate: Option<f64>,
}
