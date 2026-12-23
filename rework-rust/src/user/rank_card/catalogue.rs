//! The catalogue of the rank card, as `packages/shared/src/rankCard` holds it:
//! what the bot draws from the same names. The profile's page shows it, and
//! the routes of the card keep a member to what it holds.

/// A name in the two languages of the dashboard.
pub struct Label {
    pub fr: &'static str,
    pub en: &'static str,
}

pub struct Achievement {
    pub id: &'static str,
    pub label: Label,
    pub description: Label,
    /// As the card writes it under the member's name.
    pub title: Label,
    pub tier: &'static str,
    /// The path of its badge, drawn in the colors of its tier.
    pub icon: &'static str,
    /// Its picture in `/rank-badges`, instead of the path.
    pub image: Option<&'static str>,
    /// What it counts; `manual` for those the Kotbo team gives.
    pub metric: &'static str,
    pub threshold: f64,
    /// Held only while its measure says so, and never written down.
    pub revocable: bool,
}

pub struct Background {
    pub id: &'static str,
    pub label: Label,
    pub gradient: &'static [(f64, &'static str)],
    pub accent_bar: &'static [(f64, &'static str)],
    /// The achievement that opens it.
    pub unlocked_by: Option<&'static str>,
}

/// A frame, a pattern or a style of the progress bar.
pub struct Decor {
    pub id: &'static str,
    pub label: Label,
    pub unlocked_by: Option<&'static str>,
}

pub struct Font {
    pub id: &'static str,
    pub label: Label,
}

pub const MAX_BADGES: usize = 3;
pub const MAX_EMOJIS: usize = 3;
pub const MANUAL: &str = "manual";

pub const USUAL_BACKGROUND: &str = "default";
pub const USUAL_FONT: &str = "default";
pub const USUAL_FRAME: &str = "classic";
pub const USUAL_PATTERN: &str = "none";
pub const USUAL_BAR_STYLE: &str = "solid";

/// The colors of a badge, from its top left to its bottom right.
pub const TIERS: &[(&str, &[&str])] = &[
    ("bronze", &["#f0b27a", "#a0522d"]),
    ("silver", &["#f1f5f9", "#94a3b8"]),
    ("gold", &["#fde68a", "#d97706"]),
    ("legendary", &["#c4b5fd", "#f472b6", "#22d3ee"]),
    ("kotbo", &["#67e8f9", "#22d3ee", "#0369a1"]),
];

const KOTBO: &str = "M6 0L18 0A6 6 0 0 1 24 6L24 18A6 6 0 0 1 18 24L6 24A6 6 0 0 1 0 18L0 6A6 6 0 0 1 6 0ZM7.8 6A1.05 1.05 0 0 1 8.85 7.05L8.85 16.95A1.05 1.05 0 0 1 7.8 18A1.05 1.05 0 0 1 6.75 16.95L6.75 7.05A1.05 1.05 0 0 1 7.8 6ZM8.85 9.75C11.25 9.75 15 7.5 15 7.5C15 7.5 15.75 9 13.5 11.25C12 12.75 8.85 13.5 8.85 13.5ZM8.85 14.25C11.25 14.25 15.75 16.5 15.75 16.5C15.75 16.5 15 18.75 12.75 18C11.25 17.25 8.85 15.75 8.85 15.75ZM16.2 12A1.05 1.05 0 1 0 18.3 12A1.05 1.05 0 1 0 16.2 12Z";
const GEM: &str = "M6 3h12l4 6-10 12L2 9l4-6z";
const GIFT: &str = "M3 8h8v4H3zM13 8h8v4h-8zM4 13h7v8H4zM13 13h7v8h-7zM12 7.5C10 3 6 4 7.5 6.5 8.3 7.8 10.5 8 12 8c1.5 0 3.7-.2 4.5-1.5C18 4 14 3 12 7.5z";
const REFERRAL: &str =
    "M9 3a4 4 0 1 0 0 8a4 4 0 1 0 0-8zM1 21a8 8 0 0 1 16 0zM19 7h2v3h3v2h-3v3h-2v-3h-3v-2h3z";
