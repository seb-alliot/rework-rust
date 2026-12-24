//! `POST /api/dashboard/guilds/{guild_id}/events`: an event, a draft until it
//! is published (`guild::events::creation::create`).
use runique::{prelude::*, translation::t};

use crate::{
    common::sent_values::date_in,
    entities::event::{self, EventType},
    formulaires::shared::{leave_labels_to_page, sent_as, sent_in_camel_case},
};

/// What only an announced event keeps.
const ANNOUNCED: [&str; 3] = ["announcement_channel_id", "form_id", "trigger_value"];

#[form(
    schema = event,
    fields = [
        title, channel_id, announcement_channel_id, kind, description, form_id, trigger_value
    ]
)]
pub struct NewEvent;

impl NewEvent {
    pub const NAME: &'static str = "event";
}

#[async_trait]
impl RuniqueForm for NewEvent {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
        sent_as(form, "kind", "type");
        sent_as(form, "trigger_value", "startTime");
        for (name, why) in [
            ("title", "api.event_title_missing"),
            ("kind", "api.event_type_invalid"),
        ] {
            if let Some(field) = form.field_mut(name) {
                field.set_required(true, Some(&t(why)));
            }
        }
    }

    /// Members sign up to an announced event, the others are played in a
    /// channel. With a date, the bot publishes the event by itself: one it
    /// couldn't read would never be.
    async fn clean(&mut self) -> Result<(), StrMap> {
        let kind = self.cleaned_enum::<EventType>("kind");
        if !matches!(kind, Some(EventType::Custom | EventType::Tournament)) {
            for name in ANNOUNCED {
                self.add_value(name, "");
            }
            return Ok(());
        }
        self.add_value("channel_id", "");
        let Some(start) = self.cleaned::<String>("trigger_value") else {
            self.add_value("trigger_status", "TRIGGERED");
            return Ok(());
        };
        if date_in(&start).is_none() {
            let why = t("api.event_start_unreadable").into_owned();
            return Err(StrMap::from([("trigger_value".to_string(), why)]));
        }
        self.add_value("trigger_type", "SCHEDULED")
            .add_value("trigger_status", "PENDING");
        Ok(())
    }
}
