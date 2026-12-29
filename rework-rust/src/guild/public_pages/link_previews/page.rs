//! The page of a preview: `<meta>` tags for the networks, and the way to the
//! real page for a person who would land on it. Names come from Discord:
//! everything is escaped.
use runique::{prelude::*, translation::Lang};

use base_settings::SETTINGS;
use base_writing::html::escaped;

pub const SITE_NAME: &str = "Kotbo";
/// The indigo of the dashboard, which Discord draws beside the preview.
pub const ACCENT: &str = "#818cf8";
pub const LISTED: &str = "index, follow";
pub const HIDDEN: &str = "noindex, nofollow";
/// The side of the pictures the bot draws.
const PICTURE: u32 = 512;
/// The pictures drawn before a change of their look aren't read again
/// (`OG_CARD_VERSION` of the bot).
const LOOK: u32 = 6;

/// A file shown as it is, instead of a drawn picture.
pub struct Media {
    pub path: String,
    pub mime_type: String,
}

/// What a link says of its page.
pub struct Description {
    pub title: String,
    pub text: String,
    /// The path of its picture.
    pub picture: Option<String>,
    pub picture_text: String,
    pub accent: String,
    /// The server, written above the title.
    pub author: Option<String>,
    /// `website`, `article` or `profile`.
    pub kind: &'static str,
    /// Whether a search engine may list the page: neither one behind a
    /// sign-in nor one about someone.
    pub is_listed: bool,
    pub lang: Lang,
    pub media: Option<Media>,
}

impl Description {
    /// What a page says before anything is known of it.
    pub fn usual(lang: Lang) -> Self {
        Self {
            title: said(&lang, "og_default_title", &[]),
            text: said(&lang, "og_default_desc", &[]),
            picture: None,
            picture_text: SITE_NAME.to_string(),
            accent: ACCENT.to_string(),
            author: None,
            kind: "website",
            is_listed: true,
            lang,
            media: None,
        }
    }

    pub fn robots(&self) -> &'static str {
        if self.is_listed { LISTED } else { HIDDEN }
    }

    /// The page for a link to `address`; `api` serves its pictures.
    pub fn written(&self, address: &str, api: &str) -> String {
        let is_french = self.lang.code() == "fr";
        let mut tags = vec![
            property("og:site_name", SITE_NAME),
            property("og:title", &self.title),
            property("og:description", &self.text),
            property("og:url", address),
            property("og:type", self.kind),
            property("og:locale", if is_french { "fr_FR" } else { "en_US" }),
            named("description", &self.text),
            named("robots", self.robots()),
            named("theme-color", &self.accent),
            named(
                "twitter:card",
                match self.media {
                    Some(_) => "summary_large_image",
                    None => "summary",
                },
            ),
            named("twitter:title", &self.title),
            named("twitter:description", &self.text),
        ];
        if let Some(media) = &self.media {
            let url = format!("{api}{}", media.path);
            let is_video = media.mime_type.starts_with("video/");
            let kind = if is_video { "video" } else { "image" };
            tags.push(property(&format!("og:{kind}"), &url));
            tags.push(property(&format!("og:{kind}:secure_url"), &url));
            tags.push(property(&format!("og:{kind}:type"), &media.mime_type));
            if is_video {
                // Without a size, Discord shows no player. Nobody keeps the real one.
                tags.push(property("og:video:width", "1280"));
                tags.push(property("og:video:height", "720"));
            } else {
                tags.push(named("twitter:image", &url));
            }
        }
        if let Some(picture) = &self.picture {
            let url = format!("{api}{picture}");
            tags.extend(picture_tags(&url, (PICTURE, PICTURE), &self.picture_text));
            tags.push(named("twitter:image", &url));
        }
        Page {
            lang: self.lang.code(),
            title: &self.title,
            text: &self.text,
            tags,
            address,
            api,
            script: String::new(),
        }
        .written()
    }

    pub fn embedded(&self, address: &str, api: &str) -> Embedded {
        let picture = self.picture.as_ref();
        Embedded {
            provider_url: SETTINGS.dashboard_url.clone(),
            title: self.title.clone(),
            author_name: self.author.clone(),
            author_url: self.author.is_some().then(|| address.to_string()),
            thumbnail_url: picture.map(|picture| format!("{api}{picture}")),
            thumbnail_width: picture.map(|_| PICTURE),
            thumbnail_height: picture.map(|_| PICTURE),
            ..Embedded::default()
        }
    }
}

