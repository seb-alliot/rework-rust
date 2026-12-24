//! The themes of a community site, as `packages/shared/src/site/themes.ts`:
//! each has a light and a dark palette, a default mode and where its menu
//! sits. The owner's settings go over the theme, a missing one being the
//! theme's own.
mod fonts;
mod palettes;

use runique::prelude::serde_json::Value;

use palettes::{OLD_THEMES, Theme};

use base::common::writing::format::is_hex_color;
pub use fonts::{FONTS, font_sheet};
pub use palettes::{Palette, THEMES};

pub const BACKGROUNDS: [&str; 2] = ["plain", "banner"];

pub const MODES: [&str; 3] = ["auto", "light", "dark"];

/// A theme with the owner's settings over it.
pub struct Resolved {
    pub theme: &'static Theme,
    pub mode: &'static str,
    pub accent: String,
    pub font: &'static str,
    pub heading_font: &'static str,
    pub radius: u8,
    /// `plain` or `banner`.
    pub background: &'static str,
    /// The text put on the accent, picked for the contrast.
    pub on_accent: &'static str,
}

impl Resolved {
    /// The palette shown before the visitor picks one: the light one when the
    /// mode follows the device.
    pub fn first_palette(&self) -> &'static Palette {
        if self.mode == "dark" {
            &self.theme.dark
        } else {
            &self.theme.light
        }
    }
}

/// `key`, which may be an old name, with `settings` over it; the first theme
/// for an unknown key. A setting that is not valid is left out.
pub fn resolve(key: &str, settings: &Value) -> Resolved {
    let old = OLD_THEMES.iter().find(|(old, ..)| *old == key);
    let known = old.map_or(key, |(_, now, _)| now);
    let theme = THEMES
        .iter()
        .find(|theme| theme.key == known)
        .unwrap_or(&THEMES[0]);
    let among = |name: &str, allowed: &[&'static str]| {
        let asked = settings.get(name)?.as_str()?;
        allowed.iter().copied().find(|each| *each == asked)
    };
    let accent = settings
        .get("accent")
        .and_then(Value::as_str)
        .filter(|accent| is_hex_color(accent))
        .map_or_else(|| theme.accent.to_string(), str::to_lowercase);
    let radius = settings
        .get("radius")
        .and_then(Value::as_f64)
        .filter(|radius| radius.is_finite())
        .map_or(theme.radius, |radius| radius.round().clamp(0.0, 24.0) as u8);
    Resolved {
        theme,
        mode: among("mode", &MODES)
            .or(old.map(|(.., mode)| *mode))
            .unwrap_or(theme.mode),
        on_accent: readable_on(&accent),
        accent,
        font: among("font", &FONTS).unwrap_or(theme.font),
        heading_font: among("headingFont", &FONTS).unwrap_or(theme.heading_font),
        radius,
        background: among("background", &BACKGROUNDS).unwrap_or(BACKGROUNDS[0]),
    }
}

/// Black or white, whichever stands out most on `color` (WCAG luminance).
fn readable_on(color: &str) -> &'static str {
    let channel = |at: usize| {
        let value = color
            .get(at..at + 2)
            .and_then(|pair| u8::from_str_radix(pair, 16).ok())
            .unwrap_or(0);
        let share = f64::from(value) / 255.0;
        if share <= 0.03928 {
            share / 12.92
        } else {
            ((share + 0.055) / 1.055).powf(2.4)
        }
    };
    let luminance = if is_hex_color(color) {
        0.2126 * channel(1) + 0.7152 * channel(3) + 0.0722 * channel(5)
    } else {
        0.0
    };
    let on_white = 1.05 / (luminance + 0.05);
    let on_black = (luminance + 0.05) / 0.05;
    if on_black >= on_white {
        "#0b0b0f"
    } else {
        "#ffffff"
    }
}
