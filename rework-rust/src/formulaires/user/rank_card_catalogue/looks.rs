//! The backgrounds, the frames, the patterns, the bars, the fonts and the emojis.
use super::{Background, Decor, Font, Label};

pub const BACKGROUNDS: &[Background] = &[
    Background {
        id: "default",
        label: Label {
            fr: "Kotbo",
            en: "Kotbo",
        },
        gradient: &[(0.0, "#0a0d13"), (0.5, "#0f1219"), (1.0, "#0a0d13")],
        accent_bar: &[(0.0, "#5865f2"), (0.5, "#7b68ee"), (1.0, "#57f287")],
        unlocked_by: None,
    },
    Background {
        id: "midnight",
        label: Label {
            fr: "Minuit",
            en: "Midnight",
        },
        gradient: &[(0.0, "#05070f"), (1.0, "#101a33")],
        accent_bar: &[(0.0, "#1d4ed8"), (1.0, "#60a5fa")],
        unlocked_by: None,
    },
    Background {
        id: "sunset",
        label: Label {
            fr: "Coucher de soleil",
            en: "Sunset",
        },
        gradient: &[(0.0, "#1b0b12"), (1.0, "#3a1220")],
        accent_bar: &[(0.0, "#f97316"), (1.0, "#ec4899")],
        unlocked_by: None,
    },
    Background {
        id: "forest",
        label: Label {
            fr: "Forêt",
            en: "Forest",
        },
        gradient: &[(0.0, "#06120c"), (1.0, "#0d2418")],
        accent_bar: &[(0.0, "#16a34a"), (1.0, "#a3e635")],
        unlocked_by: None,
    },
    Background {
        id: "crimson",
        label: Label {
            fr: "Cramoisi",
            en: "Crimson",
        },
        gradient: &[(0.0, "#140506"), (1.0, "#2e0a10")],
        accent_bar: &[(0.0, "#b91c1c"), (1.0, "#f87171")],
        unlocked_by: None,
    },
    Background {
        id: "aurora",
        label: Label {
            fr: "Aurore",
            en: "Aurora",
        },
        gradient: &[(0.0, "#050b14"), (0.5, "#0a1a24"), (1.0, "#0b1020")],
        accent_bar: &[(0.0, "#2dd4bf"), (1.0, "#a78bfa")],
        unlocked_by: None,
    },
    Background {
        id: "gold",
        label: Label {
            fr: "Or",
            en: "Gold",
        },
        gradient: &[(0.0, "#12100a"), (1.0, "#241d0c")],
        accent_bar: &[(0.0, "#b45309"), (1.0, "#fde047")],
        unlocked_by: None,
    },
    Background {
        id: "mono",
        label: Label {
            fr: "Monochrome",
            en: "Monochrome",
        },
        gradient: &[(0.0, "#0b0b0c"), (1.0, "#1a1a1d")],
        accent_bar: &[(0.0, "#52525b"), (1.0, "#e4e4e7")],
        unlocked_by: None,
    },
    Background {
        id: "ocean",
        label: Label {
            fr: "Océan",
            en: "Ocean",
        },
        gradient: &[(0.0, "#04121a"), (1.0, "#07293a")],
        accent_bar: &[(0.0, "#0284c7"), (1.0, "#22d3ee")],
        unlocked_by: None,
    },
    Background {
        id: "candy",
        label: Label {
            fr: "Bonbon",
            en: "Candy",
        },
        gradient: &[(0.0, "#160b1f"), (1.0, "#2a0f33")],
        accent_bar: &[(0.0, "#d946ef"), (1.0, "#38bdf8")],
        unlocked_by: None,
    },
    Background {
        id: "prism",
        label: Label {
            fr: "Prisme",
            en: "Prism",
        },
        gradient: &[(0.0, "#0b0a18"), (0.5, "#120d22"), (1.0, "#08121c")],
        accent_bar: &[
            (0.0, "#f472b6"),
            (0.35, "#facc15"),
            (0.7, "#34d399"),
            (1.0, "#22d3ee"),
        ],
        unlocked_by: Some("supporter_1"),
    },
    Background {
        id: "royal",
        label: Label {
            fr: "Royal",
            en: "Royal",
        },
        gradient: &[(0.0, "#12071f"), (1.0, "#2a1140")],
        accent_bar: &[(0.0, "#a855f7"), (1.0, "#fbbf24")],
        unlocked_by: Some("supporter_12"),
    },
    Background {
        id: "staff",
        label: Label {
            fr: "Kotbo Staff",
            en: "Kotbo Staff",
        },
        gradient: &[(0.0, "#070913"), (0.6, "#0e1230"), (1.0, "#15112a")],
        accent_bar: &[(0.0, "#facc15"), (0.5, "#5865f2"), (1.0, "#facc15")],
        unlocked_by: Some("kotbo_staff"),
    },
    Background {
        id: "summit",
        label: Label {
            fr: "Sommet",
            en: "Summit",
        },
        gradient: &[(0.0, "#08131c"), (1.0, "#16283a")],
        accent_bar: &[(0.0, "#7dd3fc"), (1.0, "#f8fafc")],
        unlocked_by: Some("level_100"),
    },
    Background {
        id: "champion",
        label: Label {
            fr: "Champion",
            en: "Champion",
        },
        gradient: &[(0.0, "#170a04"), (1.0, "#2e1606")],
        accent_bar: &[(0.0, "#ef4444"), (0.5, "#f59e0b"), (1.0, "#fde68a")],
        unlocked_by: Some("first_place"),
    },
    Background {
        id: "laboratory",
        label: Label {
            fr: "Laboratoire",
            en: "Laboratory",
        },
        gradient: &[(0.0, "#04120f"), (1.0, "#0b2320")],
        accent_bar: &[(0.0, "#a3e635"), (1.0, "#2dd4bf")],
        unlocked_by: Some("tester"),
    },
];

