//! The colors, the fonts and the images of the site.
use runique::prelude::{
    Serialize,
    serde_json::{Value, json},
};

use super::fonts_and_preview::{FontGroup, Preview, font_groups, preview_style};
use crate::{
    saved::{Asset, Site, SiteState},
    themes::{self, MODES, Palette, THEMES},
};
use pages_core::dashboard::shared::writing::translated_texts::text;

/// The label of each theme.
const THEME_LABELS: [(&str, &str); 8] = [
    ("azur", "ste_theme_azur"),
    ("carbone", "ste_theme_carbone"),
    ("aurore", "ste_theme_aurore"),
    ("braise", "ste_theme_braise"),
    ("foret", "ste_theme_foret"),
    ("royaume", "ste_theme_royaume"),
    ("papier", "ste_theme_papier"),
    ("documentation", "ste_theme_documentation"),
];

const MODE_LABELS: [&str; 3] = ["ste_mode_auto", "ste_mode_light", "ste_mode_dark"];

/// Where an entry of the menu can lead in the site, as the bot's
/// `SITE_NAV_SECTIONS`.
pub(super) const SECTIONS: [(&str, &str); 7] = [
    ("home", "ste_link_home"),
    ("wiki", "ste_link_wiki"),
    ("blog", "ste_link_blog"),
    ("search", "ste_section_search"),
    ("me", "ste_section_me"),
    ("votes", "ste_section_votes"),
    ("forum", "ste_section_forum"),
];

#[derive(Serialize)]
pub(super) struct Look {
    /// Every theme, for the script that redraws the preview.
    themes: String,
    /// As saved: it may be an old name.
    theme: String,
    /// The owner's settings, as saved.
    pub(super) settings: String,
    cards: Vec<ThemeCard>,
    modes: Vec<Choice>,
    mode: &'static str,
    preview_modes: Vec<Choice>,
    preview_mode: &'static str,
    pub(super) accent: String,
    has_own_accent: bool,
    pub(super) radius: u8,
    font_groups: Vec<FontGroup>,
    pub(super) font: &'static str,
    pub(super) heading_font: &'static str,
    backgrounds: Vec<Choice>,
    pub(super) background: &'static str,
    slots: Vec<Slot>,
    custom_css: String,
    preview: Preview,
}

