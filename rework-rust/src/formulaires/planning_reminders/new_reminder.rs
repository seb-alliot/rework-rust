//! `POST /api/dashboard/guilds/{guild_id}/reminders`: what a member asks to be
//! reminded of (`guild::planning_reminders::create`).
use runique::{prelude::*, translation::t};

use crate::{
    common::db::now,
    entities::staff_reminder,
    formulaires::shared::{leave_labels_to_page, refuse, sent_in_camel_case},
};

#[form(
    schema = staff_reminder,
    fields = [message, target_time, channel_id, task_id, call_id, meeting_id]
)]
pub struct NewReminder;

impl NewReminder {
    pub const NAME: &'static str = "reminder";
}

#[async_trait]
impl RuniqueForm for NewReminder {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
        for name in ["message", "target_time"] {
            if let Some(field) = form.field_mut(name) {
                field.set_required(true, Some(&t("api.reminder_incomplete")));
            }
        }
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        name != "target_time"
            || self.cleaned::<NaiveDateTime>(name) > Some(now())
            || refuse(self.forms_mut(), name, "api.reminder_time_invalid")
    }
}