const BOLT: &str = "M13 2L4 14h7l-1 8 9-12h-7l1-8z";
const SHIELD: &str = "M12 2l8 3v6c0 5.5-3.4 9.7-8 11-4.6-1.3-8-5.5-8-11V5l8-3z";
const PEAK: &str = "M2 20L9 7l4 6 3-4 6 11H2z";
const TROPHY: &str = "M7 3h10v6a5 5 0 0 1-10 0V3zM17 4h4v3c0 2.4-1.8 4.3-4.2 4.5l.2-2c1.3-.3 2-1.2 2-2.5V6h-2zM7 4H3v3c0 2.4 1.8 4.3 4.2 4.5l-.2-2C5.7 9.2 5 8.3 5 7V6h2zM11 14h2v4h-2zM7 19h10v3H7z";
const HEART: &str = "M12 21l-1.5-1.4C5.4 15 2 11.9 2 8.1 2 5 4.4 2.6 7.5 2.6c1.7 0 3.4.8 4.5 2.1 1.1-1.3 2.8-2.1 4.5-2.1C19.6 2.6 22 5 22 8.1c0 3.8-3.4 6.9-8.5 11.5L12 21z";
const STAR: &str = "M12 2.5l2.53 6.52 6.98.39-5.42 4.42 1.79 6.76L12 16.8l-5.88 3.79 1.79-6.76-5.42-4.42 6.98-.39L12 2.5z";
const TARGET: &str = "M12 2a10 10 0 1 0 0 20 10 10 0 1 0 0-20zm0 3a7 7 0 1 1 0 14 7 7 0 1 1 0-14zm0 3a4 4 0 1 0 0 8 4 4 0 1 0 0-8z";
const BUG: &str = "M12 8a5 6 0 1 0 0 12a5 6 0 1 0 0-12zM11.4 9.5h1.2v9h-1.2zM12 3a2.5 2.5 0 1 0 0 5a2.5 2.5 0 1 0 0-5zM2.5 10h4.8v1.4H2.5zM16.7 10h4.8v1.4h-4.8zM2 13.3h4.5v1.4H2zM17.5 13.3H22v1.4h-4.5zM2.5 17h4.8v1.4H2.5zM16.7 17h4.8v1.4h-4.8z";
const CODE: &str = "M7 6.2L1.4 12 7 17.8 8.4 16.4 4.2 12 8.4 7.6zM17 6.2L15.6 7.6 19.8 12 15.6 16.4 17 17.8 22.6 12zM13.1 4.5l1.8.5-4 14.5-1.8-.5z";
const FLASK: &str =
    "M9 2h6v1.6h-1v5.2l5.6 9.6A2.4 2.4 0 0 1 17.5 22h-11a2.4 2.4 0 0 1-2.1-3.6L10 8.8V3.6H9z";

