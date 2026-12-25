//! `POST /api/site/{site_id}/report`: a visitor reports a page
//! (`guild::community_site::reports::add`). Neither an address nor an account is
//! kept.
use runique::prelude::*;

use base::common::{web::sent_values::cut_text, writing::format::is_row_id};
use entities_websites::site_report;
use form_shared::{leave_labels_to_page, sent_in_camel_case};

const LONGEST_PAGE_ID: usize = 40;
const LONGEST_PATH: usize = 300;
const LONGEST_DETAILS: usize = 2_000;

#[form(schema = site_report, fields = [reason, page_id, path, details])]
pub struct SiteReport;

impl SiteReport {
    pub const NAME: &'static str = "site_report";
}

#[async_trait]
impl RuniqueForm for SiteReport {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        let sent = self.form.fields()[name].value();
        let kept = match name {
            "page_id" => Some(cut_text(sent, LONGEST_PAGE_ID)).filter(|id| is_row_id(id)),
            "path" => Some(cut_text(sent, LONGEST_PATH)),
            "details" => Some(cut_text(sent, LONGEST_DETAILS)),
            _ => return true,
        };
        let kept = kept.unwrap_or_default().to_string();
        self.add_value(name, &kept);
        true
    }
}