#[derive(Serialize)]
struct ThemeCard {
    key: &'static str,
    label: String,
    /// Where its menu sits and its default mode.
    said: String,
    is_picked: bool,
    has_side_menu: bool,
    accent: &'static str,
    palettes: [&'static Palette; 2],
}

#[derive(Serialize)]
pub(super) struct Choice {
    pub(super) value: &'static str,
    pub(super) label: String,
}

/// The logo, the banner or the favicon.
#[derive(Serialize)]
struct Slot {
    /// `logoUrl`, `bannerUrl` or `faviconUrl`: the field the bot saves.
    name: &'static str,
    label: String,
    /// The site's own image.
    own: String,
    /// What Discord gives when the site has none.
    from_discord: String,
    is_banner: bool,
}

/// An image of the site's library.
#[derive(Serialize)]
pub(super) struct Image {
    pub(super) id: String,
    url: String,
    /// Its size on screen and on disk.
    said: String,
}

pub(super) fn current_look(state: &SiteState, site: &Site) -> Look {
    let resolved = themes::resolve(&site.theme, &site.theme_settings);
    let choice = |(value, label): (&&'static str, &&str)| Choice {
        value,
        label: text(label),
    };
    let modes: Vec<Choice> = MODES.iter().zip(&MODE_LABELS).map(choice).collect();
    let preview_mode = if resolved.mode == "dark" {
        "dark"
    } else {
        "light"
    };
    let settings = if site.theme_settings.is_object() {
        site.theme_settings.to_string()
    } else {
        "{}".to_string()
    };
    let server = state.guild.as_ref();
    let from_discord = |banner: bool| {
        server
            .and_then(|server| {
                if banner {
                    server.banner_url.clone()
                } else {
                    server.icon_url.clone()
                }
            })
            .unwrap_or_default()
    };
    let slot = |name, label: &str, own: &Option<String>, is_banner| Slot {
        name,
        label: text(label),
        own: own.clone().unwrap_or_default(),
        from_discord: from_discord(is_banner),
        is_banner,
    };
    let name = site
        .name
        .clone()
        .filter(|name| !name.is_empty())
        .or_else(|| {
            server
                .map(|server| server.name.clone())
                .filter(|name| !name.is_empty())
        })
        .unwrap_or_else(|| site.slug.clone());
    let palette = if preview_mode == "dark" {
        &resolved.theme.dark
    } else {
        &resolved.theme.light
    };
    Look {
        themes: json!(THEMES).to_string(),
        theme: site.theme.clone(),
        settings,
        cards: THEMES
            .iter()
            .map(|theme| {
                let label = THEME_LABELS
                    .iter()
                    .find(|(key, _)| *key == theme.key)
                    .map_or_else(|| theme.key.to_string(), |(_, label)| text(label));
                let menu = if theme.nav_layout == "side" {
                    text("ste_nav_side")
                } else {
                    text("ste_nav_top")
                };
                let mode = MODES
                    .iter()
                    .zip(&MODE_LABELS)
                    .find(|(mode, _)| **mode == theme.mode)
                    .map(|(_, label)| text(label))
                    .unwrap_or_default();
                ThemeCard {
                    key: theme.key,
                    label,
                    said: format!("{menu} · {mode}"),
                    is_picked: theme.key == resolved.theme.key,
                    has_side_menu: theme.nav_layout == "side",
                    accent: theme.accent,
                    palettes: [&theme.light, &theme.dark],
                }
            })
            .collect(),
        preview_modes: MODES.iter().zip(&MODE_LABELS).skip(1).map(choice).collect(),
        modes,
        mode: resolved.mode,
        preview_mode,
        has_own_accent: site
            .theme_settings
            .get("accent")
            .and_then(Value::as_str)
            .is_some_and(|accent| !accent.is_empty()),
        radius: resolved.radius,
        font_groups: font_groups(),
        font: resolved.font,
        heading_font: resolved.heading_font,
        backgrounds: vec![
            Choice {
                value: "plain",
                label: text("ste_bg_plain"),
            },
            Choice {
                value: "banner",
                label: text("ste_bg_banner"),
            },
        ],
        background: resolved.background,
        slots: vec![
            slot("logoUrl", "ste_logo", &site.logo_url, false),
            slot("bannerUrl", "ste_banner", &site.banner_url, true),
            slot("faviconUrl", "ste_favicon", &site.favicon_url, false),
        ],
        custom_css: site.custom_css.clone().unwrap_or_default(),
        preview: Preview {
            font_sheet: themes::font_sheet(resolved.font, resolved.heading_font),
            style: preview_style(&resolved, palette),
            initial: name
                .chars()
                .next()
                .map(|first| first.to_uppercase().to_string())
                .unwrap_or_default(),
            name,
            tagline: site
                .tagline
                .clone()
                .filter(|tagline| !tagline.is_empty())
                .unwrap_or_else(|| text("ste_preview_text")),
            discord_logo: from_discord(false),
            discord_banner: from_discord(true),
        },
        accent: resolved.accent,
    }
}

pub(super) fn image(asset: Asset) -> Image {
    // The units are the dashboard's own, in every language.
    let megabyte = 1024.0 * 1024.0;
    let bytes = asset.size_bytes as f64;
    let weight = if bytes > megabyte {
        format!("{:.1} Mo", bytes / megabyte)
    } else {
        format!("{} Ko", (bytes / 1024.0).round())
    };
    Image {
        said: match (asset.width, asset.height) {
            (Some(width), Some(height)) => format!("{width}×{height} · {weight}"),
            _ => weight,
        },
        id: asset.id,
        url: asset.url,
    }
}
