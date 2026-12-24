//! A template drawn small.
use runique::prelude::{Serialize, serde_json::Value};

use super::{Node, Template};
use crate::themes::{self, Palette};

/// A sketch shows that many sections, and that many parts in a column.
const SECTIONS_SHOWN: usize = 5;

const PARTS_SHOWN: usize = 4;

const SECTION_BACKGROUNDS: [&str; 7] = [
    "none", "surface", "accent", "dark", "image", "color", "gradient",
];

const GRADIENTS: [&str; 6] = ["accent", "sunset", "ocean", "forest", "night", "aurora"];

/// What `components/site/template_thumb.html` draws: the home page as a
/// sketch, in the colours and the corners of its theme.
#[derive(Serialize)]
pub(super) struct Thumb {
    accent: String,
    radius: u8,
    palette: &'static Palette,
    sections: Vec<Section>,
}

#[derive(Serialize)]
struct Section {
    background: &'static str,
    gradient: &'static str,
    tall: bool,
    centered: bool,
    columns: Vec<Column>,
}

#[derive(Serialize)]
struct Column {
    weight: f64,
    /// `title`, `text`, `button`, `media` or `cards`.
    parts: Vec<&'static str>,
}

pub(super) fn template_thumbnail(template: &Template) -> Thumb {
    let resolved = themes::resolve(&template.theme, &template.theme_settings);
    let nodes = template
        .home
        .as_ref()
        .map_or(&[][..], |home| home.content.as_slice());
    Thumb {
        radius: resolved.radius.min(8),
        palette: resolved.first_palette(),
        accent: resolved.accent,
        sections: nodes.iter().take(SECTIONS_SHOWN).map(section).collect(),
    }
}

/// A section of the home page; a node outside of any counts as one column.
fn section(node: &Node) -> Section {
    if node.kind != "section" {
        return Section {
            background: SECTION_BACKGROUNDS[0],
            gradient: GRADIENTS[0],
            tall: false,
            centered: false,
            columns: vec![Column {
                weight: 1.0,
                parts: first_block_shapes(std::slice::from_ref(node)),
            }],
        };
    }
    let named = |name: &str, allowed: &[&'static str]| {
        let asked = node.attrs.get(name).and_then(Value::as_str);
        allowed
            .iter()
            .copied()
            .find(|each| Some(*each) == asked)
            .unwrap_or(allowed[0])
    };
    let layout = node
        .attrs
        .get("layout")
        .and_then(Value::as_str)
        .unwrap_or("1");
    let weights: Vec<f64> = layout
        .split('-')
        .map(|weight| weight.parse().unwrap_or(1.0))
        .collect();
    let height = node.attrs.get("height").and_then(Value::as_str);
    let centered = node.content.first().is_some_and(|column| {
        column
            .content
            .iter()
            .any(|block| block.attrs.get("textAlign").and_then(Value::as_str) == Some("center"))
    });
    Section {
        background: named("background", &SECTION_BACKGROUNDS),
        gradient: named("bgGradient", &GRADIENTS),
        tall: height.is_some_and(|height| height != "auto"),
        centered,
        columns: node
            .content
            .iter()
            .enumerate()
            .map(|(index, column)| Column {
                weight: weights.get(index).copied().unwrap_or(1.0),
                parts: first_block_shapes(&column.content),
            })
            .collect(),
    }
}

/// What the first blocks of a column look like from afar.
fn first_block_shapes(nodes: &[Node]) -> Vec<&'static str> {
    let mut parts = Vec::new();
    for node in nodes {
        if parts.len() >= PARTS_SHOWN {
            break;
        }
        let is_join = node.attrs.get("module").and_then(Value::as_str) == Some("join");
        let part = match node.kind.as_str() {
            "heading" => "title",
            "paragraph" if !node.content.is_empty() => "text",
            "button" => "button",
            "module" if is_join => "button",
            "image" | "gallery" | "video" | "banner" => "media",
            "module" | "grid" | "testimonials" | "faq" => "cards",
            _ => continue,
        };
        parts.push(part);
    }
    parts
}
