//! The sections of a document.
// Shared: packages/shared/src/site/document.ts, `sectionizeSiteDocument`.
use runique::prelude::serde_json::{Value, json};

use super::attributes::section;

/// The document with nothing but sections at its first level, as the editor reads it. The
/// blocks that are in none are put together in plain ones, which draw the same: a new one
/// starts at each title of level 1 or 2, and a banner has its own.
pub fn sectionized(document: &Value) -> Value {
    let blocks = document["content"]
        .as_array()
        .map_or(&[][..], Vec::as_slice);
    if blocks.is_empty() {
        let empty = around(&json!({}), vec![json!({ "type": "paragraph" })]);
        return json!({ "type": "doc", "content": [empty] });
    }
    let mut sections = Vec::new();
    let mut loose = Vec::new();
    for block in blocks {
        let kind = block["type"].as_str().unwrap_or_default();
        let level = block["attrs"]["level"].as_i64().unwrap_or(2);
        if matches!(kind, "section" | "banner") || kind == "heading" && level <= 2 {
            gather(&mut loose, &mut sections);
        }
        if kind == "section" {
            sections.push(block.clone());
            continue;
        }
        loose.push(block.clone());
        if kind == "banner" {
            gather(&mut loose, &mut sections);
        }
    }
    gather(&mut loose, &mut sections);
    json!({ "type": "doc", "content": sections })
}

/// Puts the `loose` blocks in a section of their own, if there are any.
fn gather(loose: &mut Vec<Value>, sections: &mut Vec<Value>) {
    if !loose.is_empty() {
        let blocks = std::mem::take(loose);
        sections.push(around(&json!({ "padding": "none" }), blocks));
    }
}

/// A section of one column, usual but for `chosen`.
fn around(chosen: &Value, blocks: Vec<Value>) -> Value {
    json!({
        "type": "section",
        "attrs": section(chosen),
        "content": [{ "type": "column", "content": blocks }],
    })
}
