//! `POST /api/dashboard/guilds/{guild_id}/detections/{user_id}/link`: a
//! detection was right, both accounts are of one member
//! (`guild::members::double_accounts::link_detected`).
use runique::{prelude::*, translation::t};

use super::pair::{FIRST, SECOND, sort};
use crate::{
    entities::linked_account,
    formulaires::shared::{leave_labels_to_page, sent_as},
};

/// The reason kept when none is given.
const USUAL_REASON: &str = "Lié depuis le dashboard (détection).";

#[form(schema = linked_account, fields = [user2_id, reason, user1_id])]
pub struct DetectedAccount;

impl DetectedAccount {
    pub const NAME: &'static str = "link";
}

#[async_trait]
impl RuniqueForm for DetectedAccount {
    fn customize(form: &mut Forms) {
        form.field(&HiddenField::new(FIRST));
        leave_labels_to_page(form);
        sent_as(form, SECOND, "altUserId");
        if let Some(other) = form.field_mut(SECOND) {
            other.set_required(true, Some(&t("api.detection_alt_missing")));
        }
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        if name == "reason" && self.cleaned::<String>(name).is_none() {
            self.add_value(name, USUAL_REASON);
        }
        true
    }

    async fn clean(&mut self) -> Result<(), StrMap> {
        sort(self)
    }
}
