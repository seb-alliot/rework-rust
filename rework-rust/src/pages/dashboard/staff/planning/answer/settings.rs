//! What the bot answers about the rights, the absences and who is told of them.
use runique::prelude::*;

/// `/absences/superiors`
#[derive(Default, Deserialize)]
pub struct Superiors {
    pub superiors: Vec<Superior>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Superior {
    pub user_id: String,
    pub display_name: String,
    pub grade: Option<String>,
    pub reason: String,
}

/// `/calls/config`
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Calls {
    pub config: CallRights,
    pub can_create: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CallRights {
    pub mode: String,
    #[serde(default)]
    pub allowed_role_ids: Vec<String>,
    #[serde(default)]
    pub allowed_user_ids: Vec<String>,
}

/// `/absences/config`
#[derive(Deserialize)]
pub struct AbsenceConfig {
    config: Option<AbsenceSettings>,
}

#[derive(Deserialize)]
struct AbsenceSettings {
    metadata: Option<AbsenceMetadata>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AbsenceMetadata {
    require_approval: Option<bool>,
}

/// `/absences/ical-link`
#[derive(Deserialize)]
pub struct CalendarLink {
    pub path: String,
}

impl AbsenceConfig {
    pub fn requires_approval(&self) -> bool {
        self.config
            .as_ref()
            .and_then(|config| config.metadata.as_ref())
            .and_then(|metadata| metadata.require_approval)
            .unwrap_or(false)
    }
}
