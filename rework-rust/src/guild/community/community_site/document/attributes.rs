//! The attributes of a block, brought down to what a page knows how to show.
use runique::prelude::serde_json::{Value, json};

use super::{
    addresses,
    blocks::MOST_TABLE_COLUMNS,
    sent::{one_of, text, whole},
};
use crate::content::site_modules;
use base_writing::{format::is_hex_color, sent_values::is_truthy};

const ALIGNS: [&str; 4] = ["left", "center", "right", "justify"];
const CALLOUTS: [&str; 5] = ["info", "success", "warning", "danger", "note"];
const BUTTONS: [&str; 3] = ["primary", "secondary", "ghost"];
const VIDEOS: [&str; 3] = ["youtube", "twitch", "vimeo"];
const IMAGE_WIDTHS: [&str; 4] = ["small", "medium", "wide", "full"];
const BANNER_TONES: [&str; 3] = ["surface", "accent", "dark"];
const GALLERY_LAYOUTS: [&str; 2] = ["grid", "carousel"];
const MOST_GALLERY_IMAGES: usize = 24;

const SECTION_LAYOUTS: [&str; 7] = ["1", "1-1", "2-1", "1-2", "1-1-1", "1-2-1", "1-1-1-1"];
const SECTION_BACKGROUNDS: [&str; 7] = [
    "none", "surface", "accent", "dark", "color", "image", "gradient",
];
const SECTION_GRADIENTS: [&str; 6] = ["accent", "sunset", "ocean", "forest", "night", "aurora"];
const SECTION_PADDINGS: [&str; 4] = ["none", "small", "medium", "large"];
const SECTION_WIDTHS: [&str; 3] = ["contained", "full", "edge"];
const SECTION_HEIGHTS: [&str; 3] = ["auto", "tall", "screen"];
const SECTION_ALIGNS: [&str; 3] = ["top", "center", "bottom"];
const SECTION_ANIMATIONS: [&str; 4] = ["none", "fade", "slide-up", "zoom"];
const SECTION_SEEN_ON: [&str; 3] = ["all", "desktop", "mobile"];
/// How dark the image behind a section is made, in percent, for its text to be read.
const USUAL_OVERLAY: i32 = 45;

pub(super) enum Attributes {
    /// The block means nothing with those: it goes.
    Wrong,
    None,
    Kept(Value),
}

impl From<Option<Value>> for Attributes {
    fn from(kept: Option<Value>) -> Self {
        kept.map_or(Self::Wrong, Self::Kept)
    }
}

pub(super) fn attributes_of(kind: &str, sent: &Value) -> Attributes {
    let kept = match kind {
        "paragraph" => match align(sent) {
            Some(align) => json!({ "textAlign": align }),
            None => return Attributes::None,
        },
        "heading" => {
            let mut heading = json!({ "level": whole(&sent["level"], 1..=4, 2) });
            if let Some(align) = align(sent) {
                heading["textAlign"] = align.into();
            }
            heading
        }
        "orderedList" => json!({ "start": whole(&sent["start"], 1..=100_000, 1) }),
        "taskItem" => json!({ "checked": sent["checked"] == true }),
        "codeBlock" => {
            let language = text(&sent["language"], 30).to_lowercase();
            let is_language = !language.is_empty()
                && language.bytes().all(|letter| {
                    letter.is_ascii_lowercase()
                        || letter.is_ascii_digit()
                        || b"+#-".contains(&letter)
                });
            if !is_language {
                return Attributes::None;
            }
            json!({ "language": language })
        }
        "tableHeader" | "tableCell" => json!({
            "colspan": whole(&sent["colspan"], 1..=MOST_TABLE_COLUMNS as i32, 1),
            "rowspan": whole(&sent["rowspan"], 1..=50, 1),
        }),
        "image" => return image(sent).into(),
        "callout" => json!({
            "variant": one_of(&sent["variant"], &CALLOUTS, "info"),
            "icon": text(&sent["icon"], 16),
        }),
        "grid" => json!({ "columns": whole(&sent["columns"], 1..=4, 2) }),
        "gridCell" => json!({
            "span": whole(&sent["span"], 1..=4, 1),
            "rowSpan": whole(&sent["rowSpan"], 1..=3, 1),
            "surface": sent["surface"] != false,
        }),
        "button" => return button(sent).into(),
        "faqItem" => {
            let question = text(&sent["question"], 300).trim();
            let question = if question.is_empty() { "…" } else { question };
            json!({ "question": question, "open": sent["open"] == true })
        }
        "video" => return video(sent).into(),
        "toc" => json!({ "maxLevel": whole(&sent["maxLevel"], 2..=4, 3) }),
        "banner" => json!({
            "image": addresses::image(&sent["image"]).unwrap_or_default(),
            "tone": one_of(&sent["tone"], &BANNER_TONES, "surface"),
            "align": one_of(&sent["align"], &["left", "center"], "center"),
            "tall": sent["tall"] == true,
        }),
        "gallery" => gallery(sent),
        "testimonials" => json!({ "columns": whole(&sent["columns"], 1..=3, 3) }),
        "testimonial" => json!({
            "name": text(&sent["name"], 80).trim(),
            "role": text(&sent["role"], 80).trim(),
            "avatar": addresses::image(&sent["avatar"]).unwrap_or_default(),
        }),
        "section" => section(sent),
        "module" => return module(sent).into(),
        _ => return Attributes::None,
    };
    Attributes::Kept(kept)
}

