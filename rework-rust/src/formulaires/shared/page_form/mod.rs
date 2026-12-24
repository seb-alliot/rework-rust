//! A form of a page written as a table: its fields, its lists of lines, and what the
//! route of its change reads of each. The route keeps the limits and the refusals.
//!
//! A field the browser left out, as one of a part turned off, isn't in the body
//! either: the route leaves it as it is. A box that is off and a list without any
//! pick aren't sent by a browser: inside a part that may be turned off, a hidden
//! field `shown` beside them holds their name.
mod sent_values;
mod shown_fields;

use runique::{
    forms::fields::BinaryField,
    prelude::{
        serde_json::{Map, Value},
        *,
    },
};

use super::settings_parts::ON;
use sent_values::{put_form_fields, put_lists};

pub use crate::page_form;
pub use shown_fields::describe;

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
    /// The columns of a model that the page doesn't call by their name in camel case,
    /// and what it calls them.
    const SENT_AS: &'static [(&'static str, &'static str)] = &[];

    /// What the route reads. `sent`: what the browser sent, whose token was checked.
    fn body(&self, sent: &StrMap) -> Map<String, Value> {
        let form = self.forms();
        let mut body = Map::new();
        put_form_fields(&mut body, form, sent, "", Self::FIELDS);
        put_lists(&mut body, form, sent, "", Self::LISTS);
        body
    }
}

/// Declares a form of a page: its type, its name, its fields and its lists. The file
/// that calls it imports nothing of Runique for it.
#[macro_export]
macro_rules! page_form {
    ($(#[$doc:meta])* $form:ident, $name:literal, $fields:expr $(, $lists:expr)? $(,)?) => {
        $(#[$doc])*
        #[derive(::runique::prelude::Serialize, Debug, Clone)]
        #[serde(transparent)]
        pub struct $form {
            pub form: ::runique::prelude::Forms,
        }

        impl $crate::page_form::PageForm for $form {
            const NAME: &'static str = $name;
            const FIELDS: &'static [$crate::page_form::Field] = $fields;
            $(const LISTS: &'static [$crate::page_form::List] = $lists;)?
        }

        impl ::runique::prelude::FormAccess for $form {
            ::runique::impl_form_access!();

            fn register_fields(form: &mut ::runique::prelude::Forms) {
                $crate::page_form::register::<Self>(form);
            }
        }

        impl ::runique::prelude::RuniqueForm for $form {}
    };
}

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
        add_lines(form, before, list);
    }
}

fn add_lines(form: &mut Forms, before: &str, list: &List) {
    for at in 0..list.most {
        let line = line_start(before, list.name, at);
        add_fields(form, &line, list.fields);
        add_lists(form, &line, list.lists);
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
