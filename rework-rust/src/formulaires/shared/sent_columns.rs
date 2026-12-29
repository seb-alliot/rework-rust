//! What the forms taken from a model share once a page sends them: the check of the
//! whole form, and what it changes of a row.
use std::collections::HashSet;

use runique::{
    http::request::Request as Page,
    prelude::{serde_json::json, *},
    sea_orm::ActiveValue,
};

use super::{
    lists::texts_in,
    settings_parts::{field_text, ids_sent, is_saved, save_only},
    why_refused,
};
use base_web::response::Failure;

/// `form` once its token and its fields are checked; else its first refusal, in the
/// order of its fields.
pub async fn checked<F: RuniqueForm>(
    form: F,
    request: &Page,
) -> Result<ValidationForm<F>, Failure> {
    let form = match ValidationForm::try_form(form, request).await {
        Ok(form) => return Ok(form),
        Err(form) => form,
    };
    let mut fields = form.forms().fields().values();
    let first = fields.find_map(|field| field.error().cloned());
    Err(match first {
        Some(why) => Failure::refused(StatusCode::BAD_REQUEST, &why),
        None => why_refused(form.forms()),
    })
}

/// Texts kept as they are written, `<…>` included. None of them is required.
pub fn as_typed(form: &mut Forms, names: &[&str]) {
    for name in names {
        form.field(&TextField::plaintext(name));
    }
}

/// Leaves as they are the columns of `F` whose field the browser didn't send. `boxes`
/// aren't sent either when they are off: they are always written. After `request.form`.
pub fn keep_unsent<F: ModelForm>(form: &mut Forms, request: &Page, boxes: &[&str]) {
    let sent = request.prisme.checked_data();
    let mut columns: HashSet<String> = HashSet::new();
    for (column, field) in form.fields() {
        let is_sent = sent.is_some_and(|sent| sent.contains_key(field.name()));
        if is_sent || boxes.contains(&column.as_str()) {
            columns.insert(column.clone());
        }
    }
    save_only::<F>(form, |column| columns.contains(column));
}

/// `value` for the column `name`, unless the form leaves it as it is.
pub fn if_saved<T>(form: &Forms, name: &str, value: T) -> ActiveValue<T>
where
    T: Into<runique::sea_orm::Value>,
{
    if is_saved(form, name) {
        Set(value)
    } else {
        NotSet
    }
}

/// What the field `name` holds, `None` when it is empty.
pub fn words_or_none(form: &Forms, name: &str) -> Option<String> {
    let words = field_text(form, name);
    (!words.is_empty()).then(|| words.to_string())
}

/// Writes the ids sent one by one as the list their column holds: Runique refuses a form
/// whose text doesn't read as its column. In `clean_field`; `listed` then reads them.
pub fn as_list(form: &mut Forms, name: &str) {
    let ids = json!(ids_sent(form, name));
    form.add_value(name, &ids.to_string());
}

/// The values of a list written by `as_list`.
pub fn listed(form: &Forms, name: &str) -> Vec<String> {
    texts_in(field_text(form, name))
}

/// Brings the numbers `names` back to whole ones their columns can hold, before their
/// fields refuse them: `2.5` is 2. After `request.form`.
pub fn make_whole(form: &mut Forms, names: &[&str]) {
    for name in names {
        let number = field_text(form, name).replace(',', ".").parse::<f64>();
        if let Some(number) = number.ok().filter(|number| number.is_finite()) {
            // Beyond what the column holds, the nearest it can.
            form.add_value(name, &(number as i32).to_string());
        }
    }
}
