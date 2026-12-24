//! `POST /dashboard/{guild_id}/planning/meetings/{item_id}/delete`: what goes with a
//! meeting.
use runique::prelude::*;

use crate::formulaires::shared::settings_parts::{ON, toggle, written};

const WITH_IT: [&str; 3] = ["deleteEvent", "deleteMessage", "deleteNotifications"];

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct MeetingRemoval {
    pub form: Forms,
}

impl MeetingRemoval {
    pub const NAME: &'static str = "meeting_removal";

    /// What the bot reads after the `?`.
    pub fn query(&self) -> String {
        let picked = WITH_IT.map(|name| format!("{name}={}", written(&self.form, name) == ON));
        picked.join("&")
    }
}

impl FormAccess for MeetingRemoval {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        for name in WITH_IT {
            toggle(form, name);
        }
    }
}

#[async_trait]
impl RuniqueForm for MeetingRemoval {}
