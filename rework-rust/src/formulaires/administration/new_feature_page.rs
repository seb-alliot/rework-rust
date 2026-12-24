//! `POST /api/admin/feature-pages`: a page of Kotbo's website
//! (`administration::feature_pages::add`). The route gives both addresses, sent
//! together as `slug`, and the `content` once read.
use runique::{prelude::*, translation::t};

use super::website_page::clean_page_field;
use crate::{
    entities::feature_page,
    formulaires::shared::{leave_labels_to_page, refuse},
};

const LONGEST_KEY: usize = 60;
const KEY_INVALID: &str = "api.feature_page_key_invalid";

/// In the order of the route.
#[form(
    schema = feature_page,
    fields = [key, content, slug_fr, slug_en, modules, published, position]
)]
pub struct NewFeaturePage;

impl NewFeaturePage {
    pub const NAME: &'static str = "new_page";
}

/// Lowercase letters, digits and `_`.
fn is_key(key: &str) -> bool {
    let is_plain = |byte: u8| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_';
    key.len() <= LONGEST_KEY && key.bytes().all(is_plain)
}

#[async_trait]
impl RuniqueForm for NewFeaturePage {
    fn customize(form: &mut Forms) {
        for (name, why) in [
            ("key", KEY_INVALID),
            ("slug_fr", "api.feature_page_slug_fr_invalid"),
            ("slug_en", "api.feature_page_slug_en_invalid"),
        ] {
            if let Some(field) = form.field_mut(name) {
                field.set_required(true, Some(&t(why)));
            }
        }
        form.field_required("position", false);
        leave_labels_to_page(form);
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        if name != "key" {
            return clean_page_field(self, name);
        }
        let key = self.form.fields()[name].value().to_lowercase();
        if !is_key(&key) {
            return refuse(self.forms_mut(), name, KEY_INVALID);
        }
        self.add_value(name, &key);
        true
    }
}
