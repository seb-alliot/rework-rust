//! The themes of a community site, as `packages/shared/src/site/themes.ts`:
//! each has a light and a dark palette, a default mode and where its menu
//! sits. The owner's settings go over the theme, a missing one being the
//! theme's own.
use runique::prelude::Serialize;
use runique::prelude::serde_json::Value;

#[derive(Serialize, Clone, Copy)]
pub struct Palette {
    pub background: &'static str,
    pub surface: &'static str,
    pub surface_strong: &'static str,
    pub text: &'static str,
    pub muted: &'static str,
    pub border: &'static str,
    /// The navigation bar.
    pub header: &'static str,
    pub header_text: &'static str,
    pub footer: &'static str,
    pub footer_text: &'static str,
}

#[derive(Serialize)]
pub struct Theme {
    pub key: &'static str,
    /// `top` or `side`.
    pub nav_layout: &'static str,
    /// `auto`, `light` or `dark`.
    pub mode: &'static str,
    pub accent: &'static str,
    pub font: &'static str,
    pub heading_font: &'static str,
    pub radius: u8,
    pub light: Palette,
    pub dark: Palette,
}

pub const FONTS: [&str; 20] = [
    "Open Sans",
    "Montserrat",
    "Rubik",
    "Lato",
    "Roboto",
    "Barlow",
    "Inter",
    "Nunito",
    "Poppins",
    "Merriweather",
    "Source Serif 4",
    "Fraunces",
    "Cinzel",
    "JetBrains Mono",
    "Press Start 2P",
    // Fonts of the first themes, kept for the settings already saved.
    "Space Grotesk",
    "Outfit",
    "Manrope",
    "DM Sans",
    "Orbitron",
];

pub const BACKGROUNDS: [&str; 2] = ["plain", "banner"];
pub const MODES: [&str; 3] = ["auto", "light", "dark"];

const NEUTRAL_LIGHT: Palette = Palette {
    background: "#f3f5f8",
    surface: "#ffffff",
    surface_strong: "#eceff3",
    text: "#1c232c",
    muted: "#5e6875",
    border: "#dce1e7",
    header: "#ffffff",
    header_text: "#1c232c",
    footer: "#1c232c",
    footer_text: "#b9c0ca",
};

const NEUTRAL_DARK: Palette = Palette {
    background: "#13171d",
    surface: "#1a1f27",
    surface_strong: "#232a33",
    text: "#e6e9ee",
    muted: "#98a1ad",
    border: "#2b333d",
    header: "#0f1318",
    header_text: "#e6e9ee",
    footer: "#0c0f13",
    footer_text: "#8e97a3",
};

