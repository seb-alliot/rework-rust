//! `POST /dashboard/{guild_id}/analytics/ghosts/prune`: the cleanup of the silent members,
//! done by `guild::members::directory::ghost_members`. Who counts as one is in `formulaires::members`.
use runique::prelude::{
    serde_json::{Value, json},
    *,
};

use form_shared::settings_parts::{field_text, ids_sent, numbers_sent, several_ids};

const STATUSES: &str = "statuses";
const MEMBERS: &str = "userIds";
/// How many were seen in the preview, written by the member.
const COUNT: &str = "confirmCount";
const WHY: &str = "reason";

/// What `ghosts.js` fills in from the preview.
#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct SilentMembersCleanup {
    pub form: Forms,
}

impl SilentMembersCleanup {
    pub const NAME: &'static str = "silent_cleanup";

    pub fn sent(&self) -> Value {
        let mut sent = numbers_sent(&self.form, &[COUNT]);
        for name in [STATUSES, MEMBERS] {
            sent.insert(name.to_string(), json!(ids_sent(&self.form, name)));
        }
        let why = Some(field_text(&self.form, WHY)).filter(|why| !why.is_empty());
        if let Some(why) = why {
            sent.insert(WHY.to_string(), json!(why));
        }
        Value::Object(sent)
    }
}

impl FormAccess for SilentMembersCleanup {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        for name in [STATUSES, MEMBERS] {
            several_ids(form, name);
        }
        for name in [COUNT, WHY] {
            form.field(&TextField::plaintext(name));
        }
    }
}

impl RuniqueForm for SilentMembersCleanup {}
