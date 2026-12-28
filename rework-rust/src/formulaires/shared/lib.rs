//! The forms of Kotbo's pages, as Runique forms. Those of a module of `src/guild/` are with
//! it, in its folder `formulaires`; the others are in `src/formulaires/`, one crate for each
//! theme (`forms_<theme>`). Here is what several of them use.
//!
//! A form whose fields are columns of an entity comes from it, with
//! `#[form(schema = …, fields = […])]`. Its rules are said with Runique:
//! `customize` for what the entity says too strongly or not at all,
//! `clean_field` for the rule of a field, `clean` for what goes across several.
//! `sent_as` keeps the names the page and the route know. A form without
//! columns is written by hand.
//!
//! A form holds the rules of the route it is sent to, with its texts. The
//! handler keeps the rights, the database, Discord, the journal, what it tells
//! the bot, its answer, and the rules Runique can't express:
//!
//! 1. `request.form::<F>(F::NAME)`, then `add_value` for the columns the page
//!    doesn't send;
//! 2. `ValidationForm::try_form`, which refuses what the form alone can judge;
//! 3. `save`.
//!
//! The page keeps its own markup (labels, hints, buttons) and
//! puts `{% form.x.field %}` in place of the control, in a parent of the class
//! `bare-fields`, or in the `field` component that has its label.
mod action_form;
mod lists;
pub mod menu_pin;
pub mod page_form;
pub mod role_access;
pub mod role_tier_lines;
pub mod sent_columns;
pub mod settings_parts;

use runique::{prelude::*, translation::t};

use base_web::response::Failure;

pub use action_form::ActionForm;
pub use lists::{once_each, texts_in};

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

/// The text `name` of the dashboard, in the member's language.
pub fn dashboard_text(name: &str) -> String {
    t(&format!("dashboard.{name}")).into_owned()
}

/// Why `form` is refused, for a button: nothing shows the errors of its fields.
pub fn why_refused(form: &Forms) -> Failure {
    let why = form.errors().into_values().next().unwrap_or_default();
    Failure::refused(StatusCode::BAD_REQUEST, &why)
}

/// Why `form` is refused, by the first of its fields that is.
pub fn first_refusal(form: &Forms) -> String {
    let told = form.fields().values().find_map(|field| field.error());
    told.map(ToString::to_string)
        .or_else(|| form.errors().into_values().next())
        .unwrap_or_default()
}

/// Tells `form`, called `name`, that its `save` changes the row whose key, the column
/// `key`, is `id`: the address calls it otherwise.
pub fn save_in_row(form: &mut Forms, name: &str, key: &str, id: &str) {
    let row = StrMap::from([(format!("{name}_{key}"), id.to_string())]);
    form.set_path_params(&row);
}

/// Takes out the labels an entity gives its fields: the page writes them.
pub fn leave_labels_to_page(form: &mut Forms) {
    for (_, field) in form.fields_mut() {
        field.set_label("");
    }
}

/// Keeps `sent` as the name of the field in the page and in what it sends,
/// where the entity calls it `column`. The form still calls it `column`.
pub fn name_field_as(form: &mut Forms, column: &str, sent: &str) {
    if let Some(field) = form.field_mut(column) {
        field.set_name(sent);
    }
}

/// Names the fields of `F` as the pages send them: `alert_channel_id` comes as
/// `alertChannelId`. `sent_as` then corrects those that differ.
pub fn sent_in_camel_case<F: ModelForm>(form: &mut Forms) {
    for column in F::fields().unwrap_or_default() {
        name_field_as(form, column, &camel_case(column));
    }
}

/// `alertChannelId` for the column `alert_channel_id`.
pub fn camel_case(column: &str) -> String {
    let mut words = column.split('_');
    let mut sent = words.next().unwrap_or_default().to_string();
    for word in words {
        let (first, rest) = word.split_at(word.len().min(1));
        sent.push_str(&first.to_ascii_uppercase());
        sent.push_str(rest);
    }
    sent
}