pub const THEMES: [Theme; 8] = [
    // The base theme: light or dark as the visitor's device, blue accent.
    Theme {
        key: "azur",
        nav_layout: "top",
        mode: "auto",
        accent: "#2f7de1",
        font: "Open Sans",
        heading_font: "Montserrat",
        radius: 8,
        light: NEUTRAL_LIGHT,
        dark: NEUTRAL_DARK,
    },
    // Anthracite and orange, square.
    Theme {
        key: "carbone",
        nav_layout: "top",
        mode: "dark",
        accent: "#f97316",
        font: "Rubik",
        heading_font: "Rubik",
        radius: 4,
        light: Palette {
            background: "#f2f2f2",
            surface_strong: "#e9e9e9",
            text: "#1d1d1d",
            muted: "#606060",
            border: "#dadada",
            header_text: "#1d1d1d",
            footer: "#1d1d1d",
            ..NEUTRAL_LIGHT
        },
        dark: Palette {
            background: "#141414",
            surface: "#1c1c1c",
            surface_strong: "#262626",
            text: "#ececec",
            muted: "#9b9b9b",
            border: "#2e2e2e",
            header: "#0f0f0f",
            header_text: "#ececec",
            footer: "#0b0b0b",
            footer_text: "#8a8a8a",
        },
    },
    // Bluish night, turquoise accent.
    Theme {
        key: "aurore",
        nav_layout: "top",
        mode: "dark",
        accent: "#14b8a6",
        font: "Lato",
        heading_font: "Montserrat",
        radius: 10,
        light: Palette {
            background: "#f1f6f7",
            surface_strong: "#e6eff1",
            border: "#d6e3e6",
            ..NEUTRAL_LIGHT
        },
        dark: Palette {
            background: "#0d141d",
            surface: "#131c27",
            surface_strong: "#1b2633",
            text: "#e3ecf2",
            muted: "#8fa2b3",
            border: "#223040",
            header: "#0a1118",
            header_text: "#e3ecf2",
            footer: "#080d13",
            footer_text: "#7f93a4",
        },
    },
    // Competition: bright red, sharp corners.
    Theme {
        key: "braise",
        nav_layout: "top",
        mode: "dark",
        accent: "#e5383b",
        font: "Roboto",
        heading_font: "Barlow",
        radius: 4,
        light: Palette {
            background: "#f5f3f3",
            surface_strong: "#efeaea",
            border: "#e2dada",
            ..NEUTRAL_LIGHT
        },
        dark: Palette {
            background: "#121012",
            surface: "#1b181b",
            surface_strong: "#252125",
            text: "#efe9ea",
            muted: "#a39a9c",
            border: "#2f292c",
            header: "#0d0b0d",
            header_text: "#efe9ea",
            footer: "#0a090a",
            footer_text: "#928a8c",
        },
    },
    // Survival and adventure: green, light by default.
    Theme {
        key: "foret",
        nav_layout: "top",
        mode: "light",
        accent: "#2f9e44",
        font: "Lato",
        heading_font: "Rubik",
        radius: 8,
        light: Palette {
            background: "#f3f6f2",
            surface_strong: "#e8eee6",
            text: "#1d261c",
            muted: "#5c6a59",
            border: "#d8e1d5",
            header_text: "#1d261c",
            footer: "#1d261c",
            footer_text: "#b7c2b4",
            ..NEUTRAL_LIGHT
        },
        dark: Palette {
            background: "#111611",
            surface: "#181f18",
            surface_strong: "#212a20",
            text: "#e5ece3",
            muted: "#94a291",
            border: "#283226",
            header: "#0d120d",
            header_text: "#e5ece3",
            footer: "#0a0e0a",
            footer_text: "#8a9787",
        },
    },
    // Medieval role play: gold and parchment.
    Theme {
        key: "royaume",
        nav_layout: "top",
        mode: "dark",
        accent: "#c9973f",
        font: "Merriweather",
        heading_font: "Cinzel",
        radius: 4,
        light: Palette {
            background: "#f6f1e7",
            surface: "#fffdf8",
            surface_strong: "#efe6d6",
            text: "#2a2218",
            muted: "#6e6150",
            border: "#e1d5c0",
            header: "#2a2218",
            header_text: "#f3ead9",
            footer: "#2a2218",
            footer_text: "#cbbda5",
        },
        dark: Palette {
            background: "#15120e",
            surface: "#1e1a14",
            surface_strong: "#28221a",
            text: "#eee4d2",
            muted: "#ad9f88",
            border: "#382f24",
            header: "#100d0a",
            header_text: "#eee4d2",
            footer: "#0d0b08",
            footer_text: "#9c8e78",
        },
    },
    // Journal and studies: paper, serif type.
    Theme {
        key: "papier",
        nav_layout: "top",
        mode: "light",
        accent: "#b4530a",
        font: "Source Serif 4",
        heading_font: "Fraunces",
        radius: 4,
        light: Palette {
            background: "#fbf8f3",
            surface: "#ffffff",
            surface_strong: "#f3eee5",
            text: "#1d1a16",
            muted: "#6b6257",
            border: "#e8e0d3",
            header: "#fbf8f3",
            header_text: "#1d1a16",
            footer: "#f3eee5",
            footer_text: "#6b6257",
        },
        dark: Palette {
            background: "#17150f",
            surface: "#1f1c15",
            surface_strong: "#29251c",
            text: "#ece5d8",
            muted: "#a89d8b",
            border: "#363024",
            header: "#17150f",
            header_text: "#ece5d8",
            footer: "#120f0b",
            footer_text: "#988d7b",
        },
    },
    // Documentation: side menu, made for a large wiki.
    Theme {
        key: "documentation",
        nav_layout: "side",
        mode: "auto",
        accent: "#2563eb",
        font: "Inter",
        heading_font: "Inter",
        radius: 6,
        light: Palette {
            background: "#ffffff",
            surface: "#f8f9fb",
            surface_strong: "#eff1f5",
            border: "#e5e7ec",
            footer: "#f8f9fb",
            footer_text: "#5e6875",
            ..NEUTRAL_LIGHT
        },
        dark: Palette {
            background: "#0f1217",
            surface: "#151a21",
            surface_strong: "#1c232c",
            header: "#0f1217",
            footer: "#0f1217",
            ..NEUTRAL_DARK
        },
    },
];

/// The themes of the first version: the nearest of today's, and its mode.
const OLD_THEMES: [(&str, &str, &str); 5] = [
    ("verre", "azur", "auto"),
    ("clair", "azur", "light"),
    ("neon", "aurore", "dark"),
    ("nuit", "documentation", "dark"),
    ("arcade", "braise", "dark"),
];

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

/// `#rrggbb`.
fn is_hex_color(color: &str) -> bool {
    color.len() == 7
        && color.starts_with('#')
        && color[1..].bytes().all(|byte| byte.is_ascii_hexdigit())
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

/// The Google Fonts sheet holding both fonts of a theme.
pub fn font_sheet(font: &str, heading_font: &str) -> String {
    let mut families = vec![font];
    if heading_font != font {
        families.push(heading_font);
    }
    let asked: Vec<String> = families
        .iter()
        .map(|family| {
            let name = family.replace(' ', "+");
            // Google Fonts refuses the whole request for a weight a font lacks.
            match *family {
                "Press Start 2P" => format!("family={name}"),
                "Lato" | "Merriweather" => format!("family={name}:wght@400;700"),
                _ => format!("family={name}:wght@400;500;600;700"),
            }
        })
        .collect();
    format!(
        "https://fonts.googleapis.com/css2?{}&display=swap",
        asked.join("&")
    )
}