/// What `oembed` answers. The format asks to leave out what isn't known.
#[derive(Serialize)]
pub struct Embedded {
    pub version: &'static str,
    #[serde(rename = "type")]
    pub kind: &'static str,
    pub provider_name: &'static str,
    pub provider_url: String,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub author_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub author_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub thumbnail_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub thumbnail_width: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub thumbnail_height: Option<u32>,
}

impl Default for Embedded {
    fn default() -> Self {
        Self {
            version: "1.0",
            kind: "link",
            provider_name: SITE_NAME,
            provider_url: String::new(),
            title: String::new(),
            author_name: None,
            author_url: None,
            thumbnail_url: None,
            thumbnail_width: None,
            thumbnail_height: None,
        }
    }
}

pub struct Page<'a> {
    pub lang: &'a str,
    pub title: &'a str,
    pub text: &'a str,
    pub tags: Vec<String>,
    pub address: &'a str,
    pub api: &'a str,
    /// More of its `<head>`, written as it is.
    pub script: String,
}

impl Page<'_> {
    pub fn written(&self) -> String {
        let (title, text, address) = (
            escaped(self.title),
            escaped(self.text),
            escaped(self.address),
        );
        let embedded = format!(
            "{}/api/og/oembed?url={}",
            self.api,
            runique::urlencoding::encode(self.address)
        );
        let embedded = escaped(&embedded);
        let (lang, script, tags) = (self.lang, &self.script, self.tags.join("\n"));
        format!(
            r#"<!doctype html>
<html lang="{lang}">
  <head>
    <meta charset="utf-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1" />
    <title>{title}</title>
{tags}
    <link rel="canonical" href="{address}" />
    <link rel="alternate" type="application/json+oembed" href="{embedded}" title="{title}" />{script}
    <meta http-equiv="refresh" content="0; url={address}" />
  </head>
  <body>
    <h1>{title}</h1>
    <p>{text}</p>
    <p><a href="{address}">{address}</a></p>
  </body>
</html>
"#
        )
    }
}

pub fn property(name: &str, content: &str) -> String {
    let content = escaped(content);
    format!("    <meta property=\"{name}\" content=\"{content}\" />")
}

pub fn named(name: &str, content: &str) -> String {
    let content = escaped(content);
    format!("    <meta name=\"{name}\" content=\"{content}\" />")
}

/// What a network asks of a PNG picture to show it.
pub fn picture_tags(url: &str, (width, height): (u32, u32), text: &str) -> [String; 6] {
    [
        property("og:image", url),
        property("og:image:secure_url", url),
        property("og:image:type", "image/png"),
        property("og:image:width", &width.to_string()),
        property("og:image:height", &height.to_string()),
        property("og:image:alt", text),
    ]
}

/// The path of the picture of the page `path`. `version` changes with what it
/// shows: a network keeps a picture it has seen.
pub fn picture_of(path: &str, version: &str) -> String {
    let (path, version) = (
        runique::urlencoding::encode(path),
        runique::urlencoding::encode(version),
    );
    format!("/api/og/image?path={path}&v={LOOK}.{version}")
}

/// A text of the bot in `lang`, with `values` in their places. What a value
/// holds is never read as a place to fill.
pub fn said(lang: &Lang, text: &str, values: &[(&str, &str)]) -> String {
    filled(&lang.get(&format!("bot.{text}")), values)
}

pub fn filled(text: &str, values: &[(&str, &str)]) -> String {
    let mut filled = String::with_capacity(text.len());
    let mut left = text;
    while let Some(start) = left.find('{') {
        let (before, from) = left.split_at(start);
        filled.push_str(before);
        let place = from.find('}').and_then(|end| {
            let name = &from[1..end];
            let value = values.iter().find(|(known, _)| *known == name)?;
            Some((value.1, end + 1))
        });
        let (written, read) = place.unwrap_or(("{", 1));
        filled.push_str(written);
        left = &from[read..];
    }
    filled.push_str(left);
    filled
}
