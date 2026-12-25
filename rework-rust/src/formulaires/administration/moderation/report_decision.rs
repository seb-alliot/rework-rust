//! `PATCH /api/admin/sites/reports/{report_id}`: settles a report on a site, or
//! opens it again (`administration::moderation::community_sites::decide_report`).
use runique::prelude::*;

use entities_websites::site_report;
use form_shared::leave_labels_to_page;

#[form(schema = site_report, fields = [status])]
pub struct ReportDecision;

impl ReportDecision {
    /// `save` changes the report of the address, `{report_id}`.
    pub const NAME: &'static str = "report";
}

impl RuniqueForm for ReportDecision {
    fn customize(form: &mut Forms) {
        if let Some(status) = form.field_mut("status") {
            // A code, which the page translates.
            status.set_required(true, Some("invalid_field"));
        }
        leave_labels_to_page(form);
    }
}
