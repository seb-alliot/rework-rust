//! The fields of the forms that hold a part of the settings of a module, under the
//! names its route reads.
use runique::prelude::{
    serde_json::{Map, Value, json},
    *,
};

/// What the box of the component `toggle` sends when it is on.
pub const ON: &str = "on";

/// What the field `name` holds; empty for one the form hasn't.
pub fn field_text<'a>(form: &'a Forms, name: &str) -> &'a str {
    let field = form.fields().get(name);
    field.map(|field| field.value().trim()).unwrap_or_default()
}

/// Reads a form once checked, without asking whether its fields were sent.
pub trait CheckedFields: RuniqueForm {
    /// Empty for a field left so.
    fn text_of(&self, name: &str) -> String {
        self.cleaned(name).unwrap_or_default()
    }

    /// Off for a box left unticked.
    fn is_on(&self, name: &str) -> bool {
        self.cleaned(name).unwrap_or_default()
    }
}

impl<F: RuniqueForm> CheckedFields for F {}

/// A whole number. `required` is for the browser alone: one that comes empty
/// stays as it was.
pub fn whole_number_field(form: &mut Forms, name: &str, least: i64, most: Option<i64>) {
    let mut field = NumericField::integer(name).min_i64(least, "");
    if let Some(most) = most {
        field = field.max_i64(most, "");
    }
    form.field(&field);
    form.field_attr(name, "required", "");
}

pub fn decimal(form: &mut Forms, name: &str, least: f64, most: f64) {
    form.field(&NumericField::float(name).min(least, "").max(most, ""));
}

/// A box the page draws with the component `toggle`.
pub fn toggle(form: &mut Forms, name: &str) {
    form.field(&BooleanField::new(name).checked_value(ON));
}

/// Ids sent one by one under the same name: `ids_sent` reads them.
pub fn several_ids(form: &mut Forms, name: &str) {
    form.field(&TextField::text(name));
}

pub fn ids_sent(form: &Forms, name: &str) -> Vec<String> {
    let ids = field_text(form, name).split(',').map(str::trim);
    ids.filter(|id| !id.is_empty())
        .map(str::to_string)
        .collect()
}

/// The id picked, `null` for none.
pub fn id_sent(form: &Forms, name: &str) -> Value {
    let id = Some(field_text(form, name)).filter(|id| !id.is_empty());
    json!(id)
}

/// The numbers written. One left empty isn't there: it stays as it was.
pub fn numbers_sent(form: &Forms, names: &[&str]) -> Map<String, Value> {
    names
        .iter()
        .filter_map(|name| Some((ToString::to_string(&name), number_sent(form, name)?)))
        .collect()
}

/// A whole number stays one: the bot writes it in a column that takes no other.
fn number_sent(form: &Forms, name: &str) -> Option<Value> {
    let written = field_text(form, name).replace(',', ".");
    match written.parse::<i64>() {
        Ok(whole) => Some(json!(whole)),
        Err(_) => written.parse::<f64>().ok().map(|number| json!(number)),
    }
}

pub fn toggles_sent(form: &Forms, names: &[&str]) -> Map<String, Value> {
    names
        .iter()
        .map(|name| {
            (
                ToString::to_string(&name),
                json!(field_text(form, name) == ON),
            )
        })
        .collect()
}

/// Leaves as they are, once saved, the columns of `F` that `is_sent` doesn't name:
/// the page shows a part of the settings at a time. After `request.form`.
pub fn save_only<F: ModelForm>(form: &mut Forms, is_sent: impl Fn(&str) -> bool) {
    for column in F::fields().unwrap_or_default() {
        if !is_sent(column) {
            form.field_required(column, false)
                .field_disabled(column, true);
        }
    }
}

/// Whether the column `name` is written with the form.
pub fn is_saved(form: &Forms, name: &str) -> bool {
    let field = form.fields().get(name);
    field.is_some_and(|field| !field.is_locked())
}

/// The columns written with the form `F`, by the names the page sends them under.
pub fn names_saved<F: ModelForm>(form: &Forms) -> Vec<String> {
    let columns = F::fields().unwrap_or_default().iter();
    let saved = columns.filter(|column| is_saved(form, column));
    saved
        .filter_map(|column| form.fields().get(*column))
        .map(|field| field.name().to_string())
        .collect()
}
