//! A form of a page written as a table: its fields, its lists of lines, and what the
//! route of its change reads of each. The route keeps the limits and the refusals.
//!
//! A field the browser left out, as one of a part turned off, isn't in the body
//! either: the route leaves it as it is. A box that is off and a list without any
//! pick aren't sent by a browser: inside a part that may be turned off, a hidden
//! field `shown` beside them holds their name.
use runique::{
    forms::fields::{BinaryField, binary::decode_binary},
    prelude::{
        serde_json::{self, Map, Value, json},
        *,
    },
};

use super::settings_parts::{ON, written};

/// Names the boxes and the picks that are there, though maybe empty.
const SHOWN: &str = "shown";

/// What the route reads of a field.
#[derive(Clone, Copy)]
pub enum Sent {
    Words,
    /// `null` when it is empty.
    WordsOrNull,
    /// Left out when it is empty.
    WordsIfAny,
    /// `null` when it is empty.
    Number,
    /// Left out when it is empty.
    NumberIfAny,
    /// 30 for 0.3.
    Percent,
    /// 5 for 300, with 60.
    Times(i64),
    /// A box: `true` or `false`.
    Toggle,
    /// The same, in a part that may be turned off.
    ToggleIfShown,
    /// Several values under the same name.
    Several,
    /// The same, in a part that may be turned off.
    SeveralIfShown,
    /// One value a line.
    Lines,
    /// What a script wrote in JSON.
    Json,
    /// A file that holds JSON.
    JsonFile,
    /// An image kept as `data:…;base64,…`: the field holds the type of the file sent
    /// under `picture_file`, in JSON, or `null` to take the image away.
    Picture,
}

