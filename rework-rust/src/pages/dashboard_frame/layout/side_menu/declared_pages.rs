//! Every page of the dashboard, by section.
use runique::prelude::Serialize;

/// A page of the menu. `name` is its text, `feature` the section that decides
/// who sees it.
pub(super) struct Page {
    pub(super) name: &'static str,
    pub(super) icon: &'static str,
    pub(super) path: &'static str,
    pub(super) feature: Option<&'static str>,
    /// Said here when the module registry doesn't.
    pub(super) plan: Option<Plan>,
    /// Opened from another page: only the search palette lists it.
    pub(super) is_hidden: bool,
    /// For an administrator only, whatever `feature` lets others do.
    pub(super) is_admin_only: bool,
    pub(super) is_beta: bool,
}

#[derive(Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Plan {
    /// Only with a paid plan.
    Plus,
    /// Free up to a limit.
    Freemium,
}

pub(super) const fn page(name: &'static str, icon: &'static str, path: &'static str) -> Page {
    Page {
        name,
        icon,
        path,
        feature: None,
        plan: None,
        is_hidden: false,
        is_admin_only: false,
        is_beta: false,
    }
}

impl Page {
    const fn of(self, feature: &'static str) -> Self {
        Self {
            feature: Some(feature),
            ..self
        }
    }

    const fn with_plan(self, plan: Plan) -> Self {
        Self {
            plan: Some(plan),
            ..self
        }
    }

    const fn admin_only(self) -> Self {
        Self {
            is_admin_only: true,
            ..self
        }
    }

    const fn beta(self) -> Self {
        Self {
            is_beta: true,
            ..self
        }
    }

    pub(super) const fn hidden(self) -> Self {
        Self {
            is_hidden: true,
            ..self
        }
    }
}

pub(super) const SETUP: &str = "/setup";

pub(super) const TICKET_REVIEWS: &str = "/ticket-reviews";

pub(super) const TUTORING: &str = "/tutoring";

pub(super) const GENERAL: &[Page] = &[
    page("nav_home", "home", "/").of("dashboard"),
    page("nav_custom_bot", "bot", "/custom-bot")
        .of("settings")
        .with_plan(Plan::Plus),
    page("nav_setup", "compass", SETUP).of("settings"),
    page("nav_pulse", "activity", "/pulse").of("dashboard"),
    page("nav_inbox", "inbox", "/notifications"),
    page("nav_updates", "megaphone", "/updates"),
    page("nav_analytics", "pie-chart", "/analytics")
        .of("analytics")
        .with_plan(Plan::Freemium),
    page("nav_ticket_reviews", "star", TICKET_REVIEWS).of("ticket_reviews"),
];

pub(super) const MODERATION: &[Page] = &[
    page("nav_members", "users", "/members").of("members"),
    page("nav_invitations", "link", "/invitations").of("members"),
    page("nav_discord_logs", "file-text", "/logs").of("logs"),
    page("nav_message_search", "search", "/message-search").of("logs"),
    page("nav_activity_log", "history", "/activity").of("activity"),
    page("nav_forms", "clipboard", "/forms").of("custom_forms"),
];

pub(super) const SECURITY: &[Page] = &[
    page("nav_security_overview", "shield-check", "/security").of("raid_protection"),
    page(
        "nav_security_quick_setup",
        "sparkles",
        "/security/quick-setup",
    )
    .of("automod")
    .hidden(),
    page("nav_security_antiraid", "shield-x", "/security/anti-raid").of("raid_protection"),
    page("nav_security_filters", "shield-alert", "/security/filters").of("automod"),
    page("nav_nicknames", "user", "/security/filters/nicknames")
        .of("nickname_moderation")
        .hidden(),
    page("nav_aegis", "sparkles", "/security/aegis")
        .of("automod")
        .with_plan(Plan::Plus),
    page("nav_security_accounts", "shield", "/security/accounts").of("double_accounts"),
    page(
        "nav_security_sanctions",
        "alert-triangle",
        "/security/sanctions",
    )
    .of("sanctions"),
    page("nav_ban_appeals", "gavel", "/security/sanctions/appeals")
        .of("ban_appeals")
        .hidden(),
];

pub(super) const LEVELING: &[Page] = &[
    page("nav_leveling", "trophy", "/leveling").of("leveling"),
    page("nav_prestige", "crown", "/prestige").of("prestige"),
    page("nav_seasons", "flag", "/seasons").of("seasons"),
    page("nav_reputation", "star", "/reputation").of("reputation"),
    page("nav_clans", "shield", "/clans").of("clans"),
    page("nav_drops", "package", "/drops").of("drops"),
];

pub(super) const ECONOMY: &[Page] = &[
    page("nav_economy", "coins", "/economy").of("economy"),
    page("nav_economy_quick_setup", "sparkles", "/economy-setup")
        .of("economy")
        .hidden(),
    page("nav_rpg", "swords", "/rpg").of("economy"),
    page("nav_archipelago", "sailboat", "/archipelago")
        .of("archipelago")
        .beta(),
    page("nav_marketplace", "shopping-bag", "/marketplace").of("marketplace"),
    page("nav_quests", "compass", "/quests").of("quests"),
];

