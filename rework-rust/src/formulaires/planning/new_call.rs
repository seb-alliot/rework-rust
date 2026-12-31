//! `POST /dashboard/{guild_id}/planning/new/call`: a call, once or several times.
use runique::{
    chrono::NaiveDateTime,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::repetition::{self, time_sent, times};
use form_shared::{
    sent_columns::as_typed,
    settings_parts::{ON, field_text, id_sent, ids_sent, several_ids, toggle},
};

const FIELDS: [&str; 6] = [
    "title",
    "description",
    "scheduledAt",
    "channelMode",
    "channelType",
    "discordChannelId",
];
const CREATED: &str = "CREATE_NEW";
const TEMPORARY: &str = "isTempChannel";
const GUESTS: &str = "inviteeUserIds";

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct NewCall {
    pub form: Forms,
}

impl NewCall {
    pub const NAME: &'static str = "call";

    /// How many are planned.
    pub fn times(&self) -> u8 {
        times(&self.form)
    }

    /// What the bot reads, for the `index`th one.
    pub fn body(&self, index: u8, instant: &impl Fn(NaiveDateTime) -> DateTime<Utc>) -> Value {
        let form = &self.form;
        // The box is only shown for a channel to create.
        let is_kept =
            field_text(form, "channelMode") == CREATED && field_text(form, TEMPORARY) != ON;
        json!({
            "title": field_text(form, "title"),
            "description": field_text(form, "description"),
            "scheduledAt": time_sent(form, "scheduledAt", index, instant),
            "channelMode": field_text(form, "channelMode"),
            "channelType": id_sent(form, "channelType"),
            "discordChannelId": id_sent(form, "discordChannelId"),
            "isTempChannel": !is_kept,
            GUESTS: ids_sent(form, GUESTS),
        })
    }
}

impl FormAccess for NewCall {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        as_typed(form, &FIELDS);
        as_typed(form, &repetition::FIELDS);
        toggle(form, TEMPORARY);
        several_ids(form, GUESTS);
    }
}

#[async_trait]
impl RuniqueForm for NewCall {}