/// Its name, as the route reads it: `reward.xp` is `{"reward": {"xp": …}}`.
pub type Field = (&'static str, Sent);

/// Lines added and removed one by one, saved with their form. The line `at` has the
/// fields `{name}_{at}_{field}`, and says so in `{name}`: these hidden fields give the
/// lines in the order of the page. An empty one before them says the list is there.
pub struct List {
    pub name: &'static str,
    /// How many lines at most.
    pub most: usize,
    pub fields: &'static [Field],
    /// The lists each of its lines has.
    pub lists: &'static [List],
}

pub trait PageForm: RuniqueForm {
    const NAME: &'static str;
    const FIELDS: &'static [Field];
    const LISTS: &'static [List] = &[];

    /// What the route reads. `sent`: what the browser sent, whose token was checked.
    fn body(&self, sent: &StrMap) -> Map<String, Value> {
        let form = self.forms();
        let mut body = Map::new();
        put_fields(&mut body, form, sent, "", Self::FIELDS);
        put_lists(&mut body, form, sent, "", Self::LISTS);
        body
    }
}

/// Declares a form of a page: its type, its name, its fields and its lists. The file
/// that calls it imports nothing of Runique for it.
macro_rules! page_form {
    ($(#[$doc:meta])* $form:ident, $name:literal, $fields:expr $(, $lists:expr)? $(,)?) => {
        $(#[$doc])*
        #[derive(::runique::prelude::Serialize, Debug, Clone)]
        #[serde(transparent)]
        pub struct $form {
            pub form: ::runique::prelude::Forms,
        }

        impl $crate::formulaires::shared::page_form::PageForm for $form {
            const NAME: &'static str = $name;
            const FIELDS: &'static [$crate::formulaires::shared::page_form::Field] = $fields;
            $(const LISTS: &'static [$crate::formulaires::shared::page_form::List] = $lists;)?
        }

        impl ::runique::prelude::FormAccess for $form {
            ::runique::impl_form_access!();

            fn register_fields(form: &mut ::runique::prelude::Forms) {
                $crate::formulaires::shared::page_form::register::<Self>(form);
            }
        }

        impl ::runique::prelude::RuniqueForm for $form {}
    };
}
pub(crate) use page_form;

/// For `register_fields`.
pub fn register<F: PageForm>(form: &mut Forms) {
    form.field(&TextField::plaintext(SHOWN));
    add_fields(form, "", F::FIELDS);
    add_lists(form, "", F::LISTS);
}

/// The name of the file of a `Sent::Picture`.
pub fn picture_file(name: &str) -> String {
    format!("{name}_file")
}

fn add_fields(form: &mut Forms, before: &str, fields: &[Field]) {
    for (name, sent) in fields {
        let name = format!("{before}{name}");
        match sent {
            Sent::Number | Sent::NumberIfAny | Sent::Percent | Sent::Times(_) => {
                form.field(&NumericField::float(&name));
            }
            Sent::Toggle | Sent::ToggleIfShown => {
                form.field(&BooleanField::new(&name).checked_value(ON));
            }
            // No size limit of its own, as in the bot: only `RUNIQUE_MAX_UPLOAD_MB` applies.
            Sent::JsonFile => {
                form.field(&BinaryField::new(&name));
            }
            Sent::Picture => {
                form.field(&TextField::plaintext(&name));
                form.field(&BinaryField::new(&picture_file(&name)));
            }
            _ => {
                form.field(&TextField::plaintext(&name));
            }
        }
    }
}

fn add_lists(form: &mut Forms, before: &str, lists: &[List]) {
    for list in lists {
        form.field(&TextField::plaintext(&format!("{before}{}", list.name)));
        for at in 0..list.most {
            let line = line_start(before, list.name, at);
            add_fields(form, &line, list.fields);
            add_lists(form, &line, list.lists);
        }
    }
}

/// What the names of the fields of a line start with. `before`: that of the line
/// around it, empty without one.
pub fn line_start(before: &str, list: &str, at: usize) -> String {
    format!("{before}{list}_{at}_")
}

/// The first number left for a new line of `list`, among those the form sent;
/// `None` once it is full.
pub fn free_line(sent: &StrMap, before: &str, list: &str, most: usize) -> Option<usize> {
    (0..most).find(|at| {
        let line = line_start(before, list, *at);
        !sent.keys().any(|name| name.starts_with(&line))
    })
}

fn put_fields(
    body: &mut Map<String, Value>,
    form: &Forms,
    sent: &StrMap,
    before: &str,
    fields: &[Field],
) {
    let shown: Vec<&str> = written(form, SHOWN).split(',').map(str::trim).collect();
    for (name, kind) in fields {
        let full = format!("{before}{name}");
        let is_there = match kind {
            Sent::Toggle | Sent::Several => true,
            Sent::ToggleIfShown | Sent::SeveralIfShown => shown.contains(&full.as_str()),
            _ => sent.contains_key(&full),
        };
        if !is_there {
            continue;
        }
        let value = match kind {
            Sent::Picture => picture_in(form, &full),
            kind => value_of(written(form, &full), *kind),
        };
        if let Some(value) = value {
            put(body, name, value);
        }
    }
}

fn put_lists(
    body: &mut Map<String, Value>,
    form: &Forms,
    sent: &StrMap,
    before: &str,
    lists: &[List],
) {
    for list in lists {
        let full = format!("{before}{}", list.name);
        if !sent.contains_key(&full) {
            continue;
        }
        let places = written(form, &full).split(',');
        let lines: Vec<Value> = places
            .filter_map(|place| place.trim().parse::<usize>().ok())
            .filter(|at| *at < list.most)
            .map(|at| {
                let start = line_start(before, list.name, at);
                let mut line = Map::new();
                put_fields(&mut line, form, sent, &start, list.fields);
                put_lists(&mut line, form, sent, &start, list.lists);
                Value::Object(line)
            })
            .collect();
        put(body, list.name, json!(lines));
    }
}

/// As a browser writes a file it read. `None` when the file isn't there.
fn picture_in(form: &Forms, name: &str) -> Option<Value> {
    let Some(kind) = serde_json::from_str::<Option<String>>(written(form, name)).ok()? else {
        return Some(Value::Null);
    };
    // Runique already wrote the file in base64.
    let content = written(form, &picture_file(name));
    (!content.is_empty()).then(|| json!(format!("data:{kind};base64,{content}")))
}

fn json_in(file: &str) -> Option<Value> {
    let content = decode_binary(file)?;
    let content = String::from_utf8_lossy(&content);
    serde_json::from_str(content.trim_start_matches('\u{feff}')).ok()
}

/// `None` for what is left out.
fn value_of(written: &str, sent: Sent) -> Option<Value> {
    Some(match sent {
        Sent::Words => json!(written),
        Sent::WordsOrNull => json!(Some(written).filter(|words| !words.is_empty())),
        Sent::WordsIfAny if written.is_empty() => return None,
        Sent::WordsIfAny => json!(written),
        Sent::Number => number_in(written, |number| number),
        Sent::NumberIfAny if written.is_empty() => return None,
        Sent::NumberIfAny => number_in(written, |number| number),
        Sent::Percent => number_in(written, |number| number / 100.0),
        Sent::Times(times) => number_in(written, |number| number * times as f64),
        Sent::Toggle | Sent::ToggleIfShown => json!(written == ON),
        Sent::Several | Sent::SeveralIfShown => {
            let values = written.split(',').map(str::trim);
            json!(values.filter(|value| !value.is_empty()).collect::<Vec<_>>())
        }
        Sent::Lines => {
            let lines = written.lines().map(str::trim);
            json!(lines.filter(|line| !line.is_empty()).collect::<Vec<_>>())
        }
        Sent::Json => serde_json::from_str(written).ok()?,
        Sent::JsonFile => json_in(written)?,
        // Two fields hold it: `picture_in`.
        Sent::Picture => return None,
    })
}

/// A whole number stays one: a column of integers takes no other. `null` for what
/// isn't a number: the route says why it refuses it.
fn number_in(written: &str, change: impl Fn(f64) -> f64) -> Value {
    let Ok(number) = written.replace(',', ".").parse::<f64>() else {
        return Value::Null;
    };
    let number = change(number);
    if number.fract() == 0.0 && number.abs() < 1e15 {
        json!(number as i64)
    } else {
        json!(number)
    }
}

/// Puts `value` under `name`, whose dots lead inside other objects.
pub fn put(body: &mut Map<String, Value>, name: &str, value: Value) {
    let Some((part, rest)) = name.split_once('.') else {
        body.insert(name.to_string(), value);
        return;
    };
    let inner = body
        .entry(part)
        .or_insert_with(|| Value::Object(Map::new()));
    if let Value::Object(inner) = inner {
        put(inner, rest, value);
    }
}
