//! Who comes to the site, and the votes it brings.
use runique::prelude::Deserialize;

/// `GET …/analytics?days=`.
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct AnalyticsAnswer {
    pub report: Report,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Report {
    pub funnel: Funnel,
    pub totals: Totals,
    pub previous: Totals,
    pub daily: Vec<Day>,
    pub pages: Vec<ReadPage>,
    pub referrers: Vec<Referrer>,
    pub devices: Vec<Device>,
}

/// Visitors, clicks on "Join", arrivals, and those still there a week later.
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Funnel {
    pub visitors: i64,
    pub clickers: i64,
    pub clicks: i64,
    pub arrivals: i64,
    /// The arrivals old enough to tell whether they stayed.
    pub eligible: i64,
    pub retained: i64,
    /// Whether the arrivals can be told from the site's own invitation.
    pub attributable: bool,
    pub sources: Vec<JoinSource>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct JoinSource {
    pub source: String,
    pub clicks: i64,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Totals {
    pub views: i64,
    pub visitors: i64,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Day {
    pub date: String,
    pub views: i64,
    pub visitors: i64,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct ReadPage {
    pub path: String,
    pub views: i64,
    pub visitors: i64,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Referrer {
    pub host: String,
    pub views: i64,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Device {
    pub device: String,
    pub views: i64,
}

/// `GET …/votes`.
#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct VotesAnswer {
    pub vote_sites: Vec<VoteSite>,
    pub top_voters: Vec<Voter>,
}

/// A ranking site where the members vote for the server.
#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct VoteSite {
    pub id: String,
    pub provider: String,
    pub label: String,
    pub vote_url: String,
    pub cooldown_hours: i64,
    pub enabled: bool,
    /// Whether the key that checks the votes is saved.
    pub has_key: bool,
    /// top.gg: the address and the secret to paste in its own dashboard.
    pub webhook_url: Option<String>,
    pub webhook_secret: Option<String>,
    #[serde(rename = "votes30d")]
    pub votes_30d: i64,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Voter {
    pub votes: i64,
    pub name: String,
    pub avatar_url: Option<String>,
}
