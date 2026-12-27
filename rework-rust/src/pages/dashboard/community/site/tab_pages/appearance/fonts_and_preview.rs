//! The fonts offered, and the site drawn small.
use std::borrow::Cow;

use runique::prelude::Serialize;

use crate::themes::{self, FONTS, Palette};
use tools::writing::translated_texts::text;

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

#[derive(Serialize)]
pub(super) struct FontGroup {
    pub(super) label: String,
    fonts: Vec<&'static str>,
}

#[derive(Serialize)]
pub(super) struct Preview<'a> {
    /// The Google Fonts sheet of the two fonts.
    pub(super) font_sheet: String,
    /// The colours, fonts and corners, as CSS variables.
    pub(super) style: String,
    pub(super) name: &'a str,
    pub(super) initial: String,
    pub(super) tagline: Cow<'a, str>,
    /// The server's own, from Discord.
    pub(super) discord_logo: &'a str,
    pub(super) discord_banner: &'a str,
}

/// The variables `site/appearance.js` sets again at each change.
pub(super) fn preview_style(resolved: &themes::Resolved, palette: &Palette) -> String {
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

pub(super) fn font_groups() -> Vec<FontGroup> {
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