/// The side a text is put on, unless it is the usual one.
fn align(sent: &Value) -> Option<&'static str> {
    let asked = &sent["textAlign"];
    (is_truthy(asked) && *asked != "left").then(|| one_of(asked, &ALIGNS, "left"))
}

fn image(sent: &Value) -> Option<Value> {
    Some(json!({
        "src": addresses::image(&sent["src"])?,
        "alt": text(&sent["alt"], 300),
        "caption": text(&sent["caption"], 300),
        "width": one_of(&sent["width"], &IMAGE_WIDTHS, "wide"),
    }))
}

fn button(sent: &Value) -> Option<Value> {
    let href = addresses::link(&sent["href"])?;
    let label = text(&sent["label"], 80).trim();
    (!label.is_empty()).then(|| {
        json!({
            "label": label,
            "href": href,
            "variant": one_of(&sent["variant"], &BUTTONS, "primary"),
            "align": one_of(&sent["align"], &ALIGNS, "left"),
        })
    })
}

fn video(sent: &Value) -> Option<Value> {
    let provider = one_of(&sent["provider"], &VIDEOS, "youtube");
    let id = text(&sent["videoId"], 40);
    addresses::is_video(provider, id).then(
        || json!({ "provider": provider, "videoId": id, "caption": text(&sent["caption"], 300) }),
    )
}

fn gallery(sent: &Value) -> Value {
    let images = sent["images"].as_array().into_iter().flatten();
    let images = images.filter_map(|image| {
        Some(json!({
            "src": addresses::image(&image["src"])?,
            "alt": text(&image["alt"], 300),
            "caption": text(&image["caption"], 300),
        }))
    });
    json!({
        "images": images.take(MOST_GALLERY_IMAGES).collect::<Vec<_>>(),
        "layout": one_of(&sent["layout"], &GALLERY_LAYOUTS, "grid"),
        "columns": whole(&sent["columns"], 2..=4, 3),
    })
}

fn module(sent: &Value) -> Option<Value> {
    let key = sent["module"].as_str()?;
    let config = site_modules::settings_of(key, &sent["config"])?;
    Some(json!({ "module": key, "config": config }))
}

/// The look of a section; what isn't sent is as usual.
pub(super) fn section(sent: &Value) -> Value {
    let color = sent["bgColor"].as_str().filter(|color| is_hex_color(color));
    let color = color.map(str::to_lowercase).unwrap_or_default();
    let image = addresses::image(&sent["bgImage"]).unwrap_or_default();
    let background = one_of(&sent["background"], &SECTION_BACKGROUNDS, "none");
    // A color or an image that isn't there leaves nothing behind the section.
    let is_missing =
        background == "color" && color.is_empty() || background == "image" && image.is_empty();
    let anchor = text(&sent["anchor"], 60).trim().to_lowercase();
    let is_anchor = !anchor.starts_with('-')
        && anchor
            .bytes()
            .all(|letter| letter.is_ascii_lowercase() || letter.is_ascii_digit() || letter == b'-');
    json!({
        "layout": one_of(&sent["layout"], &SECTION_LAYOUTS, "1"),
        "background": if is_missing { "none" } else { background },
        "bgColor": color,
        "bgImage": image,
        "bgGradient": one_of(&sent["bgGradient"], &SECTION_GRADIENTS, "accent"),
        "overlay": whole(&sent["overlay"], 0..=80, USUAL_OVERLAY),
        "padding": one_of(&sent["padding"], &SECTION_PADDINGS, "medium"),
        "width": one_of(&sent["width"], &SECTION_WIDTHS, "contained"),
        "height": one_of(&sent["height"], &SECTION_HEIGHTS, "auto"),
        "align": one_of(&sent["align"], &SECTION_ALIGNS, "top"),
        "animation": one_of(&sent["animation"], &SECTION_ANIMATIONS, "none"),
        "visibleOn": one_of(&sent["visibleOn"], &SECTION_SEEN_ON, "all"),
        "anchor": if is_anchor { anchor } else { String::new() },
    })
}
