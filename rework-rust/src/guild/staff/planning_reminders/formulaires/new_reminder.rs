//! `POST /dashboard/{guild_id}/planning/new/reminder` and `…/planning/reminders`: what a
//! member asks to be reminded of (`guild::planning_reminders::create`, which checks it).
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
};

use entities_team::staff_reminder;
use form_shared::{
    leave_labels_to_page, sent_in_camel_case,
    settings_parts::{field_text, id_sent},
};

#[form(
    schema = staff_reminder,
    fields = [message, target_time, repeat, channel_id, task_id, call_id, meeting_id]
)]
pub struct NewReminder;

impl NewReminder {
    pub const NAME: &'static str = "reminder";

    /// What the route reads. `instant` gives the moment of the time written.
    pub fn body(&self, instant: impl Fn(&str) -> Option<DateTime<Utc>>) -> Value {
        json!({
            "message": field_text(&self.form, "message"),
            "targetTime": instant(field_text(&self.form, "target_time")),
            "repeat": field_text(&self.form, "repeat"),
            "channelId": id_sent(&self.form, "channel_id"),
            "taskId": id_sent(&self.form, "task_id"),
            "callId": id_sent(&self.form, "call_id"),
            "meetingId": id_sent(&self.form, "meeting_id"),
        })
    }
}

#[async_trait]
impl RuniqueForm for NewReminder {
    fn customize(form: &mut Forms) {
        // The time is written on the server's clock.
        for name in ["message", "target_time"] {
            form.field(&TextField::plaintext(name));
            if let Some(field) = form.field_mut(name) {
                field.set_required(true, Some(&t("api.reminder_incomplete")));
            }
        }
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
    }
}
