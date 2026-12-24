//! `POST /dashboard/{guild_id}/planning/meetings/{item_id}/answer`: why the member won't
//! come. The other answers are buttons.
use runique::prelude::{
    serde_json::{Value, json},
    *,
};

use super::plain_fields;
use crate::formulaires::shared::settings_parts::written;

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct MeetingAnswer {
    pub form: Forms,
}

impl MeetingAnswer {
    pub const NAME: &'static str = "meeting_answer";

    /// What the bot reads.
    pub fn body(&self) -> Value {
        json!({ "status": "EXCUSED", "note": written(&self.form, "note") })
    }
}

impl FormAccess for MeetingAnswer {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        plain_fields(form, &["note"]);
    }
}

#[async_trait]
impl RuniqueForm for MeetingAnswer {}
