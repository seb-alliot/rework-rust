//! What the bot says of a server whose tag, emojis or stickers are seen here:
//! `/analytics/servers/{id}`, and `…/insights` on the members who wear its tag.
use runique::prelude::*;

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Answer {
    pub server: Server,
    pub tag_holders: Holders,
    pub assets: Assets,
    /// These two are missing from an answer kept from before they were added.
    pub profile: Option<Profile>,
    pub activity: Option<Activity>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Server {
    pub name: Option<String>,
    pub icon_url: Option<String>,
    pub banner_url: Option<String>,
    pub description: Option<String>,
    pub member_count: Option<i64>,
    pub online_count: Option<i64>,
    pub tag: Option<String>,
    pub badge_url: Option<String>,
    pub is_own_guild: bool,
    pub bot_present: bool,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Holders {
    pub count: i64,
    pub members: Vec<Holder>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Holder {
    pub user_id: String,
    pub name: String,
    pub username: Option<String>,
    pub avatar_url: Option<String>,
    pub tag: String,
    pub badge_url: Option<String>,
    pub updated_at: Option<DateTime<Utc>>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Assets {
    pub emojis: Vec<Asset>,
    pub stickers: Vec<Asset>,
    pub total_uses: f64,
    pub usage_by_day: Vec<Uses>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Asset {
    pub name: Option<String>,
    pub image_url: String,
    pub uses: f64,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Uses {
    pub date: String,
    pub count: f64,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Profile {
    pub default_invite: Option<Invite>,
    pub discovery_url: Option<String>,
    pub site_url: Option<String>,
    pub features: Vec<String>,
    pub created_at: Option<DateTime<Utc>>,
    pub premium_tier: Option<i64>,
    pub boost_count: Option<i64>,
    pub locale: Option<String>,
    pub verification_level: Option<i64>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Invite {
    pub code: String,
    pub url: String,
    /// `vanity`, `widget` or `tracked`.
    pub kind: String,
}

/// What its members do here, over 30 days.
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Activity {
    pub messages: f64,
    pub voice_hours: f64,
    pub active7d: f64,
    pub share_of_guild: Option<f64>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Insights {
    pub holders: Group,
    pub others: Group,
    pub activity_by_day: Vec<ActiveDay>,
    pub movement: Movement,
    pub overlap: Overlap,
    pub moderation: Moderation,
}

/// Those who wear the tag, or everyone else.
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Group {
    pub members: f64,
    pub active: f64,
    pub messages: f64,
    pub voice_minutes: f64,
    /// The messages read by the climate, and those found toxic.
    pub analyzed: f64,
    pub toxic: f64,
    pub sanctions: f64,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct ActiveDay {
    pub date: String,
    pub holders: f64,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Movement {
    pub joined30d: f64,
    pub left30d: f64,
    pub left_total: f64,
}

/// The members of both servers; unknown where the bot isn't.
#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Overlap {
    pub shared: Option<f64>,
    pub share: Option<f64>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Moderation {
    pub sanctions_by_type: Vec<Sanctions>,
    pub recent_sanctions: Vec<Sanction>,
    pub fleet: Fleet,
    pub rule: Option<Rule>,
    pub events: Vec<Event>,
    pub waves: i64,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Sanctions {
    #[serde(rename = "type")]
    pub kind: String,
    pub count: f64,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Sanction {
    #[serde(rename = "type")]
    pub kind: String,
    pub target_user_id: String,
    pub target_tag: Option<String>,
    pub reason: Option<String>,
    pub created_at: Option<DateTime<Utc>>,
}

/// What the other servers where Kotbo is made of it.
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Fleet {
    pub blocks: i64,
    pub wave_reports: i64,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Rule {
    pub effect: String,
    pub action: String,
    pub enabled: bool,
    pub expires_at: Option<DateTime<Utc>>,
}

/// A line of the journal of the tags' automod.
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Event {
    pub user_id: String,
    pub user_tag: Option<String>,
    pub trigger: String,
    pub action: String,
    pub status: String,
    pub created_at: Option<DateTime<Utc>>,
}
