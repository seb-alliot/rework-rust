//! What the bot answers about the members of a server.
use runique::prelude::*;

/// What the bot answers: `/api/admin/insights/guilds/{id}/members`.
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Answer {
    pub(super) cohorts: Vec<Cohort>,
    pub(super) profile: Profile,
    pub(super) top_members: Vec<Active>,
    pub(super) staff: Staff,
    pub(super) at_risk: AtRisk,
    pub(super) sources: Option<Sources>,
    pub(super) newcomers: Option<Newcomers>,
    pub(super) overlap: Vec<Neighbour>,
}

/// Those who joined in a month, and the percentage still there later.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Cohort {
    /// `2026-12`.
    pub(super) month: String,
    pub(super) joined: i64,
    pub(super) still_here: Option<f64>,
    pub(super) d1: Option<f64>,
    pub(super) d7: Option<f64>,
    pub(super) d30: Option<f64>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Profile {
    pub(super) humans: i64,
    pub(super) bots: i64,
    pub(super) account_age: Ages,
    pub(super) locales: Vec<Locale>,
    pub(super) tags: Vec<Tag>,
    pub(super) roles: Vec<Role>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub(super) struct Ages {
    pub(super) buckets: Vec<Age>,
}

#[derive(Deserialize)]
pub(super) struct Age {
    pub(super) key: String,
    pub(super) count: f64,
}

#[derive(Deserialize)]
pub(super) struct Locale {
    pub(super) locale: String,
    pub(super) count: f64,
}

/// The tag of another server, worn here.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Tag {
    pub(super) guild_id: String,
    pub(super) name: Option<String>,
    pub(super) icon_url: Option<String>,
    pub(super) tag: Option<String>,
    pub(super) count: f64,
}

#[derive(Deserialize)]
pub(super) struct Role {
    pub(super) name: String,
    pub(super) count: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Active {
    pub(super) name: String,
    pub(super) avatar_url: Option<String>,
    pub(super) messages: f64,
    pub(super) voice_minutes: f64,
    pub(super) staff: bool,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Staff {
    pub(super) declared: i64,
    pub(super) acting: i64,
    pub(super) idle_declared: i64,
    pub(super) moderators: Vec<Moderator>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Moderator {
    pub(super) name: String,
    pub(super) avatar_url: Option<String>,
    pub(super) sanctions: f64,
    pub(super) declared: bool,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub(super) struct AtRisk {
    pub(super) sanctions: Vec<Sanctioned>,
    pub(super) toxic: Vec<Toxic>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Sanctioned {
    pub(super) name: String,
    pub(super) avatar_url: Option<String>,
    pub(super) count: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Toxic {
    pub(super) name: String,
    pub(super) avatar_url: Option<String>,
    pub(super) toxic: f64,
    pub(super) analyzed: i64,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub(super) struct Sources {
    pub(super) tracked: i64,
    pub(super) kinds: Vec<Source>,
    pub(super) links: Vec<Link>,
}

#[derive(Deserialize)]
pub(super) struct Source {
    pub(super) kind: String,
    pub(super) joined: f64,
    pub(super) retention: Option<f64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Link {
    pub(super) code: String,
    pub(super) label: Option<String>,
    pub(super) joined: f64,
    pub(super) retention: Option<f64>,
    pub(super) is_vanity: bool,
}

#[derive(Deserialize)]
pub(super) struct Newcomers {
    pub(super) left24h: Gone,
}

#[derive(Deserialize)]
pub(super) struct Gone {
    pub(super) count: i64,
    pub(super) rate: Option<f64>,
}

/// Another server with some of the same members.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Neighbour {
    pub(super) guild_id: String,
    pub(super) name: Option<String>,
    pub(super) icon_url: Option<String>,
    pub(super) shared: i64,
}
