//! What is written in a block: its texts, with their marks, and its line breaks.
use runique::prelude::serde_json::{Value, json};

use super::{
    addresses,
    blocks::Walk,
    sent::{one_of, text},
};
use base_writing::sent_values::cut_text;

const LONGEST_TEXT: usize = 20_000;
const MARKS: [&str; 9] = [
    "bold",
    "italic",
    "underline",
    "strike",
    "code",
    "link",
    "highlight",
    "subscript",
    "superscript",
];
const HIGHLIGHTS: [&str; 6] = ["accent", "yellow", "green", "blue", "pink", "red"];

impl Walk {
    pub(super) fn words(&mut self, sent: &[Value]) -> Vec<Value> {
        let mut kept: Vec<Value> = Vec::new();
        for part in sent {
            if self.is_full() {
                break;
            }
            let is_text = part["type"] == "text";
            if !is_text && part["type"] != "hardBreak" {
                continue;
            }
            self.count();
            if !is_text {
                kept.push(json!({ "type": "hardBreak" }));
                continue;
            }
            let written = text(&part["text"], LONGEST_TEXT);
            if written.is_empty() {
                continue;
            }
            let marks = marks(&part["marks"]);
            // The editor cuts a text in many parts with the same marks: they are one.
            if let Some(last) = kept.last_mut()
                && last["type"] == "text"
                && last.get("marks") == marks.as_ref()
            {
                let whole = format!("{}{written}", last["text"].as_str().unwrap_or_default());
                last["text"] = cut_text(&whole, LONGEST_TEXT).into();
                continue;
            }
            let mut part = json!({ "type": "text", "text": written });
            if let Some(marks) = marks {
                part["marks"] = marks;
            }
            kept.push(part);
        }
        kept
    }
}

/// Each mark once; `None` without any.
fn marks(sent: &Value) -> Option<Value> {
    let mut kept: Vec<Value> = Vec::new();
    for mark in sent.as_array()? {
        let known = MARKS.into_iter().find(|known| mark["type"] == *known);
        let Some(kind) = known.filter(|kind| kept.iter().all(|mark| mark["type"] != *kind)) else {
            continue;
        };
        let attrs = &mark["attrs"];
        kept.push(match kind {
            "link" => match addresses::link(&attrs["href"]) {
                Some(href) => json!({ "type": kind, "attrs": { "href": href } }),
                None => continue,
            },
            "highlight" => {
                let color = one_of(&attrs["color"], &HIGHLIGHTS, "accent");
                json!({ "type": kind, "attrs": { "color": color } })
            }
            _ => json!({ "type": kind }),
        });
    }
    (!kept.is_empty()).then(|| kept.into())
}
