//! The fields as the page draws them.
use runique::{forms::fields::BinaryField, prelude::*};

use super::{PageForm, SHOWN, Sent, add_fields, add_lines, picture_file};
use crate::{
    camel_case, leave_labels_to_page, name_field_as,
    settings_parts::{field_text, toggle},
};

/// For `customize`, in a form drawn from a model: its columns take the name the page
/// sends and what `F::FIELDS` says of it, then come the fields and the lists that no
/// column holds. Nothing is required: the route says why it refuses what is empty.
///
/// The form leaves out of its `fields` the columns that hold a list, JSON or a date: Runique
/// refuses what doesn't read as the type of the column, and a browser sends `a,b` or a day.
pub fn describe<F: PageForm + ModelForm>(form: &mut Forms) {
    leave_labels_to_page(form);
    let columns = <F as ModelForm>::fields().unwrap_or_default();
    let columns = columns.iter().copied();
    let named: Vec<(&str, String)> = columns
        .map(|column| {
            let own = F::SENT_AS.iter().find(|(renamed, _)| *renamed == column);
            let name = own.map_or_else(|| camel_case(column), |(_, name)| (*name).to_string());
            (column, name)
        })
        .collect();
    form.field(&TextField::plaintext(SHOWN));
    for (name, kind) in F::FIELDS {
        match named.iter().find(|(_, sent)| sent == name) {
            Some((column, _)) => draw_column(form, column, name, *kind),
            None => add_fields(form, "", &[(*name, *kind)]),
        }
    }
    for list in F::LISTS {
        // The numbers of its lines aren't what a column of the same name stores: Runique
        // would refuse them if the form called this field as the column.
        let lines = format!("{}_lines", list.name);
        form.field(&TextField::plaintext(&lines));
        name_field_as(form, &lines, list.name);
        add_lines(form, "", list);
    }
}

/// The field of `column`, sent as `name`. A number keeps the field of its model, which
/// knows how large its column is.
fn draw_column(form: &mut Forms, column: &str, name: &str, kind: Sent) {
    match kind {
        Sent::Number | Sent::NumberIfAny | Sent::Percent | Sent::Times(_) => {}
        Sent::Toggle | Sent::ToggleIfShown => toggle(form, column),
        Sent::Picture => {
            form.field(&TextField::plaintext(column));
            form.field(&BinaryField::new(&picture_file(name)));
        }
        _ => {
            form.field(&TextField::plaintext(column));
        }
    }
    form.field_required(column, false);
    name_field_as(form, column, name);
}

/// What the field sent as `name` holds: that of a model is kept under its column.
pub(super) fn held<'a>(form: &'a Forms, name: &str) -> &'a str {
    if form.fields().contains_key(name) {
        return field_text(form, name);
    }
    let field = form.fields().values().find(|field| field.name() == name);
    field.map(|field| field.value().trim()).unwrap_or_default()
}
