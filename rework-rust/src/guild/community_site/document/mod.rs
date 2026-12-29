//! The document of a page: the JSON of ProseMirror, as the editor of the dashboard makes
//! it. Only what is known here is kept: a node, a mark, an attribute or an address that
//! isn't disappears, and what is too long is cut.
// Shared: packages/shared/src/site/document.ts, `normalizeSiteDocument`.
pub(crate) mod addresses;
mod attributes;
mod blocks;
pub(crate) mod sections;
pub(crate) mod sent;
mod words;

use runique::prelude::serde_json::{Value, from_str, json};

use blocks::{Holds, Walk};

/// What `sent` holds that a page may show, empty when it isn't a document.
pub fn normalized(sent: &Value) -> Value {
    let written = sent.as_str().map(|text| from_str(text).unwrap_or_default());
    let sent = written.as_ref().unwrap_or(sent);
    let blocks = sent["content"].as_array();
    let Some(blocks) = blocks.filter(|_| sent["type"] == "doc") else {
        return json!({ "type": "doc", "content": [] });
    };
    let mut walk = Walk::default();
    let kept: Vec<Value> = blocks
        .iter()
        .filter_map(|block| {
            // The pages older than the sections have their blocks beside them.
            let allowed = if block["type"] == "section" {
                Holds::Only(&["section"])
            } else {
                Holds::Blocks
            };
            walk.block(block, allowed, 1)
        })
        .collect();
    json!({ "type": "doc", "content": kept })
}
