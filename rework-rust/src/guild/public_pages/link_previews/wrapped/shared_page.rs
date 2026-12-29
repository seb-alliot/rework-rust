//! The page of a shared Wrapped: its tags, its pictures and the container
//! Discord draws in place of its usual preview.
use runique::prelude::serde_json::{Value, json};

use super::{
    super::page::{Embedded, HIDDEN, Page, SITE_NAME, named, picture_tags, property},
    CARDS, LONGEST_TITLE,
    subject::{Subject, plain},
};

const POSTER: (u32, u32) = (1200, 630);
/// The side of a card of the mosaic.
const CARD: u32 = 1080;
const LONGEST_TEXT: usize = 300;
const LONGEST_EMBEDDED_TEXT: usize = 220;
const LONGEST_PICTURE_TEXT: usize = 200;

pub struct SharedPage {
    pub subject: Subject,
    /// Its path on the dashboard.
    pub path: String,
    /// The start of the path of its pictures.
    pub pictures: String,
    /// Four cards instead of the poster.
    pub is_mosaic: bool,
    /// The language the link asks for, which its pictures follow.
    pub lang: Option<&'static str>,
    pub title: String,
    pub open: String,
}

impl SharedPage {
    /// Its pictures, the poster first, and the size of each.
    fn drawn(&self, api: &str) -> (Vec<String>, (u32, u32)) {
        if !self.is_mosaic {
            return (vec![self.poster(api)], POSTER);
        }
        let version = self.version();
        let cards = (0..CARDS)
            .map(|card| format!("{api}{}/card/{card}.png?v={version}", self.pictures))
            .collect();
        (cards, (CARD, CARD))
    }

    fn poster(&self, api: &str) -> String {
        format!("{api}{}.png?v={}", self.pictures, self.version())
    }

    fn version(&self) -> String {
        let version = runique::urlencoding::encode(&self.subject.version);
        match self.lang {
            Some(lang) => format!("{version}&lang={lang}"),
            None => version.into_owned(),
        }
    }

    /// The page, for the dashboard at `dashboard`.
    pub fn written(&self, dashboard: &str, api: &str) -> String {
        let subject = &self.subject;
        let address = format!("{dashboard}{}", self.path);
        let text = clipped(&plain(&subject.summary), LONGEST_TEXT);
        let picture_text = subject.picture_text(LONGEST_TITLE);
        let (pictures, size) = self.drawn(api);
        let is_french = subject.lang.code() == "fr";
        let mut tags = vec![
            property("og:site_name", SITE_NAME),
            property("og:title", &self.title),
            property("og:description", &text),
            property("og:url", &address),
            property("og:type", "website"),
            property("og:locale", if is_french { "fr_FR" } else { "en_US" }),
            named("description", &text),
            named("robots", HIDDEN),
            named("theme-color", subject.accent()),
            named("twitter:card", "summary_large_image"),
            named("twitter:title", &self.title),
            named("twitter:description", &text),
        ];
        for picture in &pictures {
            tags.extend(picture_tags(picture, size, &picture_text));
        }
        if let Some(first) = pictures.first() {
            tags.push(named("twitter:image", first));
        }
        tags.push(named("twitter:image:alt", &picture_text));
        let component = self.component(&address, api, &pictures, &picture_text);
        Page {
            lang: subject.lang.code(),
            title: &self.title,
            text: &text,
            tags,
            address: &address,
            api,
            script: format!(
                "\n    <script id=\"discord:component-embed\" type=\"application/json\">{component}</script>"
            ),
        }
        .written()
    }

    /// The container Discord draws instead of its usual preview. `<` is
    /// written so that it can't close the `<script>`.
    fn component(&self, address: &str, api: &str, pictures: &[String], alt: &str) -> String {
        let subject = &self.subject;
        let text = clipped(&plain(&subject.summary), LONGEST_EMBEDDED_TEXT);
        let alt = clipped(alt, LONGEST_PICTURE_TEXT);
        let shown: Vec<Value> = pictures
            .iter()
            .map(|url| json!({ "media": { "url": url }, "description": alt }))
            .collect();
        let invite = format!("{api}/api/public/invite");
        let add = subject.said("wrapped_share_invite");
        let component = json!({
            "component": {
                "type": 17,
                "accent_color": subject.accent_number(),
                "components": [
                    { "type": 10, "content": format!("# {}\n{text}", self.title) },
                    { "type": 12, "items": shown },
                    { "type": 1, "components": [
                        { "type": 2, "style": 5, "url": address, "label": self.open },
                        { "type": 2, "style": 5, "url": invite, "label": add },
                    ] },
                ],
            },
        });
        component.to_string().replace('<', "\\u003c")
    }

    pub fn embedded(&self, dashboard: &str, api: &str) -> Embedded {
        let address = format!("{dashboard}{}", self.path);
        let author = self.subject.guild_name.clone();
        let is_invitation = self.path.starts_with("/wrapped");
        Embedded {
            provider_url: if is_invitation {
                address.clone()
            } else {
                dashboard.to_string()
            },
            title: self.title.clone(),
            author_url: author.is_some().then_some(address),
            author_name: author,
            thumbnail_url: Some(self.poster(api)),
            thumbnail_width: Some(POSTER.0),
            thumbnail_height: Some(POSTER.1),
            ..Embedded::default()
        }
    }
}

/// `text` within `longest` bytes, with `…` when it is cut.
pub(super) fn clipped(text: &str, longest: usize) -> String {
    if text.len() <= longest {
        return text.to_string();
    }
    let end = text.floor_char_boundary(longest.saturating_sub("…".len()));
    format!("{}…", text[..end].trim_end())
}
