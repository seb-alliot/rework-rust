//! What the forms of the contests say of an announcement.
use runique::prelude::{
    serde_json::{Map, Value, json},
    *,
};

/// The look of an announcement, which a contest may keep for itself.
pub const LOOK: [&str; 12] = [
    "embedColorActive",
    "embedColorPending",
    "embedColorEnded",
    "embedColorValidated",
    "titleTemplate",
    "descriptionTemplate",
    "footerTemplate",
    "thumbnailUrl",
    "imageUrl",
    "joinButtonLabel",
    "joinButtonEmoji",
    "joinButtonStyle",
];

/// What was written, its spaces included.
pub fn as_written<'a>(form: &'a Forms, name: &str) -> &'a str {
    let field = form.fields().get(name);
    field.map(|field| field.value()).unwrap_or_default()
}

pub fn look_written(form: &Forms) -> Map<String, Value> {
    LOOK.iter()
        .map(|name| (ToString::to_string(&name), json!(as_written(form, name))))
        .collect()
}
