//! The look of the site, as `SiteTemplatesCard.svelte`, `SiteAppearance.svelte`,
//! `SiteNavigationEditor.svelte` and `AssetPicker.svelte`: the templates, the
//! theme and its fine settings, the logo, banner and favicon, the free CSS, a
//! preview of the published site, and the menu.
use chrono_tz::Tz;
use runique::prelude::Serialize;
use runique::prelude::serde_json::{Value, json};

use super::saved::{Asset, NavItem, Site, SiteState};
use super::themes::{self, FONTS, MODES, Palette, THEMES};
use crate::common::crypto::random_text;
use crate::pages::dashboard::shared::translated_texts::{
    Texts, date_and_time, text, text_with, texts,
};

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

/// The fonts by family: a font no family holds goes with the others.
const FONT_FAMILIES: [(&str, &[&str]); 5] = [
    (
        "ste_font_group_neutral",
        &["Inter", "Roboto", "Open Sans", "Lato", "Barlow"],
    ),
    (
        "ste_font_group_geometric",
        &[
            "Montserrat",
            "Poppins",
            "Outfit",
            "DM Sans",
            "Manrope",
            "Space Grotesk",
        ],
    ),
    ("ste_font_group_rounded", &["Nunito", "Rubik"]),
    (
        "ste_font_group_serif",
        &["Merriweather", "Source Serif 4", "Fraunces", "Cinzel"],
    ),
    (
        "ste_font_group_retro",
        &["JetBrains Mono", "Press Start 2P", "Orbitron"],
    ),
];

/// Where an entry of the menu can lead in the site, as the bot's
/// `SITE_NAV_SECTIONS`.
const SECTIONS: [(&str, &str); 7] = [
    ("home", "ste_link_home"),
    ("wiki", "ste_link_wiki"),
    ("blog", "ste_link_blog"),
    ("search", "ste_section_search"),
    ("me", "ste_section_me"),
    ("votes", "ste_section_votes"),
    ("forum", "ste_section_forum"),
];

/// The bot's `SITE_NAV_LIMITS`.
const MOST_ENTRIES: usize = 12;
const MOST_UNDER_ONE: usize = 12;
const LONGEST_LABEL: usize = 40;

/// What an entry added to the menu says.
const ENTRY_TEXTS: &[&str] = &[
    "common_delete",
    "ste_move_down",
    "ste_move_up",
    "ste_nav_add_child",
    "ste_nav_dropdown_hint",
    "ste_nav_label",
    "ste_nav_target",
    "ste_nav_target_none",
    "ste_nav_target_page",
    "ste_nav_target_section",
    "ste_nav_target_url",
];

/// What `components/site/appearance.html` shows.
#[derive(Serialize)]
pub struct Appearance {
    templates: Templates,
    look: Look,
    menu: Menu,
    assets: Vec<Image>,
}

/// The card that opens the gallery.
#[derive(Serialize)]
struct Templates {
    /// When the template that can still be undone was applied.
    undo_title: Option<String>,
    undo_question: String,
    browse_href: String,
    share_href: String,
}

