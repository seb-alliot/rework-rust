//! The frames, the patterns, the bars, the fonts and the emojis.
use super::{Decor, Font, Label};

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
