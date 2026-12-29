//! The rules as Discord shows them: a page for each message, the first one with the
//! greeting and the summary, the last one with the foot.
// Bot: regulationService.ts, `buildRegulationEmbeds`.
use runique::{prelude::tracing, translation::Lang};

use crate::bot_texts::said;
use base_discord::requests::messages::Embed;
use base_writing::sent_values::cut_text;

/// Discord refuses a message whose texts exceed 4000 characters all together: room is
/// kept for the title and the foot.
const MOST_TEXT: usize = 3900;
const AROUND: usize = 200;
const LONGEST_NAME: usize = 256;
const LONGEST_VALUE: usize = 1024;
const MOST_FIELDS: usize = 25;
/// Rules of ten messages are already huge: the rest is left out.
const MOST_PAGES: usize = 10;

const COLOR: u32 = 0x58_65f2;
const USUAL_EMOJI: &str = "📌";

/// An article to show.
pub(super) struct Shown<'a> {
    pub title: &'a str,
    pub description: &'a str,
    pub emoji: Option<&'a str>,
}

/// The name, the value, and whether it sits beside the others.
type Field = (String, String, bool);

struct Page {
    fields: Vec<Field>,
    length: usize,
}

/// As Discord counts them.
fn length(text: &str) -> usize {
    text.encode_utf16().count()
}

/// `published_at` in seconds.
pub(super) fn drawn(
    lang: Lang,
    server_name: &str,
    articles: &[Shown<'_>],
    published_at: i64,
) -> Vec<Embed> {
    let greeting = [
        said(lang, "panel_regulation_welcome", &[("guild", server_name)]),
        said(lang, "panel_regulation_read", &[]),
        said(lang, "panel_regulation_synced", &[]),
    ]
    .join("\n");
    let count = articles.len().to_string();
    let when = format!("<t:{published_at}:R>");
    let summary = [
        said(
            lang,
            "panel_regulation_articles_active",
            &[("count", &count)],
        ),
        said(lang, "panel_regulation_updated", &[("when", &when)]),
    ]
    .join(" · ");
    let summary = (said(lang, "panel_regulation_summary", &[]), summary, false);

    let mut pages = vec![Page {
        length: AROUND + length(&greeting) + length(&summary.0) + length(&summary.1),
        fields: vec![summary],
    }];
    'articles: for (place, article) in articles.iter().enumerate() {
        for field in fields_of(lang, article, place + 1) {
            if !place_in(&mut pages, field) {
                let left = articles.len() - place;
                tracing::warn!(left, "articles du règlement hors des messages");
                break 'articles;
            }
        }
    }

    let total = pages.len();
    let of_all = total.to_string();
    let drawn = pages.into_iter().enumerate().map(|(place, page)| Embed {
        title: if total == 1 {
            said(lang, "panel_regulation_title", &[])
        } else {
            let number = (place + 1).to_string();
            let values = [("page", number.as_str()), ("total", &of_all)];
            said(lang, "panel_regulation_page_title", &values)
        },
        description: (place == 0).then(|| greeting.clone()),
        color: COLOR,
        fields: page.fields,
        footer: (place + 1 == total).then(|| said(lang, "panel_regulation_footer", &[])),
        ..Embed::default()
    });
    drawn.collect()
}

/// Adds the field to the last page, or to a new one; `false` once there are too many.
fn place_in(pages: &mut Vec<Page>, field: Field) -> bool {
    let cost = length(&field.0) + length(&field.1);
    let is_full = pages
        .last()
        .is_none_or(|page| page.fields.len() >= MOST_FIELDS || page.length + cost > MOST_TEXT);
    if is_full {
        if pages.len() >= MOST_PAGES {
            return false;
        }
        pages.push(Page {
            fields: Vec::new(),
            length: AROUND,
        });
    }
    if let Some(page) = pages.last_mut() {
        page.fields.push(field);
        page.length += cost;
    }
    true
}

/// One field for an article, or several when its description is too long for one.
fn fields_of(lang: Lang, article: &Shown<'_>, number: usize) -> Vec<Field> {
    let emoji = article.emoji.map(str::trim).unwrap_or_default();
    let number = number.to_string();
    let values = [
        ("emoji", if emoji.is_empty() { USUAL_EMOJI } else { emoji }),
        ("index", number.as_str()),
        ("title", article.title),
    ];
    let description = article.description.trim();
    let missing = said(lang, "panel_regulation_article_no_desc", &[]);
    let description = if description.is_empty() {
        missing.as_str()
    } else {
        description
    };
    let parts = split(description, LONGEST_VALUE).into_iter().enumerate();
    parts
        .map(|(place, part)| {
            let key = if place == 0 {
                "panel_regulation_article_heading"
            } else {
                "panel_regulation_article_heading_continued"
            };
            let name = said(lang, key, &values);
            let name = if length(&name) > LONGEST_NAME {
                format!("{}…", cut_text(&name, LONGEST_NAME - 1))
            } else {
                name
            };
            (name, part.to_string(), false)
        })
        .collect()
}

/// `text` in parts of `longest` at the most, cut at a line or a word when one ends past
/// the middle.
fn split(text: &str, longest: usize) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut rest = text.trim();
    while length(rest) > longest {
        // The character just after the limit may be the space to cut at.
        let window = cut_text(rest, longest + 1);
        let is_far = |at: &usize| length(&window[..*at]) >= longest / 2;
        let cut = window
            .rfind('\n')
            .filter(is_far)
            .or_else(|| window.rfind(' ').filter(is_far))
            .unwrap_or_else(|| cut_text(rest, longest).len());
        parts.push(rest[..cut].trim());
        rest = rest[cut..].trim();
    }
    if !rest.is_empty() {
        parts.push(rest);
    }
    parts
}