#[derive(Serialize)]
struct Look {
    /// Every theme, for the script that redraws the preview.
    themes: String,
    /// As saved: it may be an old name.
    theme: String,
    /// The owner's settings, as saved.
    settings: String,
    cards: Vec<ThemeCard>,
    modes: Vec<Choice>,
    mode: &'static str,
    preview_modes: Vec<Choice>,
    preview_mode: &'static str,
    accent: String,
    has_own_accent: bool,
    radius: u8,
    font_groups: Vec<FontGroup>,
    font: &'static str,
    heading_font: &'static str,
    backgrounds: Vec<Choice>,
    background: &'static str,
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
struct Choice {
    value: &'static str,
    label: String,
}

#[derive(Serialize)]
struct FontGroup {
    label: String,
    fonts: Vec<&'static str>,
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

#[derive(Serialize)]
struct Preview {
    /// The Google Fonts sheet of the two fonts.
    font_sheet: String,
    /// The colours, fonts and corners, as CSS variables.
    style: String,
    name: String,
    initial: String,
    tagline: String,
    /// The server's own, from Discord.
    discord_logo: String,
    discord_banner: String,
}

#[derive(Serialize)]
struct Menu {
    entries: Vec<Entry>,
    pages: Vec<PageChoice>,
    sections: Vec<Choice>,
    most_entries: usize,
    most_under_one: usize,
    longest_label: usize,
    /// Why no entry can be added once the menu is full.
    full: String,
}

#[derive(Serialize)]
struct Entry {
    /// What its fields are named after.
    key: String,
    /// The key of the one it is under; empty at the top.
    parent: String,
    id: String,
    label: String,
    /// `page`, `section`, `url` or `none`.
    kind: &'static str,
    page_id: String,
    /// The page it leads to is gone: kept as it is until the member picks another.
    page_is_gone: bool,
    section: String,
    href: String,
    under: Vec<Entry>,
}

/// What `pages/dashboard/community/_site_menu_entry.html` shows.
#[derive(Serialize)]
pub struct NewEntry {
    /// Where the forms go.
    address: String,
    entry: Entry,
    menu: Menu,
    text: Texts,
}

#[derive(Serialize)]
struct PageChoice {
    id: String,
    title: String,
}

/// An image of the site's library.
#[derive(Serialize)]
struct Image {
    id: String,
    url: String,
    /// Its size on screen and on disk.
    said: String,
}

/// The appearance tab of `site`, at the address `here`; `assets`: its library.
pub fn appearance(
    state: &SiteState,
    site: &Site,
    assets: Vec<Asset>,
    here: &str,
    zone: &Tz,
) -> Appearance {
    Appearance {
        templates: templates(site, here, zone),
        look: look(state, site),
        menu: menu(state, site),
        assets: assets.into_iter().map(image).collect(),
    }
}

fn templates(site: &Site, here: &str, zone: &Tz) -> Templates {
    let undo_title = site.settings.template_undo().map(|applied_at| {
        let date = applied_at
            .map(|at| date_and_time(&at, zone))
            .unwrap_or_default();
        text_with("ste_gal_undo_banner", &[("date", &date)])
    });
    Templates {
        undo_title,
        undo_question: [
            text("ste_gal_undo_title"),
            String::new(),
            text("ste_gal_undo_desc"),
            String::new(),
            format!("• {}", text("ste_gal_undo_impact_pages")),
            format!("• {}", text("ste_gal_undo_impact_theme")),
        ]
        .join("\n"),
        browse_href: format!("{here}?gallery=1"),
        share_href: format!("{here}?gallery=share"),
    }
}

fn look(state: &SiteState, site: &Site) -> Look {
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

/// The variables `site/appearance.js` sets again at each change.
fn preview_style(resolved: &themes::Resolved, palette: &Palette) -> String {
    format!(
        "--pv-bg: {}; --pv-surface: {}; --pv-surface-strong: {}; --pv-text: {}; --pv-muted: {}; \
         --pv-border: {}; --pv-header: {}; --pv-header-text: {}; --pv-footer: {}; \
         --pv-footer-text: {}; --pv-accent: {}; --pv-on-accent: {}; --pv-radius: {}px; \
         --pv-font: \"{}\"; --pv-heading: \"{}\";",
        palette.background,
        palette.surface,
        palette.surface_strong,
        palette.text,
        palette.muted,
        palette.border,
        palette.header,
        palette.header_text,
        palette.footer,
        palette.footer_text,
        resolved.accent,
        resolved.on_accent,
        resolved.radius,
        resolved.font,
        resolved.heading_font,
    )
}

fn font_groups() -> Vec<FontGroup> {
    let mut groups: Vec<FontGroup> = FONT_FAMILIES
        .iter()
        .map(|(label, fonts)| FontGroup {
            label: text(label),
            fonts: fonts
                .iter()
                .copied()
                .filter(|font| FONTS.contains(font))
                .collect(),
        })
        .filter(|group| !group.fonts.is_empty())
        .collect();
    let others: Vec<&str> = FONTS
        .iter()
        .copied()
        .filter(|font| !groups.iter().any(|group| group.fonts.contains(font)))
        .collect();
    if !others.is_empty() {
        groups.push(FontGroup {
            label: text("ste_font_group_other"),
            fonts: others,
        });
    }
    groups
}

fn menu(state: &SiteState, site: &Site) -> Menu {
    let pages: Vec<PageChoice> = state
        .pages
        .iter()
        .filter(|page| page.kind == "PAGE")
        .map(|page| PageChoice {
            id: page.id.clone(),
            title: page.title.clone(),
        })
        .collect();
    let entries = site
        .navigation
        .iter()
        .enumerate()
        .map(|(index, item)| entry(item, &pages, index.to_string(), String::new()))
        .collect();
    Menu {
        entries,
        pages,
        sections: SECTIONS
            .iter()
            .map(|(value, label)| Choice {
                value,
                label: text(label),
            })
            .collect(),
        most_entries: MOST_ENTRIES,
        most_under_one: MOST_UNDER_ONE,
        longest_label: LONGEST_LABEL,
        full: text_with(
            "ste_nav_reason_limit",
            &[("max", &MOST_ENTRIES.to_string())],
        ),
    }
}

/// An entry the member adds under the entry `parent`, at the top when it is empty.
pub fn new_entry(state: &SiteState, site: &Site, parent: &str, address: String) -> NewEntry {
    let key = random_text::<6>().map(|letters| format!("nav-{letters}"));
    let key = key.unwrap_or_default();
    NewEntry {
        address,
        entry: Entry {
            id: key.clone(),
            key,
            parent: parent.to_string(),
            label: String::new(),
            kind: "section",
            page_id: String::new(),
            page_is_gone: false,
            section: SECTIONS[0].0.to_string(),
            href: String::new(),
            under: Vec::new(),
        },
        menu: menu(state, site),
        text: texts(ENTRY_TEXTS),
    }
}

fn entry(item: &NavItem, pages: &[PageChoice], key: String, parent: String) -> Entry {
    let target = item.target.as_ref();
    let kind = match target.map(|target| target.kind.as_str()) {
        Some("page") => "page",
        Some("section") => "section",
        Some("url") => "url",
        _ => "none",
    };
    let (page_id, section, href) = target
        .map(|target| {
            (
                target.page_id.clone(),
                target.section.clone(),
                target.href.clone(),
            )
        })
        .unwrap_or_default();
    Entry {
        id: item.id.clone(),
        label: item.label.clone(),
        kind,
        page_is_gone: kind == "page" && !pages.iter().any(|page| page.id == page_id),
        page_id,
        section,
        href,
        under: item
            .children
            .iter()
            .enumerate()
            .map(|(index, under)| entry(under, pages, format!("{key}-{index}"), key.clone()))
            .collect(),
        key,
        parent,
    }
}

fn image(asset: Asset) -> Image {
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
