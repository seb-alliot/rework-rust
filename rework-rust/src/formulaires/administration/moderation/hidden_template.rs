//! `POST /api/admin/sites/templates/{template_id}/hidden`: hides a template
//! from the gallery, or puts it back
//! (`administration::moderation::community_sites::hide_template`).
use runique::prelude::*;

use entities_websites::site_template;
use form_shared::leave_labels_to_page;

#[form(schema = site_template, fields = [hidden])]
pub struct HiddenTemplate;

impl HiddenTemplate {
    /// `save` changes the template of the address, `{template_id}`.
    pub const NAME: &'static str = "template";
}

#[async_trait]
impl RuniqueForm for HiddenTemplate {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
    }

    /// Back in the gallery, its reports are cleared: they were answered.
    async fn clean(&mut self) -> Result<(), StrMap> {
        if self.cleaned::<bool>("hidden") != Some(true) {
            self.add_value("reporter_ids", "[]");
        }
        Ok(())
    }
}
