//! What the forms of several themes do beyond a single call to Runique.
mod action_form;
mod lists;
pub mod page_form;
pub mod role_tier_lines;
pub mod settings_parts;
mod typed_word;

use runique::{prelude::*, translation::t};

use crate::common::response::Failure;

pub use action_form::ActionForm;
pub use lists::{ids_in, once_each, texts_in, texts_kept_in};
pub use typed_word::add_typed_word;

/// Refuses the field `name` with the text `why`. Always `false`, the answer of
/// a `clean_field`.
pub fn refuse(form: &mut Forms, name: &str, why: &str) -> bool {
    refuse_saying(form, name, t(why).into_owned())
}

/// `refuse` with a text that holds values.
pub fn refuse_saying(form: &mut Forms, name: &str, why: String) -> bool {
    if let Some(field) = form.field_mut(name) {
        field.set_error(why);
    }
    false
}

/// Why `form` is refused, for a button: nothing shows the errors of its fields.
pub fn why_refused(form: &Forms) -> Failure {
    let why = form.errors().into_values().next().unwrap_or_default();
    Failure::refused(StatusCode::BAD_REQUEST, &why)
}

/// Takes out the labels an entity gives its fields: the page writes them.
pub fn leave_labels_to_page(form: &mut Forms) {
    for (_, field) in form.fields_mut() {
        field.set_label("");
    }
}

/// Keeps `sent` as the name of the field in the page and in what it sends,
/// where the entity calls it `column`. The form still calls it `column`.
pub fn sent_as(form: &mut Forms, column: &str, sent: &str) {
    if let Some(field) = form.field_mut(column) {
        field.set_name(sent);
    }
}

/// Names the fields of `F` as the pages send them: `alert_channel_id` comes as
/// `alertChannelId`. `sent_as` then corrects those that differ.
pub fn sent_in_camel_case<F: ModelForm>(form: &mut Forms) {
    for column in F::fields().unwrap_or_default() {
        let mut words = column.split('_');
        let mut sent = words.next().unwrap_or_default().to_string();
        for word in words {
            let (first, rest) = word.split_at(word.len().min(1));
            sent.push_str(&first.to_ascii_uppercase());
            sent.push_str(rest);
        }
        sent_as(form, column, &sent);
    }
}
