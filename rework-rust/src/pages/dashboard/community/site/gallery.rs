//! The gallery of site templates, as `SiteTemplateGallery.svelte` and
//! `TemplateThumb.svelte`: Kotbo's own first, then those the servers shared.
//! Applying one replaces the theme, the menu and the home page; sharing
//! publishes the server's site as a template, its texts replaced by samples.
//!
//! The gallery opens over any tab, from `?gallery=1`, or `?gallery=share` for
//! the form that shares the site.
use runique::prelude::serde_json::Value;
use runique::prelude::{Deserialize, Serialize};

use super::themes::{self, Palette};
use crate::pages::dashboard::shared::{
    page_links::query_of,
    translated_texts::{number, text, text_with},
};

/// The categories of a template and their label; the last is only the gallery's.
pub const CATEGORIES: [(&str, &str); 7] = [
    ("general", "ste_tpl_general"),
    ("gaming", "ste_tpl_gaming"),
    ("rp", "ste_tpl_rp"),
    ("esport", "ste_tpl_esport"),
    ("etude", "ste_tpl_etude"),
    ("dev", "ste_tpl_dev"),
    ("autre", "ste_gal_cat_other"),
];

/// A sketch shows that many sections, and that many parts in a column.
const SECTIONS_SHOWN: usize = 5;
const PARTS_SHOWN: usize = 4;
const SECTION_BACKGROUNDS: [&str; 7] = [
    "none", "surface", "accent", "dark", "image", "color", "gradient",
];
const GRADIENTS: [&str; 6] = ["accent", "sunset", "ocean", "forest", "night", "aurora"];

/// `GET …/templates?category=&q=`.
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct TemplatesAnswer {
    pub templates: Vec<Template>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Template {
    id: String,
    /// One of Kotbo's own.
    official: bool,
    name: String,
    description: Option<String>,
    category: String,
    theme: String,
    theme_settings: Value,
    /// The document of its home page.
    home: Option<Node>,
    page_count: i64,
    uses: i64,
    /// Shared by this server.
    mine: bool,
}

/// A node of a site document.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Node {
    #[serde(rename = "type")]
    kind: String,
    attrs: Value,
    content: Vec<Node>,
}

/// What the member asked of the gallery, read in the address.
pub struct Asked<'a> {
    /// `share` for the form that shares the site.
    pub gallery: &'a str,
    pub category: &'a str,
    pub search: &'a str,
}

impl Asked<'_> {
    /// The category asked, when it is one.
    pub fn category(&self) -> Option<&'static str> {
        CATEGORIES
            .iter()
            .map(|(category, _)| *category)
            .find(|category| *category == self.category)
    }

    /// What `GET …/templates` is asked.
    pub fn query(&self) -> String {
        query_of(&[
            ("category", self.category().unwrap_or_default()),
            ("q", self.search.trim()),
        ])
    }
}

/// What `components/site/gallery.html` shows.
#[derive(Serialize)]
pub struct Gallery {
    /// The page without the gallery.
    closes_to: String,
    title: String,
    description: String,
    may_manage: bool,
    /// The form that shares the site, instead of the templates.
    is_sharing: bool,
    share_href: String,
    browse_href: String,
    categories: Vec<Category>,
    /// The category kept while searching.
    category: &'static str,
    search: String,
    /// The bot didn't answer.
    is_missing: bool,
    cards: Vec<Card>,
    /// The categories a shared site can go in.
    share_categories: Vec<Choice>,
    /// What to say once a template is applied; `{pages}` is read in the answer.
    applied: String,
    report_question: String,
}

/// A link of `components/actions/filters.html`.
#[derive(Serialize)]
struct Category {
    label: String,
    href: String,
    active: bool,
}

#[derive(Serialize)]
struct Choice {
    value: &'static str,
    label: String,
}

#[derive(Serialize)]
struct Card {
    /// Its id, as an address holds it.
    id: String,
    title: String,
    /// `official` or `mine`.
    badge: Option<&'static str>,
    description: String,
    /// How many pages, and how often it was used.
    said: String,
    thumb: Thumb,
    can_be_deleted: bool,
    can_be_reported: bool,
    apply_question: String,
    delete_question: String,
}

