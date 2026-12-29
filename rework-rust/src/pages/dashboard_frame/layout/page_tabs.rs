//! The tabs of each page, which the search palette leads to: the pages it finds
//! alone don't tell what they hold. As `pageTabs.ts` of the Svelte dashboard, in
//! the order the page shows them; a tab missing here is only missing there. Those
//! the menu already has as a page aren't listed.

pub struct Tab {
    /// After the address of its page.
    pub id: &'static str,
    /// Its text.
    pub name: &'static str,
    pub icon: &'static str,
}

const fn tab(id: &'static str, name: &'static str, icon: &'static str) -> Tab {
    Tab { id, name, icon }
}

const TABS: &[(&str, &[Tab])] = &[
    (
        "/pulse",
        &[
            tab("apercu", "pulse_tab_overview", "layout"),
            tab("sante", "pulse_tab_health", "heart"),
            tab("predictions", "pulse_tab_predictions", "trending-up"),
        ],
    ),
    (
        "/analytics",
        &[
            tab("overview", "an_tab_overview", "grid"),
            tab("messages", "an_tab_messages", "message-circle"),
            tab("voice", "an_tab_voice", "mic"),
            tab("live", "anx_tab_live", "radio"),
            tab("compare", "anx_tab_compare", "git-compare"),
            tab("heatmap", "an_tab_heatmap", "flame"),
            tab("pulse", "an_tab_pulse", "activity"),
            tab("weekly", "an_tab_weekly", "calendar"),
            tab("commands", "an_tab_commands", "code"),
            tab("content", "anx_section_content", "message-circle"),
            tab("emojis", "anx_tab_emojis", "smile"),
            tab("stickers", "anx_tab_stickers", "image"),
            tab("gifs", "anx_tab_gifs", "zap"),
            tab("sites", "anx_tab_sites", "link"),
            tab("formatting", "anx_tab_formatting", "type"),
            tab("words", "an_tab_words", "message-circle"),
            tab("channels", "anx_section_channels", "messages-square"),
            tab("responses", "anx_tab_responses", "clock"),
            tab("channel-health", "anx_channels_health_title", "heart"),
            tab("members", "an_tab_members", "users"),
            tab("engagement", "anx_tab_engagement", "activity"),
            tab("lifecycle", "anx_tab_lifecycle", "users"),
            tab("concentration", "anx_tab_concentration", "pie-chart"),
            tab("interactions", "an_tab_network", "compass"),
            tab("social", "an_tab_social", "users"),
            tab("ghosts", "ghost_tab", "ghost"),
            tab("growth", "anx_section_growth", "trending-up"),
            tab("funnel", "anx_tab_funnel", "filter"),
            tab("cohorts", "an_tab_cohorts", "users"),
            tab("churn", "an_tab_churn", "alert-triangle"),
            tab("moderation", "an_tab_moderation", "gavel"),
            tab("mod-advanced", "an_tab_mod_advanced", "line-chart"),
            tab("staff", "an_tab_staff_directory", "users"),
            tab("performance", "an_tab_staff_performance", "trending-up"),
            tab("tickets", "anx_tab_tickets", "ticket"),
            tab("website", "ste_analytics_tab", "globe"),
            tab("alerts", "anx_tab_alerts", "bell"),
            tab("reports", "anx_tab_reports", "mail"),
        ],
    ),
    (
        "/invitations",
        &[
            tab("invites", "iv_tab_invites", "mail-open"),
            tab("sources", "iv_tab_sources", "tags"),
            tab("top", "iv_tab_top", "crown"),
            tab("suspensions", "iv_tab_suspensions", "user-x"),
        ],
    ),
    (
        "/logs",
        &[
            tab("logs", "lg_tab_journal", "file-text"),
            tab("audit", "audit_tab", "history"),
            tab("config", "lg_tab_config", "settings"),
            tab("automod", "dam_tab", "shield-alert"),
        ],
    ),
    (
        "/security/anti-raid",
        &[
            tab("detection", "sec_tab_antiraid_detection", "shield-alert"),
            tab("captcha", "sec_tab_antiraid_captcha", "user-check"),
            tab("scams", "sec_tab_antiraid_scams", "fish"),
            tab("vision", "sec_tab_antiraid_vision", "image-off"),
            tab("jail", "sec_tab_antiraid_jail", "lock"),
            tab("invites", "sec_tab_antiraid_invites", "link"),
            tab("queues", "sec_tab_antiraid_queues", "inbox"),
        ],
    ),
    (
        "/security/filters",
        &[
            tab("bot", "am_tab_bot_filters", "shield-alert"),
            tab("discord", "am_tab_discord_filters", "shield"),
            tab("security", "am_tab_security", "lock"),
            tab("behavioral", "am_tab_behavioral", "activity"),
            tab("servers", "am_tab_servers", "globe"),
            tab("emojis", "am_tab_emojis", "smile"),
            tab("exceptions", "am_tab_exceptions", "filter"),
            tab("simulator", "sim_tab_label", "history"),
            tab("tags", "tam_tab", "tag"),
        ],
    ),
    (
        "/security/filters/nicknames",
        &[
            tab("custom", "nm_tab_custom_label", "user"),
            tab("global", "nm_tab_global_label", "globe"),
        ],
    ),
    (
        "/security/accounts",
        &[
            tab("links", "da_tab_links", "link-2"),
            tab("detections", "da_tab_detections", "shield-alert"),
            tab("network", "da_tab_network", "git-merge"),
            tab("verification", "da_tab_verification", "shield-check"),
            tab("config", "da_tab_config", "settings"),
            tab("automod", "dam_tab", "shield-alert"),
        ],
    ),
    (
        "/security/sanctions",
        &[
            tab("sanctions", "sc_tab_history", "alert-triangle"),
            tab("settings", "sc_tab_configuration", "settings"),
            tab("automod", "dam_tab", "shield-alert"),
        ],
    ),
    (
        "/leveling",
        &[
            tab("accueil", "lv_tab_home", "home"),
            tab("gains", "lv_tab_gains", "settings"),
            tab("progression", "lv_tab_progression", "award"),
            tab("annonces", "lv_tab_announcements", "bell"),
            tab("leaderboard", "lv_tab_leaderboard", "award"),
            tab("import", "lv_tab_import", "upload"),
        ],
    ),
    (
        "/prestige",
        &[
            tab("accueil", "prg_tab_home", "home"),
            tab("gains", "prg_tab_gains", "bar-chart"),
            tab("echelle", "prg_tab_ladder", "shield"),
            tab("annonces", "prg_tab_announcements", "bell"),
            tab("evenements", "prg_tab_events", "zap"),
            tab("classement", "prg_tab_leaderboard", "crown"),
        ],
    ),
    (
        "/economy",
        &[
            tab("config", "eco_tab_config", "settings"),
            tab("items", "eco_tab_items", "package"),
            tab("boutique", "eco_tab_shop", "shopping-bag"),
            tab("blackmarket", "eco_tab_blackmarket", "moon"),
            tab("players", "eco_tab_players", "users"),
        ],
    ),
    (
        "/rpg",
        &[
            tab("recettes", "eco_tab_recipes", "wrench"),
            tab("bestiaire", "eco_tab_bestiary", "ghost"),
            tab("donjons", "eco_tab_dungeons", "door-open"),
            tab("tour", "eco_tab_tower", "building"),
            tab("peche", "eco_tab_fish", "fish"),
            tab("raid", "eco_tab_raid", "crown"),
            tab("quetes", "eco_tab_quests", "list-checks"),
            tab("titres", "eco_tab_titles", "award"),
            tab("aventures", "eco_tab_events", "compass"),
            tab("guildes", "eco_tab_guilds", "shield"),
            tab("regles", "eco_tab_rules", "sliders-horizontal"),
        ],
    ),
    (
        "/marketplace",
        &[
            tab("listings", "mar_tab_listings_label", "grid"),
            tab("history", "mar_tab_history_label", "clock"),
            tab("stats", "mar_tab_stats", "bar-chart"),
            tab("settings", "mar_tab_settings", "settings"),
        ],
    ),
    (
        "/regulation",
        &[
            tab("articles", "regulation_tab_articles", "list"),
            tab(
                "verification",
                "regulation_tab_verification",
                "shield-check",
            ),
            tab("acces", "regulation_tab_access", "key"),
        ],
    ),
    (
        "/giveaways",
        &[
            tab("concours", "giv_tab_giveaways", "sparkles"),
            tab("modeles", "giv_tab_templates", "copy"),
            tab("configuration", "giv_tab_config", "settings"),
        ],
    ),
    (
        "/announcement",
        &[
            tab("welcome", "announcements_tab_welcome", "door-open"),
            tab("leave", "announcements_tab_leave", "log-out"),
            tab("boost", "announcements_tab_boost", "zap"),
            tab("autoroles", "announcements_tab_autoroles", "shield"),
            tab("thread", "announcements_tab_thread", "message-square"),
            tab("experiments", "wx_tab", "git-branch"),
        ],
    ),
    (
        "/site",
        &[
            tab("apercu", "ste_tab_overview", "layout"),
            tab("contenu", "ste_tab_content", "file-text"),
            tab("apparence", "ste_tab_appearance", "palette"),
            tab("croissance", "ste_tab_growth", "trending-up"),
            tab("reglages", "ste_tab_settings", "settings"),
        ],
    ),
    (
        "/news",
        &[
            tab("articles", "news_tab_articles", "rss"),
            tab("configs", "news_tab_configs", "settings"),
        ],
    ),
    (
        "/social-networks",
        &[
            tab("youtube", "sn_tab_youtube", "video"),
            tab("twitch", "sn_tab_twitch", "video"),
            tab("github", "sn_tab_github", "code"),
            tab("huggingface", "sn_tab_huggingface", "cpu"),
        ],
    ),
    (
        "/staff-management",
        &[
            tab("organigramme", "sm_tab_org", "git-branch"),
            tab("blacklist", "sm_tab_blacklist", "user-x"),
            tab("leadership", "sm_tab_leadership", "crown"),
            tab("permissions", "sm_tab_permissions", "lock"),
        ],
    ),
    (
        "/tickets",
        &[
            tab("tickets", "e1_tickets_tab_tickets", "message-square"),
            tab("performance", "th_tab_performance", "trending-up"),
            tab("transcripts", "e1_tickets_tab_transcripts", "file-text"),
            tab("satisfaction", "e1_tickets_tab_satisfaction", "star"),
            tab("macros", "e1_tickets_tab_macros", "message-circle"),
            tab("blacklist", "e1_tickets_tab_blacklist", "user-x"),
            tab("config", "e1_tickets_tab_config", "settings"),
        ],
    ),
    (
        "/planning",
        &[
            tab("meeting", "pl_tab_meetings", "users"),
            tab("absence", "pl_tab_absences", "calendar"),
            tab("call", "pl_tab_calls", "headphones"),
            tab("task", "pl_tab_tasks", "check-square"),
        ],
    ),
    (
        "/management",
        &[
            tab("apercu", "mgmt_nav_overview", "grid"),
            tab("salons", "mgmt_tab_channels_roles", "hash"),
            tab("acces", "mgmt_nav_access", "shield"),
        ],
    ),
    (
        "/channel-health",
        &[
            tab(
                "accueil",
                "channel_health_tab_presets",
                "sliders-horizontal",
            ),
            tab("overview", "channel_health_tab_overview", "pie-chart"),
            tab("alerts", "channel_health_tab_alerts", "bell"),
            tab("config", "channel_health_tab_config", "settings"),
        ],
    ),
    (
        "/channels-management",
        &[
            tab("by-channel", "cm_tab_by_channel", "hash"),
            tab("auto-thread", "cm_tab_auto_thread", "git-branch"),
            tab("sticky", "cm_tab_sticky", "pin"),
            tab("stats", "cm_tab_stats", "bar-chart"),
            tab("temp-voice", "cm_tab_temp_voice", "mic"),
            tab("access-requests", "cm_tab_access_requests", "key"),
            tab("honeypot", "cm_tab_honeypot", "shield-alert"),
        ],
    ),
    (
        "/command-access",
        &[
            tab("doc", "commands_tab_structure", "file-text"),
            tab("permissions", "commands_tab_permissions", "lock"),
        ],
    ),
    (
        "/profile",
        &[
            tab("staff_overview", "pf_tab_staff_overview", "user"),
            tab("staff_activity", "pf_tab_staff_activity", "activity"),
            tab("community_overview", "pf_tab_community", "users"),
            tab("rank_card", "pf_tab_rank_card", "image"),
            tab("api_keys", "pf_tab_api_keys", "key"),
        ],
    ),
    (
        "/userSettings",
        &[
            tab("preferences", "us_tab_preferences", "settings"),
            tab("widget", "us_tab_widget", "layout"),
        ],
    ),
];

pub fn tabs_of(page: &str) -> &'static [Tab] {
    TABS.iter()
        .find(|(path, _)| *path == page)
        .map_or(&[], |(_, tabs)| tabs)
}
