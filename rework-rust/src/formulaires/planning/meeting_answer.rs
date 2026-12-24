//! `POST /dashboard/{guild_id}/planning/meetings/{item_id}/answer`: why the member won't
//! come. The other answers are buttons.
use runique::prelude::{
    serde_json::{Value, json},
    *,
};

use form_shared::sent_columns::as_typed;
use form_shared::settings_parts::field_text;

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct MeetingAnswer {
    pub form: Forms,
}

impl MeetingAnswer {
    pub const NAME: &'static str = "meeting_answer";

    /// What the bot reads.
    pub fn body(&self) -> Value {
        json!({ "status": "EXCUSED", "note": field_text(&self.form, "note") })
    }
}

impl FormAccess for MeetingAnswer {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        as_typed(form, &["note"]);
    }
}

#[async_trait]
impl RuniqueForm for MeetingAnswer {}
