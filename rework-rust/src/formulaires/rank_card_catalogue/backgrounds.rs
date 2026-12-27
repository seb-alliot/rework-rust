//! The backgrounds.
use super::{Background, Label};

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
