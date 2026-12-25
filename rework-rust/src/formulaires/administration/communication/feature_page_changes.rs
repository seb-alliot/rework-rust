//! `PUT /api/admin/feature-pages/{page_id}`: what changes on a page of Kotbo's
//! website (`administration::communication::feature_pages::edit`). The key never changes. The
//! route gives both addresses, sent together as `slug`, and the `content` once
//! read.
use runique::prelude::*;

use super::website_page::clean_page_field;
use entities_settings::feature_page;
use form_shared::leave_labels_to_page;

/// In the order of the route.
#[form(
    schema = feature_page,
    fields = [content, slug_fr, slug_en, modules, published, position]
)]
pub struct FeaturePageChanges;

impl FeaturePageChanges {
    /// `save` changes the page of the address, `{page_id}`.
    pub const NAME: &'static str = "page";
}

#[async_trait]
impl RuniqueForm for FeaturePageChanges {
    /// What is left empty stays as it is.
    fn customize(form: &mut Forms) {
        for name in ["content", "slug_fr", "slug_en", "position"] {
            form.field_required(name, false);
        }
        leave_labels_to_page(form);
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        clean_page_field(self, name)
    }
}
