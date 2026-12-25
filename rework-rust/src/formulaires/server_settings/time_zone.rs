//! `PATCH /api/dashboard/guilds/{guild_id}/timezone`: the time the server lives
//! by (`guild::timezone`).
use runique::{
    prelude::{serde_json::Value, *},
    translation::t,
};

use base::common::scheduling::time_zones;
use entities_servers::guild;
use form_shared::{leave_labels_to_page, refuse};

const INVALID: &str = "api.timezone_invalid";

#[form(schema = guild, fields = [timezone])]
pub struct TimeZone;

impl TimeZone {
    /// `save` changes the server of the address, `{guild_id}`.
    pub const NAME: &'static str = "guild";

    /// For the page, never before the validation: the old names aren't offered,
    /// but the route takes them. `saved`: the one of the server.
    pub fn offer_zones(&mut self, saved: &str) {
        let current = time_zones::current(saved);
        let zones = time_zones::time_zone_choices(current)
            .into_iter()
            .map(|zone| (zone.to_string(), zone.replace('_', " ")))
            .collect();
        self.add_value("timezone", current);
        self.form.field_choices("timezone", "", zones);
    }
}

#[async_trait]
impl RuniqueForm for TimeZone {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        if let Some(zone) = form.field_mut("timezone") {
            zone.set_required(true, Some(t(INVALID).as_ref()));
        }
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        let is_known = name != "timezone"
            || self
                .cleaned::<String>(name)
                .is_some_and(|zone| time_zones::known(&Value::from(zone)).is_some());
        is_known || refuse(&mut self.form, name, INVALID)
    }
}