/// What `components/site/template_thumb.html` draws: the home page as a
/// sketch, in the colours and the corners of its theme.
#[derive(Serialize)]
struct Thumb {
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

/// The gallery over the page `here`, with what the bot `listed`.
pub fn gallery(
    listed: Option<TemplatesAnswer>,
    asked: &Asked,
    here: &str,
    may_manage: bool,
) -> Gallery {
    let category = asked.category().unwrap_or_default();
    let search = asked.search.trim();
    let is_sharing = asked.gallery == "share" && may_manage;
    let opened = |gallery: &str, category: &str| {
        format!(
            "{here}{}",
            query_of(&[("gallery", gallery), ("category", category), ("gq", search)])
        )
    };
    let mut categories = vec![Category {
        label: text("ste_gal_all"),
        href: opened("1", ""),
        active: category.is_empty(),
    }];
    categories.extend(CATEGORIES.iter().map(|(each, label)| Category {
        label: text(label),
        href: opened("1", each),
        active: *each == category,
    }));
    let (title, description) = if is_sharing {
        ("ste_gal_share_title", "ste_gal_share_desc")
    } else {
        ("ste_gal_title", "ste_gal_desc")
    };
    Gallery {
        closes_to: here.to_string(),
        title: text(title),
        description: text(description),
        may_manage,
        is_sharing,
        share_href: opened("share", category),
        browse_href: opened("1", category),
        categories,
        category,
        search: search.to_string(),
        is_missing: listed.is_none(),
        cards: listed
            .map(|answer| answer.templates)
            .unwrap_or_default()
            .iter()
            .map(|template| card(template, may_manage))
            .collect(),
        share_categories: CATEGORIES
            .iter()
            .map(|(value, label)| Choice {
                value,
                label: text(label),
            })
            .collect(),
        applied: text_with("ste_gal_applied", &[("count", "{pages}")]),
        report_question: format!(
            "{}\n\n{}",
            text("ste_gal_report_title"),
            text("ste_gal_report_desc")
        ),
    }
}

fn card(template: &Template, may_manage: bool) -> Card {
    // One of Kotbo's own is named after its category.
    let own_title = CATEGORIES
        .iter()
        .find(|(category, _)| template.official && *category == template.category)
        .map(|(_, label)| text(label));
    let title = own_title.unwrap_or_else(|| template.name.clone());
    let pages = number(template.page_count);
    let mut said = text_with("ste_gal_pages", &[("count", &pages)]);
    if !template.official {
        let uses = text_with("ste_gal_uses", &[("count", &number(template.uses))]);
        said = format!("{said} · {uses}");
    }
    let apply_question = [
        text_with("ste_gal_apply_title", &[("name", &title)]),
        String::new(),
        text("ste_gal_apply_desc"),
        String::new(),
        format!("• {}", text("ste_gal_impact_theme")),
        format!("• {}", text("ste_gal_impact_menu")),
        format!(
            "• {}",
            text_with("ste_gal_impact_pages", &[("count", &pages)])
        ),
        format!("• {}", text("ste_gal_impact_keep")),
    ]
    .join("\n");
    let delete_question = format!(
        "{}\n\n{}",
        text("ste_gal_delete_title"),
        text_with("ste_gal_delete_desc", &[("name", &template.name)])
    );
    let is_mine = template.mine && may_manage;
    Card {
        id: urlencoding::encode(&template.id).into_owned(),
        badge: if template.official {
            Some("official")
        } else if template.mine {
            Some("mine")
        } else {
            None
        },
        description: template.description.clone().unwrap_or_default(),
        said,
        thumb: thumb(template),
        can_be_deleted: is_mine,
        can_be_reported: !is_mine && !template.official,
        apply_question,
        delete_question,
        title,
    }
}

fn thumb(template: &Template) -> Thumb {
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
                parts: parts(std::slice::from_ref(node)),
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
                parts: parts(&column.content),
            })
            .collect(),
    }
}

/// What the first blocks of a column look like from afar.
fn parts(nodes: &[Node]) -> Vec<&'static str> {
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
