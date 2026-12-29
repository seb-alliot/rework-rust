//! What Kotbo can set at once to take the place of another bot.

/// Settings of levels close to those of another bot. The names are keys of texts.
pub struct LevelingProfile {
    pub key: &'static str,
    pub label: &'static str,
    /// What the profile rests on: a public formula, or Kotbo's usual settings.
    pub source: &'static str,
    pub xp_min: i32,
    pub xp_max: i32,
    pub cooldown_seconds: i32,
    pub vocal_xp_per_min: i32,
    pub curve_base_xp: i32,
    pub curve_linear_xp: i32,
    pub curve_exponent: f64,
}

/// MEE6 asks `5n² + 50n + 100` for the level `n`. Kotbo's curve has another shape: this
/// one stays within 6 % of it over the first fifty levels.
pub static AS_MEE6: LevelingProfile = LevelingProfile {
    key: "mee6",
    label: "api.migration_leveling_mee6",
    source: "api.migration_leveling_mee6_source",
    xp_min: 15,
    xp_max: 25,
    cooldown_seconds: 60,
    vocal_xp_per_min: 0,
    curve_base_xp: 10,
    curve_linear_xp: 200,
    curve_exponent: 2.6,
};

/// For the bots whose curve isn't public.
pub static USUAL_LEVELS: LevelingProfile = LevelingProfile {
    key: "standard",
    label: "api.migration_leveling_standard",
    source: "api.migration_leveling_standard_source",
    xp_min: 15,
    xp_max: 25,
    cooldown_seconds: 60,
    vocal_xp_per_min: 5,
    curve_base_xp: 100,
    curve_linear_xp: 200,
    curve_exponent: 2.0,
};

/// The three subjects met everywhere: the panel of another bot only shows its buttons.
pub struct TicketProfile {
    pub key: &'static str,
    pub label: &'static str,
    pub source: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    pub button: &'static str,
    pub subjects: [Subject; 3],
}

pub struct Subject {
    pub id: &'static str,
    pub label: &'static str,
    pub description: &'static str,
    pub emoji: &'static str,
}

pub static SUPPORT: TicketProfile = TicketProfile {
    key: "support",
    label: "api.migration_tickets_support",
    source: "api.migration_tickets_support_source",
    title: "api.migration_tickets_title",
    description: "api.migration_tickets_desc",
    button: "api.migration_open_ticket",
    subjects: [
        Subject {
            id: "support",
            label: "api.migration_subject_support",
            description: "api.migration_subject_support_desc",
            emoji: "🛠️",
        },
        Subject {
            id: "signalement",
            label: "api.migration_subject_report",
            description: "api.migration_subject_report_desc",
            emoji: "🚨",
        },
        Subject {
            id: "partenariat",
            label: "api.migration_subject_partner",
            description: "api.migration_subject_partner_desc",
            emoji: "🤝",
        },
    ],
};
