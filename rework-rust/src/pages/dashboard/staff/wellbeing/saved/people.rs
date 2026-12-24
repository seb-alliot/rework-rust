//! The people the cell follows.
use runique::prelude::*;

/// `/wellbeing/profiles`: who has a file of notes, without the viewer's own.
#[derive(Deserialize)]
pub struct Profiles {
    pub profiles: Vec<ProfileHeader>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileHeader {
    pub subject_user_id: String,
    pub subject_name: String,
    pub subject_left_at: Option<DateTime<Utc>>,
    pub note_count: usize,
    /// When the next of their notes is erased.
    pub next_expiry: Option<DateTime<Utc>>,
    #[serde(default)]
    pub tag_ids: Vec<String>,
}

/// `/wellbeing/profiles/{id}`: `None` until a first note is written. The bot
/// writes each opening down.
#[derive(Deserialize)]
pub struct OpenedProfile {
    pub profile: Option<Profile>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    pub subject_name: String,
    pub subject_left_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub tag_ids: Vec<String>,
    pub notes: Vec<ProfileNote>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileNote {
    pub id: String,
    pub author_id: String,
    pub author_name: String,
    pub content: String,
    /// About health or private life: kept less long, and out of sight until
    /// asked for.
    pub sensitive: bool,
    pub created_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
    pub extended_at: Option<DateTime<Utc>>,
    pub extended_by_name: Option<String>,
    pub extended_reason: Option<String>,
}