pub const FRAMES: &[Decor] = &[
    Decor {
        id: "classic",
        label: Label {
            fr: "Classique",
            en: "Classic",
        },
        unlocked_by: None,
    },
    Decor {
        id: "double",
        label: Label {
            fr: "Double anneau",
            en: "Double ring",
        },
        unlocked_by: None,
    },
    Decor {
        id: "dashed",
        label: Label {
            fr: "Segments",
            en: "Segments",
        },
        unlocked_by: None,
    },
    Decor {
        id: "glow",
        label: Label {
            fr: "Halo",
            en: "Glow",
        },
        unlocked_by: None,
    },
    Decor {
        id: "laurel",
        label: Label {
            fr: "Lauriers",
            en: "Laurels",
        },
        unlocked_by: Some("level_50"),
    },
    Decor {
        id: "prism",
        label: Label {
            fr: "Prisme",
            en: "Prism",
        },
        unlocked_by: Some("supporter_6"),
    },
    Decor {
        id: "crown",
        label: Label {
            fr: "Couronne",
            en: "Crown",
        },
        unlocked_by: Some("kotbo_staff"),
    },
    Decor {
        id: "radar",
        label: Label {
            fr: "Radar",
            en: "Radar",
        },
        unlocked_by: Some("bug_hunter"),
    },
];

pub const PATTERNS: &[Decor] = &[
    Decor {
        id: "none",
        label: Label {
            fr: "Aucun",
            en: "None",
        },
        unlocked_by: None,
    },
    Decor {
        id: "grid",
        label: Label {
            fr: "Grille",
            en: "Grid",
        },
        unlocked_by: None,
    },
    Decor {
        id: "dots",
        label: Label {
            fr: "Points",
            en: "Dots",
        },
        unlocked_by: None,
    },
    Decor {
        id: "diagonal",
        label: Label {
            fr: "Diagonales",
            en: "Diagonals",
        },
        unlocked_by: None,
    },
    Decor {
        id: "hexagons",
        label: Label {
            fr: "Hexagones",
            en: "Hexagons",
        },
        unlocked_by: None,
    },
    Decor {
        id: "stars",
        label: Label {
            fr: "Constellation",
            en: "Constellation",
        },
        unlocked_by: Some("starboard_10"),
    },
    Decor {
        id: "circuit",
        label: Label {
            fr: "Circuit",
            en: "Circuit",
        },
        unlocked_by: Some("contributor"),
    },
];

pub const BAR_STYLES: &[Decor] = &[
    Decor {
        id: "solid",
        label: Label {
            fr: "Pleine",
            en: "Solid",
        },
        unlocked_by: None,
    },
    Decor {
        id: "segmented",
        label: Label {
            fr: "Segmentée",
            en: "Segmented",
        },
        unlocked_by: None,
    },
    Decor {
        id: "striped",
        label: Label {
            fr: "Rayée",
            en: "Striped",
        },
        unlocked_by: None,
    },
];

/// Each has its sample written in its own face, by `profile.css`.
pub const FONTS: &[Font] = &[
    Font {
        id: "default",
        label: Label {
            fr: "Par défaut",
            en: "Default",
        },
    },
    Font {
        id: "lato",
        label: Label {
            fr: "Lato",
            en: "Lato",
        },
    },
    Font {
        id: "poppins",
        label: Label {
            fr: "Poppins",
            en: "Poppins",
        },
    },
    Font {
        id: "barlow",
        label: Label {
            fr: "Barlow",
            en: "Barlow",
        },
    },
    Font {
        id: "kanit",
        label: Label {
            fr: "Kanit",
            en: "Kanit",
        },
    },
    Font {
        id: "ptserif",
        label: Label {
            fr: "PT Serif",
            en: "PT Serif",
        },
    },
    Font {
        id: "arvo",
        label: Label {
            fr: "Arvo",
            en: "Arvo",
        },
    },
    Font {
        id: "spacemono",
        label: Label {
            fr: "Space Mono",
            en: "Space Mono",
        },
    },
];

/// An emoji and the name of its picture in `/rank-emojis`.
pub const EMOJIS: &[(&str, &str)] = &[
    ("🔥", "1f525"),
    ("⭐", "2b50"),
    ("⚡", "26a1"),
    ("✨", "2728"),
    ("💎", "1f48e"),
    ("👑", "1f451"),
    ("🏆", "1f3c6"),
    ("🚀", "1f680"),
    ("🎯", "1f3af"),
    ("🎮", "1f3ae"),
    ("🎧", "1f3a7"),
    ("🌙", "1f319"),
    ("🪐", "1fa90"),
    ("🌊", "1f30a"),
    ("🍀", "1f340"),
    ("🌸", "1f338"),
    ("🐺", "1f43a"),
    ("🦊", "1f98a"),
    ("🧊", "1f9ca"),
    ("💀", "1f480"),
];
