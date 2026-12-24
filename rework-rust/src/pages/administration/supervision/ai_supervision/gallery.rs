//! The images Kotbo Vision knows as scams, one by one.
use runique::prelude::*;

use super::answers::{Image, Images};
use pages_core::dashboard::shared::writing::translated_texts::{number, text, text_with};

const ALL: &str = "ALL";
/// Those a catalogue is narrowed to.
const PICKED: [(&str, &str); 6] = [
    (ALL, "cns_ai_gallery_all"),
    ("HONEYPOT", "cns_ai_source_honeypot"),
    ("QR", "cns_ai_source_qr"),
    ("REVIEW", "cns_ai_source_review"),
    ("MANUAL", "cns_ai_source_manual"),
    ("SEED", "cns_ai_source_seed"),
];
const MOST: &str = "150";

/// What the catalogue is narrowed to.
#[derive(Clone, Copy)]
pub struct Narrowed {
    pub with_preview: bool,
    pub source: &'static str,
}

#[derive(Serialize)]
pub struct Gallery {
    with_preview: bool,
    sources: Vec<Source>,
    images: Vec<Shown>,
}

#[derive(Serialize)]
struct Source {
    value: &'static str,
    label: String,
    is_picked: bool,
}

#[derive(Serialize)]
struct Shown {
    name: String,
    preview: Option<String>,
    source: String,
    server: String,
    blocks: String,
    hits: String,
    is_allowed: bool,
}

/// Where an image or a domain comes from.
pub fn source_named(source: &str) -> String {
    let name = match source {
        "HONEYPOT" => "cns_ai_source_honeypot",
        "MANUAL" => "cns_ai_source_manual",
        "OCR" => "cns_ai_source_ocr",
        "VARIANT" => "cns_ai_source_variant",
        "REVIEW" => "cns_ai_source_review",
        "DISMISSED" => "cns_ai_source_dismissed",
        "SEED" => "cns_ai_source_seed",
        "PROMOTED" => "cns_ai_source_promoted",
        "QR" => "cns_ai_source_qr",
        other => return other.to_string(),
    };
    text(name)
}

impl Narrowed {
    pub fn of(with_preview: bool, source: &str) -> Self {
        let known = PICKED.into_iter().find(|(name, _)| *name == source);
        Self {
            with_preview,
            source: known.map_or(ALL, |(name, _)| name),
        }
    }

    pub fn path(self) -> String {
        let previews = if self.with_preview { "thumbs=1&" } else { "" };
        let source = self.source;
        format!("/api/admin/insights/ai/vision-images?{previews}source={source}&limit={MOST}")
    }
}

impl Gallery {
    pub fn of(read: Option<Images>, narrowed: Narrowed) -> Self {
        let images = read.map(|read| read.images).unwrap_or_default();
        Self {
            with_preview: narrowed.with_preview,
            sources: PICKED
                .into_iter()
                .map(|(value, name)| Source {
                    value,
                    label: text(name),
                    is_picked: value == narrowed.source,
                })
                .collect(),
            images: images.into_iter().map(Shown::of).collect(),
        }
    }
}

impl Shown {
    fn of(image: Image) -> Self {
        let hits = number(image.hits);
        Self {
            name: image
                .filename
                .unwrap_or_else(|| text("cns_ai_image_unnamed")),
            preview: image.thumb.filter(|preview| !preview.is_empty()),
            source: source_named(&image.source),
            server: image.guild_name.unwrap_or_else(|| text("cns_wrp_global")),
            blocks: text_with("cns_ai_image_hits", &[("n", &hits)]),
            hits,
            is_allowed: image.status == "ALLOWED",
        }
    }
}
