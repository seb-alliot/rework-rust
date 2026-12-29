//! The blocks of a page, and what each may hold.
use runique::prelude::serde_json::{Value, json};

use super::attributes::{Attributes, attributes_of};

const MOST_NODES: usize = 6000;
/// A section and its column add two levels above the blocks.
const DEEPEST: usize = 16;
pub(super) const MOST_TABLE_COLUMNS: usize = 12;

/// The first layout with one column, two, three, four: the most a section has.
const USUAL_LAYOUTS: [&str; 4] = ["1", "1-1", "1-1-1", "1-1-1-1"];

/// What makes no sense without anything in it.
const NEVER_EMPTY: [&str; 8] = [
    "bulletList",
    "orderedList",
    "taskList",
    "table",
    "tableRow",
    "grid",
    "faq",
    "testimonials",
];

#[derive(Clone, Copy)]
pub(super) enum Holds {
    /// Any block of [`is_anywhere`].
    Blocks,
    /// Texts and line breaks.
    Words,
    Nothing,
    Only(&'static [&'static str]),
}

/// What a block of this kind holds; `None` for one a page can't have.
fn held_by(kind: &str) -> Option<Holds> {
    Some(match kind {
        "paragraph" | "heading" | "codeBlock" => Holds::Words,
        "blockquote" | "listItem" | "taskItem" | "tableHeader" | "tableCell" | "callout"
        | "gridCell" | "faqItem" | "banner" | "testimonial" | "column" => Holds::Blocks,
        "horizontalRule" | "image" | "button" | "video" | "toc" | "module" | "gallery" => {
            Holds::Nothing
        }
        "bulletList" | "orderedList" => Holds::Only(&["listItem"]),
        "taskList" => Holds::Only(&["taskItem"]),
        "table" => Holds::Only(&["tableRow"]),
        "tableRow" => Holds::Only(&["tableHeader", "tableCell"]),
        "grid" => Holds::Only(&["gridCell"]),
        "faq" => Holds::Only(&["faqItem"]),
        "testimonials" => Holds::Only(&["testimonial"]),
        "section" => Holds::Only(&["column"]),
        _ => return None,
    })
}

/// Whether a block stands anywhere blocks do. The others only live in their own holder;
/// a section, only at the top of the page.
fn is_anywhere(kind: &str) -> bool {
    !matches!(
        kind,
        "listItem"
            | "taskItem"
            | "tableRow"
            | "tableHeader"
            | "tableCell"
            | "gridCell"
            | "faqItem"
            | "testimonial"
            | "section"
            | "column"
    )
}

/// How much of the page was kept so far.
#[derive(Default)]
pub(super) struct Walk {
    nodes: usize,
}

impl Walk {
    pub(super) fn is_full(&self) -> bool {
        self.nodes >= MOST_NODES
    }

    pub(super) fn count(&mut self) {
        self.nodes += 1;
    }

    /// `sent` as the page keeps it, when `allowed` takes it.
    pub(super) fn block(&mut self, sent: &Value, allowed: Holds, depth: usize) -> Option<Value> {
        if self.is_full() || depth > DEEPEST {
            return None;
        }
        let kind = sent["type"].as_str()?;
        let holds = held_by(kind)?;
        let is_taken = match allowed {
            Holds::Blocks => is_anywhere(kind),
            Holds::Only(kinds) => kinds.contains(&kind),
            Holds::Words | Holds::Nothing => false,
        };
        if !is_taken {
            return None;
        }
        let mut block = json!({ "type": kind });
        match attributes_of(kind, &sent["attrs"]) {
            Attributes::Wrong => return None,
            Attributes::None => {}
            Attributes::Kept(attrs) => block["attrs"] = attrs,
        }
        self.count();

        let sent = sent["content"].as_array().map_or(&[][..], Vec::as_slice);
        let content = match holds {
            Holds::Nothing => return Some(block),
            Holds::Words => {
                let mut words = self.words(sent);
                if kind == "codeBlock" {
                    words = bare_texts(words);
                }
                // An empty paragraph has no content at all.
                if words.is_empty() {
                    return Some(block);
                }
                words
            }
            Holds::Blocks | Holds::Only(_) => {
                let inside = sent.iter();
                let mut inside: Vec<Value> = inside
                    .filter_map(|inside| self.block(inside, holds, depth + 1))
                    .collect();
                if inside.is_empty() {
                    if NEVER_EMPTY.contains(&kind) {
                        return None;
                    }
                    // ProseMirror refuses one of the others without a block in it.
                    let empty = json!({ "type": "paragraph" });
                    inside.push(if kind == "section" {
                        json!({ "type": "column", "content": [empty] })
                    } else {
                        empty
                    });
                }
                inside
            }
        };
        block["content"] = content.into();
        match kind {
            "section" => lay_out(&mut block),
            "table" => trim_rows(&mut block),
            _ => {}
        }
        Some(block)
    }
}

/// The texts of a block of code, without marks nor line breaks.
fn bare_texts(words: Vec<Value>) -> Vec<Value> {
    let texts = words.into_iter().filter(|part| part["type"] == "text");
    texts
        .map(|part| json!({ "type": "text", "text": part["text"] }))
        .collect()
}

/// The layout follows the columns there really are, four at most.
fn lay_out(section: &mut Value) {
    let Some(columns) = section["content"].as_array_mut() else {
        return;
    };
    columns.truncate(USUAL_LAYOUTS.len());
    let count = columns.len();
    let layout = section["attrs"]["layout"].as_str().unwrap_or_default();
    if layout.split('-').count() != count {
        section["attrs"]["layout"] = USUAL_LAYOUTS[count - 1].into();
    }
}

fn trim_rows(table: &mut Value) {
    for row in table["content"].as_array_mut().into_iter().flatten() {
        if let Some(cells) = row["content"].as_array_mut() {
            cells.truncate(MOST_TABLE_COLUMNS);
        }
    }
}
