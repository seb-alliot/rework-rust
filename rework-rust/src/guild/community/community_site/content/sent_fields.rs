//! What the writes of a site are sent, each brought back to what it may be.
use runique::prelude::{serde_json::Value, *};

use crate::refused;
use base_web::response::Failure;
use base_writing::sent_values::cut_text;

pub(crate) fn invalid_field() -> Failure {
    refused(StatusCode::BAD_REQUEST, "invalid_field")
}

/// A text cut to `longest`; `null` or an empty one removes it.
pub(crate) fn optional_text(sent: &Value, longest: usize) -> Result<Option<String>, Failure> {
    if sent.is_null() {
        return Ok(None);
    }
    let text = sent.as_str().ok_or_else(invalid_field)?;
    let text = cut_text(text.trim(), longest);
    Ok((!text.is_empty()).then(|| text.to_string()))
}

/// The texts of a list, `most` at most; `None` when it isn't a list.
pub(crate) fn texts(sent: &Value, most: usize) -> Option<Vec<&str>> {
    let texts = sent.as_array()?.iter().filter_map(Value::as_str);
    Some(texts.take(most).collect())
}

/// What `kept` leaves of the texts of a list, each once and `most` at most.
pub(crate) fn distinct(
    sent: &Value,
    most: usize,
    kept: impl Fn(&str) -> Option<String>,
) -> Result<Vec<String>, Failure> {
    let sent = sent.as_array().ok_or_else(invalid_field)?;
    let mut distinct: Vec<String> = Vec::new();
    for text in sent.iter().filter_map(Value::as_str).filter_map(kept) {
        if distinct.len() == most {
            break;
        }
        if !distinct.contains(&text) {
            distinct.push(text);
        }
    }
    Ok(distinct)
}