pub(super) const COMMUNITY: &[Page] = &[
    page("nav_events", "zap", "/events").of("events"),
    page("nav_giveaways", "sparkles", "/giveaways").of("giveaways"),
    page("nav_lottery", "ticket", "/lotteries").of("lottery"),
    // A kind of event: opened from the tabs of the events.
    page("nav_tournaments", "trophy", "/tournaments")
        .of("tournaments")
        .beta()
        .hidden(),
    page("nav_birthdays", "gift", "/birthdays")
        .of("birthdays")
        .beta(),
    page("nav_daily_questions", "help-circle", "/daily-questions")
        .of("events")
        .beta(),
    page("nav_suggestions", "thumbs-up", "/suggestions").of("suggestions"),
    page("nav_reaction_roles", "mouse-pointer", "/reaction-roles").of("reaction_roles"),
    page("nav_starboard", "star", "/starboard")
        .of("starboard")
        .beta(),
    page("nav_fun_channels", "smile", "/fun").of("fun"),
    page("nav_confessions", "message-circle", "/confessions")
        .of("confessions")
        .beta(),
    page("nav_triggers", "git-branch", "/triggers").of("workflows"),
];

pub(super) const COMMUNICATION: &[Page] = &[
    page("nav_announcements", "megaphone", "/announcement").of("welcome_goodbye"),
    page("nav_campaigns", "send", "/campaigns")
        .of("campaigns")
        .beta(),
    page("nav_regulation", "book", "/regulation").of("regulation"),
    page("nav_news", "rss", "/news").of("news"),
    page("nav_social_networks", "share-2", "/social-networks").of("social_networks"),
    page("nav_site", "globe", "/site").of("site").beta(),
];

pub(super) const STAFF: &[Page] = &[
    page("nav_staff_directory", "users", "/staff-management/members").of("staff_directory"),
    page("nav_staff_hierarchy", "shield", "/staff-management/roles").of("staff_roles"),
    page("nav_recruitment", "user-plus", "/recruitment").of("recruitment"),
    page("nav_tickets", "message-square", "/tickets").of("tickets"),
    page("nav_tutoring", "book-open", TUTORING).of("tutoring"),
    page("wb_title", "heart", "/wellbeing")
        .of("wellbeing")
        .beta(),
    page("nav_planning", "calendar", "/planning").of("absences"),
    page("nav_doing_lists", "list-checks", "/doing-lists")
        .of("doing_lists")
        .beta(),
    page("nav_polls", "bar-chart", "/staff-management/polls")
        .of("polls")
        .hidden(),
    page(
        "nav_discipline",
        "alert-circle",
        "/staff-management/warnings",
    )
    .of("discipline")
    .hidden(),
];

pub(super) const CONFIG: &[Page] = &[
    page("nav_management_center", "shield", "/management").of("centralized_config"),
    page("nav_modules", "package", "/modules").of("modules"),
    page("nav_channel_health", "activity", "/channel-health")
        .of("channel_health")
        .beta(),
    page("nav_channels", "hash", "/channels-management").of("auto_thread"),
    page("nav_commands", "terminal", "/command-access").of("commands"),
    page("nav_backups", "archive", "/backups").of("settings"),
    page("nav_schedules", "calendar", "/schedules").of("settings"),
    page("nav_public_pages", "palette", "/public-pages").of("settings"),
];

pub(super) const INTEGRATIONS: &[Page] = &[
    page("nav_mcp_api", "cpu", "/mcp-settings")
        .of("mcp_integrations")
        .with_plan(Plan::Plus),
    page("nav_ai_features", "sparkles", "/ai-features")
        .of("settings")
        .with_plan(Plan::Plus),
    page("nav_outgoing_webhooks", "send", "/webhooks")
        .of("settings")
        .beta(),
    page("nav_network", "network", "/network")
        .of("settings")
        .with_plan(Plan::Plus),
    page("nav_channel_links", "link", "/channel-links").of("channel_links"),
    page("nav_staff_servers", "shield", "/staff-server").of("staff_server"),
];

/// What makes something to share, without the settings of a module.
pub(super) const STUDIO: &[Page] = &[
    page("nav_studio", "palette", "/studio")
        .of("settings")
        .beta()
        .admin_only(),
    page("nav_stickers", "sticker", "/stickers")
        .of("settings")
        .beta()
        .admin_only(),
    page("nav_posters", "camera", "/posters")
        .of("absences")
        .beta(),
    page("nav_role_colors", "pipette", "/role-colors")
        .of("settings")
        .beta()
        .admin_only(),
    page("nav_channel_names", "type", "/channel-names")
        .of("settings")
        .beta()
        .admin_only(),
    page("nav_embeds", "file-plus", "/embed-builder").of("embed_builder"),
    page("nav_banners", "image", "/banners")
        .of("embed_builder")
        .beta(),
];

pub(super) const BILLING: Page = page("nav_billing", "credit-card", "/billing");

pub(super) const ADMINISTRATION: Page = page("nav_administration", "lock", "/admin");
