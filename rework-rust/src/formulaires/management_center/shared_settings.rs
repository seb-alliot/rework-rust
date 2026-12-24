//! `POST /dashboard/{guild_id}/management/settings`: the channels, the roles and
//! the switches of the whole server.
use runique::prelude::{
    serde_json::{Map, Value, json},
    *,
};

/// Named as `guild::settings::write` reads them.
const PLACES: [&str; 11] = [
    "logChannelId",
    "regulationChannelId",
    "meetingAnnouncementChannelId",
    "meetingVoiceChannelId",
    "digestChannelId",
    "publicChannelId",
    "configChannelId",
    "newsChannelId",
    "moderatorRoleId",
    "baseStaffRoleId",
    "testStaffRoleId",
];
const SWITCHES: [&str; 2] = ["githubReleasesEnabled", "crossServerSanctionsEnabled"];

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct SharedSettings {
    pub form: Forms,
}

impl SharedSettings {
    pub const NAME: &'static str = "shared_settings";

    /// What `guild::settings::write` takes: a list left empty takes the channel
    /// or the role away.
    pub fn changes(&self) -> Value {
        let places = PLACES
            .iter()
            .map(|name| (*name, json!(self.cleaned::<String>(name))));
        let switches = SWITCHES.iter().map(|name| {
            let is_on = self.cleaned::<bool>(name).unwrap_or_default();
            (*name, json!(is_on))
        });
        let changes: Map<String, Value> = places
            .chain(switches)
            .map(|(name, value)| (name.to_string(), value))
            .collect();
        Value::Object(changes)
    }
}

impl FormAccess for SharedSettings {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        // Drawn by the page, as its lists and its switches.
        for name in PLACES {
            form.field(&TextField::text(name));
        }
        for name in SWITCHES {
            form.field(&BooleanField::new(name).checked_value("on"));
        }
    }
}

impl RuniqueForm for SharedSettings {}
