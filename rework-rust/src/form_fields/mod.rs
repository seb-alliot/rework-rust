//! The fields of a Runique form, dressed as the rest of Kotbo: one component
//! for each of Runique's, with its signature. They live here and not in
//! `templates/`, where they would be loaded a second time and refused.
//!
//! None links its sheets or its script: the page showing the form does.
use runique::component::form::Field;

/// What `with_component` is given, field by field. The hidden fields, the trap
/// for robots and the token stay Runique's.
pub(crate) const FIELDS: [(Field, &str); 11] = [
    (Field::Text, include_str!("text.html")),
    (Field::Number, include_str!("number.html")),
    (Field::Boolean, include_str!("boolean.html")),
    (Field::Checkbox, include_str!("checkbox.html")),
    (Field::Radio, include_str!("radio.html")),
    (Field::Select, include_str!("select.html")),
    (Field::Datetime, include_str!("datetime.html")),
    (Field::File, include_str!("file.html")),
    (Field::Color, include_str!("color.html")),
    (Field::Special, include_str!("special.html")),
    (Field::Errors, include_str!("errors.html")),
];
