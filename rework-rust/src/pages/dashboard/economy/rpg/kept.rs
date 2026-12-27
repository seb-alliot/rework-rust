//! What a form keeps besides its fields: they are written over it when it is saved.
use runique::prelude::{serde_json, *};

#[derive(Serialize)]
struct Kept<'a, T> {
    /// Missing for what is new.
    #[serde(skip_serializing_if = "Option::is_none")]
    id: Option<&'a str>,
    #[serde(flatten)]
    others: T,
}

#[derive(Serialize)]
struct Nothing {}

/// The one that is written, and nothing else.
pub fn id_kept(id: Option<&str>) -> String {
    kept(id, Nothing {})
}

/// The same with `others`, an object.
pub fn kept(id: Option<&str>, others: impl Serialize) -> String {
    written(&Kept { id, others })
}

pub fn written(kept: &impl Serialize) -> String {
    serde_json::to_string(kept).unwrap_or_else(|_| "{}".to_owned())
}
