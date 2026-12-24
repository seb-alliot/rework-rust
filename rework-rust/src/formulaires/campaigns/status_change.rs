//! `POST /api/dashboard/guilds/{guild_id}/campaigns/{campaign_id}/status`:
//! starts a campaign, cancels it or makes it a draft again
//! (`guild::campaigns::changes::change_status`).
use runique::{prelude::*, translation::t};

use crate::{
    entities::campaign,
    formulaires::shared::{leave_labels_to_page, refuse},
};

const REFUSED: &str = "api.campaign_status_refused";
/// The bot alone says that a campaign runs, then that it is over.
const WANTED: [&str; 3] = ["SCHEDULED", "CANCELLED", "DRAFT"];

#[form(schema = campaign, fields = [status])]
pub struct StatusChange;

impl StatusChange {
    pub const NAME: &'static str = "campaign_status";
}

#[async_trait]
impl RuniqueForm for StatusChange {
    fn customize(form: &mut Forms) {
        if let Some(status) = form.field_mut("status") {
            status.set_required(true, Some(&t(REFUSED)));
        }
        leave_labels_to_page(form);
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        name != "status"
            || WANTED.contains(&self.form.fields()[name].value())
            || refuse(self.forms_mut(), name, REFUSED)
    }
}
