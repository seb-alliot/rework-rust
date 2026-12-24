//! `POST /dashboard/{guild_id}/announcement/thread/steps/save`: the messages sent one
//! after the other in the thread. The bot replaces them all at once
//! (`PUT /welcome-thread/steps`): they are saved together.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t};

use super::in_row;
use crate::formulaires::shared::settings_parts::{ids_sent, several_ids};

/// The messages, by their number, in their order.
const ORDER: &str = "step";

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct ThreadSteps {
    pub form: Forms,
}

impl ThreadSteps {
    pub const NAME: &'static str = "thread_steps";

    /// What the bot reads, or why it can't be saved. `sent`: everything the form
    /// holds, for the messages.
    pub fn body(&self, sent: &StrMap) -> Result<Value, String> {
        let mut steps = Vec::new();
        for at in ids_sent(&self.form, ORDER) {
            let part = |name: &str| in_row(sent, ORDER, &at, name);
            let or_none = |name: &str| Some(part(name)).filter(|text| !text.is_empty());
            let content = part("content");
            if content.is_empty() {
                let why = t("dashboard.announcements_thread_sequence_empty_content_error");
                return Err(why.into_owned());
            }
            steps.push(json!({
                "content": content,
                "name": or_none("name"),
                "avatarUrl": or_none("avatarUrl"),
                "delayMs": part("delayMs").parse::<f64>().ok(),
            }));
        }
        Ok(json!({ "steps": steps }))
    }
}

impl FormAccess for ThreadSteps {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        several_ids(form, ORDER);
    }
}

impl RuniqueForm for ThreadSteps {}
