//! What a new page of Kotbo's website and a page changed have in common
//! (`administration::communication::feature_pages`).
use runique::prelude::{
    serde_json::{Value, json},
    *,
};

use base::common::web::sent_values::{cut_text, text};
use form_shared::{once_each, refuse};

const LONGEST_SLUG: usize = 80;
const MOST_MODULES: usize = 10;
const LONGEST_MODULE: usize = 60;

/// The `clean_field` of the fields both forms have.
pub(super) fn clean_page_field(form: &mut impl RuniqueForm, name: &str) -> bool {
    let sent = form.forms().fields()[name].value();
    let kept = match name {
        _ if sent.is_empty() => return true,
        "slug_fr" | "slug_en" => {
            let slug = sent.to_lowercase();
            if !is_slug(&slug) {
                let why = match name {
                    "slug_fr" => "api.feature_page_slug_fr_invalid",
                    _ => "api.feature_page_slug_en_invalid",
                };
                return refuse(form.forms_mut(), name, why);
            }
            slug
        }
        // Each once, among the first sent.
        "modules" => {
            let sent: Vec<Value> = serde_json::from_str(sent).unwrap_or_default();
            let modules = sent.iter().take(MOST_MODULES);
            let modules =
                modules.map(|sent| cut_text(text(Some(sent)), LONGEST_MODULE).to_string());
            json!(once_each(modules.filter(|name| !name.is_empty()))).to_string()
        }
        _ => return true,
    };
    form.add_value(name, &kept);
    true
}

/// Words of letters and digits joined by `-`.
fn is_slug(slug: &str) -> bool {
    let is_plain = |byte: u8| byte.is_ascii_lowercase() || byte.is_ascii_digit();
    slug.len() <= LONGEST_SLUG
        && slug
            .split('-')
            .all(|word| !word.is_empty() && word.bytes().all(is_plain))
}