pub const ACHIEVEMENTS: &[Achievement] = &[
    Achievement {
        id: "kotbo_staff",
        label: Label {
            fr: "Staff Kotbo",
            en: "Kotbo Staff",
        },
        description: Label {
            fr: "Faire partie de l'équipe d'administration de Kotbo.",
            en: "Be part of the Kotbo administration team.",
        },
        title: Label {
            fr: "Staff Kotbo",
            en: "Kotbo Staff",
        },
        tier: "kotbo",
        icon: KOTBO,
        image: Some("kotbo"),
        metric: "staff",
        threshold: 1.0,
        revocable: true,
    },
    Achievement {
        id: "supporter_1",
        label: Label {
            fr: "Soutien",
            en: "Supporter",
        },
        description: Label {
            fr: "Payer un abonnement Kotbo depuis 1 mois.",
            en: "Pay for a Kotbo subscription for 1 month.",
        },
        title: Label {
            fr: "Soutien",
            en: "Supporter",
        },
        tier: "bronze",
        icon: GEM,
        image: None,
        metric: "supporterMonths",
        threshold: 1.0,
        revocable: false,
    },
    Achievement {
        id: "supporter_6",
        label: Label {
            fr: "Mécène",
            en: "Patron",
        },
        description: Label {
            fr: "Payer un abonnement Kotbo depuis 6 mois.",
            en: "Pay for a Kotbo subscription for 6 months.",
        },
        title: Label {
            fr: "Mécène",
            en: "Patron",
        },
        tier: "silver",
        icon: GEM,
        image: None,
        metric: "supporterMonths",
        threshold: 6.0,
        revocable: false,
    },
    Achievement {
        id: "supporter_12",
        label: Label {
            fr: "Grand mécène",
            en: "Grand patron",
        },
        description: Label {
            fr: "Payer un abonnement Kotbo depuis 12 mois.",
            en: "Pay for a Kotbo subscription for 12 months.",
        },
        title: Label {
            fr: "Grand mécène",
            en: "Grand patron",
        },
        tier: "gold",
        icon: GEM,
        image: None,
        metric: "supporterMonths",
        threshold: 12.0,
        revocable: false,
    },
    Achievement {
        id: "gift_giver",
        label: Label {
            fr: "Bienfaiteur",
            en: "Benefactor",
        },
        description: Label {
            fr: "Offrir Kotbo à un serveur.",
            en: "Gift Kotbo to a server.",
        },
        title: Label {
            fr: "Bienfaiteur",
            en: "Benefactor",
        },
        tier: "gold",
        icon: GIFT,
        image: None,
        metric: "giftsOffered",
        threshold: 1.0,
        revocable: false,
    },
    Achievement {
        id: "referrer",
        label: Label {
            fr: "Parrain",
            en: "Referrer",
        },
        description: Label {
            fr: "Parrainer un serveur qui a payé son abonnement Kotbo.",
            en: "Refer a server that paid for its Kotbo subscription.",
        },
        title: Label {
            fr: "Parrain",
            en: "Referrer",
        },
        tier: "silver",
        icon: REFERRAL,
        image: None,
        metric: "referrals",
        threshold: 1.0,
        revocable: false,
    },
    Achievement {
        id: "level_25",
        label: Label {
            fr: "Habitué",
            en: "Regular",
        },
        description: Label {
            fr: "Atteindre le niveau 25 sur un serveur.",
            en: "Reach level 25 on a server.",
        },
        title: Label {
            fr: "Habitué",
            en: "Regular",
        },
        tier: "bronze",
        icon: BOLT,
        image: None,
        metric: "maxLevel",
        threshold: 25.0,
        revocable: false,
    },
    Achievement {
        id: "level_50",
        label: Label {
            fr: "Vétéran",
            en: "Veteran",
        },
        description: Label {
            fr: "Atteindre le niveau 50 sur un serveur.",
            en: "Reach level 50 on a server.",
        },
        title: Label {
            fr: "Vétéran",
            en: "Veteran",
        },
        tier: "silver",
        icon: SHIELD,
        image: None,
        metric: "maxLevel",
        threshold: 50.0,
        revocable: false,
    },
    Achievement {
        id: "level_100",
        label: Label {
            fr: "Légende",
            en: "Legend",
        },
        description: Label {
            fr: "Atteindre le niveau 100 sur un serveur.",
            en: "Reach level 100 on a server.",
        },
        title: Label {
            fr: "Légende",
            en: "Legend",
        },
        tier: "gold",
        icon: PEAK,
        image: None,
        metric: "maxLevel",
        threshold: 100.0,
        revocable: false,
    },
    Achievement {
        id: "first_place",
        label: Label {
            fr: "Numéro un",
            en: "Number one",
        },
        description: Label {
            fr: "Être premier du classement d'XP d'un serveur d'au moins 10 membres.",
            en: "Top the XP leaderboard of a server with at least 10 members.",
        },
        title: Label {
            fr: "Numéro un",
            en: "Number one",
        },
        tier: "gold",
        icon: TROPHY,
        image: None,
        metric: "firstPlaces",
        threshold: 1.0,
        revocable: false,
    },
    Achievement {
        id: "reputation_50",
        label: Label {
            fr: "Apprécié",
            en: "Appreciated",
        },
        description: Label {
            fr: "Recevoir 50 points de réputation.",
            en: "Receive 50 reputation points.",
        },
        title: Label {
            fr: "Apprécié",
            en: "Appreciated",
        },
        tier: "silver",
        icon: HEART,
        image: None,
        metric: "reputation",
        threshold: 50.0,
        revocable: false,
    },
    Achievement {
        id: "starboard_10",
        label: Label {
            fr: "Étoile",
            en: "Star",
        },
        description: Label {
            fr: "Voir 10 de ses messages mis en avant sur un starboard.",
            en: "Get 10 of your messages featured on a starboard.",
        },
        title: Label {
            fr: "Étoile",
            en: "Star",
        },
        tier: "silver",
        icon: STAR,
        image: None,
        metric: "starboard",
        threshold: 10.0,
        revocable: false,
    },
    Achievement {
        id: "quests_50",
        label: Label {
            fr: "Aventurier",
            en: "Adventurer",
        },
        description: Label {
            fr: "Terminer 50 quêtes.",
            en: "Complete 50 quests.",
        },
        title: Label {
            fr: "Aventurier",
            en: "Adventurer",
        },
        tier: "bronze",
        icon: TARGET,
        image: None,
        metric: "questsClaimed",
        threshold: 50.0,
        revocable: false,
    },
    Achievement {
        id: "bug_hunter",
        label: Label {
            fr: "Chercheur de bug",
            en: "Bug hunter",
        },
        description: Label {
            fr: "Signaler un bug confirmé par l'équipe Kotbo.",
            en: "Report a bug confirmed by the Kotbo team.",
        },
        title: Label {
            fr: "Chercheur de bug",
            en: "Bug hunter",
        },
        tier: "silver",
        icon: BUG,
        image: None,
        metric: "manual",
        threshold: 1.0,
        revocable: false,
    },
    Achievement {
        id: "tester",
        label: Label {
            fr: "Testeur",
            en: "Tester",
        },
        description: Label {
            fr: "Aider l'équipe Kotbo à tester les nouveautés.",
            en: "Help the Kotbo team test new features.",
        },
        title: Label {
            fr: "Testeur",
            en: "Tester",
        },
        tier: "silver",
        icon: FLASK,
        image: None,
        metric: "manual",
        threshold: 1.0,
        revocable: false,
    },
    Achievement {
        id: "contributor",
        label: Label {
            fr: "Contributeur",
            en: "Contributor",
        },
        description: Label {
            fr: "Contribuer au code de Kotbo.",
            en: "Contribute to Kotbo's code.",
        },
        title: Label {
            fr: "Contributeur",
            en: "Contributor",
        },
        tier: "gold",
        icon: CODE,
        image: None,
        metric: "manual",
        threshold: 1.0,
        revocable: false,
    },
];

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
