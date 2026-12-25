//! `POST /api/admin/sites/{site_id}/suspend`: takes a site offline
//! (`administration::moderation::community_sites::suspend`). The page reads the refusals by
//! their code, and translates them.
use runique::prelude::*;

use base::common::web::sent_values::cut_text;
use entities_websites::community_site;
use form_shared::{leave_labels_to_page, name_field_as};

const LONGEST_REASON: usize = 500;
const REASON: &str = "suspended_reason";

#[form(schema = community_site, fields = [suspended_reason])]
pub struct SuspendedSite;

impl SuspendedSite {
    /// `save` changes the site of the address, `{site_id}`.
    pub const NAME: &'static str = "site";
}

#[async_trait]
impl RuniqueForm for SuspendedSite {
    fn customize(form: &mut Forms) {
        if let Some(reason) = form.field_mut(REASON) {
            reason.set_required(true, Some("reason_required"));
        }
        leave_labels_to_page(form);
        name_field_as(form, REASON, "reason");
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        if name == REASON {
            let reason = cut_text(self.form.fields()[name].value(), LONGEST_REASON).to_string();
            self.add_value(name, &reason);
        }
        true
    }
}
