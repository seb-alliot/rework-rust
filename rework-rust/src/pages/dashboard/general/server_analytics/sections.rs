//! The categories of Analytics, their views, and what each view follows.

/// What a view follows: every filter, the period alone, or its own window of time.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    Full,
    Period,
    Own,
}

/// Where a category sits in the bar: always seen, seen from a tablet on, or
/// under « Plus ».
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Place {
    Main,
    Wide,
    More,
}

pub struct View {
    pub id: &'static str,
    pub label: &'static str,
    pub scope: Scope,
}

pub struct Section {
    pub id: &'static str,
    pub label: &'static str,
    pub description: &'static str,
    pub place: Place,
    pub views: &'static [View],
}

const fn view(id: &'static str, label: &'static str, scope: Scope) -> View {
    View { id, label, scope }
}

/// In the order of the bar.
pub const SECTIONS: &[Section] = &[
    Section {
        id: "overview",
        label: "an_tab_overview",
        description: "anx_section_overview_desc",
        place: Place::Main,
        views: &[view("overview", "an_tab_overview", Scope::Full)],
    },
    Section {
        id: "activity",
        label: "anx_section_activity",
        description: "anx_section_activity_desc",
        place: Place::Main,
        views: &[
            view("messages", "an_tab_messages", Scope::Full),
            view("voice", "an_tab_voice", Scope::Full),
            view("live", "anx_tab_live", Scope::Own),
            view("compare", "anx_tab_compare", Scope::Period),
            view("heatmap", "an_tab_heatmap", Scope::Period),
            view("pulse", "an_tab_pulse", Scope::Own),
            view("weekly", "an_tab_weekly", Scope::Own),
            view("commands", "an_tab_commands", Scope::Period),
        ],
    },
    Section {
        id: "members",
        label: "an_tab_members",
        description: "anx_section_members_desc",
        place: Place::Main,
        views: &[
            view("members", "an_tab_members", Scope::Period),
            view("engagement", "anx_tab_engagement", Scope::Full),
            view("lifecycle", "anx_tab_lifecycle", Scope::Full),
            view("concentration", "anx_tab_concentration", Scope::Full),
            view("reaction-roles", "anx_tab_reaction_roles", Scope::Period),
            view("interactions", "an_tab_network", Scope::Period),
            view("social", "an_tab_social", Scope::Own),
            view("server-tags", "anx_tab_server_tags", Scope::Period),
            view("boosts", "anx_tab_boosts", Scope::Period),
            view("ghosts", "ghost_tab", Scope::Own),
        ],
    },
    Section {
        id: "growth",
        label: "anx_section_growth",
        description: "anx_section_growth_desc",
        place: Place::Main,
        views: &[
            view("growth", "anx_tab_growth", Scope::Period),
            view("funnel", "anx_tab_funnel", Scope::Full),
            view("cohorts", "an_tab_cohorts", Scope::Own),
            view("churn", "an_tab_churn", Scope::Own),
        ],
    },
    Section {
        id: "channels",
        label: "anx_section_channels",
        description: "anx_section_channels_desc",
        place: Place::Wide,
        views: &[
            view("channels", "anx_tab_channel_tree", Scope::Period),
            view("responses", "anx_tab_responses", Scope::Full),
            view("channel-health", "anx_channels_health_title", Scope::Period),
        ],
    },
    Section {
        id: "content",
        label: "anx_section_content",
        description: "anx_section_content_desc",
        place: Place::Wide,
        views: &[
            view("content", "anx_tab_content_overview", Scope::Full),
            view("emojis", "anx_tab_emojis", Scope::Full),
            view("stickers", "anx_tab_stickers", Scope::Full),
            view("gifs", "anx_tab_gifs", Scope::Full),
            view("sites", "anx_tab_sites", Scope::Full),
            view("formatting", "anx_tab_formatting", Scope::Full),
            view("words", "an_tab_words", Scope::Period),
        ],
    },
    Section {
        id: "moderation",
        label: "an_tab_moderation",
        description: "anx_section_moderation_desc",
        place: Place::More,
        views: &[
            view("moderation", "an_tab_moderation", Scope::Period),
            view("mod-advanced", "an_tab_mod_advanced", Scope::Own),
        ],
    },
    Section {
        id: "staff",
        label: "anx_section_staff",
        description: "anx_section_staff_desc",
        place: Place::More,
        views: &[
            view("staff", "an_tab_staff_directory", Scope::Period),
            view("performance", "an_tab_staff_performance", Scope::Period),
            view("tickets", "anx_tab_tickets", Scope::Period),
        ],
    },
    Section {
        id: "climate",
        label: "anx_section_climate",
        description: "anx_section_climate_desc",
        place: Place::More,
        views: &[view("climate", "anx_tab_climate", Scope::Period)],
    },
    Section {
        id: "website",
        label: "ste_analytics_section",
        description: "ste_analytics_section_desc",
        place: Place::More,
        views: &[view("website", "ste_analytics_tab", Scope::Own)],
    },
    Section {
        id: "automation",
        label: "anx_section_automation",
        description: "anx_section_automation_desc",
        place: Place::More,
        views: &[
            view("alerts", "anx_tab_alerts", Scope::Own),
            view("reports", "anx_tab_reports", Scope::Own),
        ],
    },
];

/// The views the free plan opens: the basic figures over 7 days. The bot
/// keeps the same limits.
pub const FREE_VIEWS: &[&str] = &[
    "overview",
    "messages",
    "voice",
    "heatmap",
    "members",
    "growth",
    "moderation",
    "boosts",
];

/// The most days the free plan reads.
pub const FREE_DAYS: u32 = 7;

/// Old views that left for their own page.
pub const MOVED_TO_PAGE: &[(&str, &str)] = &[("invitations", "/invitations")];

/// The section of `view`, and the view; the overview for an unknown one.
pub fn find(view: &str) -> (&'static Section, &'static View) {
    SECTIONS
        .iter()
        .find_map(|section| {
            section
                .views
                .iter()
                .find(|known| known.id == view)
                .map(|known| (section, known))
        })
        .unwrap_or((&SECTIONS[0], &SECTIONS[0].views[0]))
}
