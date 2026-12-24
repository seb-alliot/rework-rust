//! The cases of the network and the distress signals.
use runique::prelude::*;

/// `/wellbeing/signals`: the messages where the bot saw words of distress,
/// which the cell hasn't looked at yet.
#[derive(Deserialize)]
pub struct DistressSignals {
    pub signals: Vec<DistressSignal>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DistressSignal {
    pub id: String,
    pub user_id: String,
    pub user_name: String,
    pub url: String,
    pub created_at: DateTime<Utc>,
}

/// `/wellbeing/network/cases`: the cases of other servers entrusted to the
/// member, without what they hold.
#[derive(Deserialize)]
pub struct EntrustedCases {
    pub cases: Vec<EntrustedCase>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EntrustedCase {
    pub id: String,
    pub guild_name: String,
    pub title: String,
    pub category: String,
    pub severity: String,
    pub status: String,
}

/// `/wellbeing/network/cases/{id}`: what its referent reads.
#[derive(Deserialize)]
pub struct EntrustedAnswer {
    pub item: EntrustedItem,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EntrustedItem {
    pub id: String,
    pub subject_name: String,
    pub summary: String,
    #[serde(default)]
    pub notes: Vec<NetworkNote>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkNote {
    pub author_name: String,
    pub content: String,
    pub created_at: DateTime<Utc>,
}

/// `/wellbeing/network/pool`: the members of the other cells of the network a
/// case may be entrusted to. Not `available` out of a network, or while the
/// cell doesn't share with it.
#[derive(Deserialize)]
pub struct NetworkPool {
    pub available: bool,
    #[serde(default)]
    pub candidates: Vec<NetworkMember>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkMember {
    pub user_id: String,
    pub guild_id: String,
    pub name: String,
    pub guild_name: String,
    /// The cases they follow already.
    pub active: i64,
}
