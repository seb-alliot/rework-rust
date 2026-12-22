//! The addresses of the dashboard's pages, in Tera or in Svelte.

/// The pages written in Tera, besides the home: the others are the Svelte
/// dashboard's.
const IN_TERA: &[&str] = &[
    "/absences",
    "/activity",
    "/alerts",
    "/backups",
    "/birthdays",
    "/birthdays/announcement",
    "/birthdays/members",
    "/birthdays/rewards",
    "/campaigns",
    "/channel-health",
    "/channel-health/alerts",
    "/channel-health/config",
    "/channel-health/overview",
    "/channel-links",
    "/channels-management",
    "/channels-management/access-requests",
    "/channels-management/auto-thread",
    "/channels-management/by-channel",
    "/channels-management/honeypot",
    "/channels-management/stats",
    "/channels-management/sticky",
    "/channels-management/temp-voice",
    "/command-access",
    "/economy",
    "/economy-setup",
    "/economy/blackmarket",
    "/economy/boutique",
    "/economy/items",
    "/economy/players",
    "/evaluations",
    "/events",
    "/forms",
    "/fun",
    "/fun/confessions",
    "/fun/riddles",
    "/fun/settings",
    "/inbox",
    "/leveling",
    "/leveling/annonces",
    "/leveling/gains",
    "/leveling/import",
    "/leveling/leaderboard",
    "/leveling/progression",
    "/logs",
    "/logs/audit",
    "/logs/automod",
    "/logs/config",
    "/lotteries",
    "/management",
    "/management/acces",
    "/management/fiche-membre",
    "/management/salons",
    "/marketplace",
    "/marketplace/history",
    "/meetings",
    "/members",
    "/message-search",
    "/message-search/settings",
    "/modules",
    "/network",
    "/notifications",
    "/onboarding",
    "/planning",
    "/planning/absence",
    "/planning/call",
    "/planning/meeting",
    "/planning/task",
    "/predictions",
    "/public-pages",
    "/pulse",
    "/pulse/predictions",
    "/pulse/sante",
    "/quests",
    "/regulation",
    "/regulation/acces",
    "/regulation/verification",
    "/reputation",
    "/reputation/history",
    "/reputation/settings",
    "/reputation/tiers",
    "/rpg",
    "/rpg/aventures",
    "/rpg/bestiaire",
    "/rpg/donjons",
    "/rpg/guildes",
    "/rpg/peche",
    "/rpg/quetes",
    "/rpg/raid",
    "/rpg/recettes",
    "/rpg/titres",
    "/rpg/tour",
    "/satisfaction",
    "/schedules",
    "/seasons",
    "/security",
    "/security/accounts",
    "/security/accounts/automod",
    "/security/accounts/config",
    "/security/accounts/detections",
    "/security/accounts/network",
    "/security/accounts/verification",
    "/security/aegis",
    "/security/anti-raid",
    "/security/anti-raid/detection",
    "/security/anti-raid/captcha",
    "/security/anti-raid/scams",
    "/security/anti-raid/vision",
    "/security/anti-raid/jail",
    "/security/anti-raid/invites",
    "/security/anti-raid/queues",
    "/security/filters",
    "/security/filters/behavioral",
    "/security/filters/discord",
    "/security/filters/emojis",
    "/security/filters/exceptions",
    "/security/filters/nicknames",
    "/security/filters/nicknames/global",
    "/security/filters/security",
    "/security/filters/servers",
    "/security/filters/simulator",
    "/security/filters/tags",
    "/security/quick-setup",
    "/server-template",
    "/setup",
    "/social-networks",
    "/social-networks/github",
    "/social-networks/huggingface",
    "/social-networks/twitch",
    "/staff-management",
    "/staff-management/blacklist",
    "/staff-management/leadership",
    "/staff-management/members",
    "/staff-management/organigramme",
    "/staff-management/permissions",
    "/staff-management/polls",
    "/staff-management/roles",
    "/staff-management/warnings",
    "/staff-server",
    "/starboard",
    "/starboard/entries",
    "/starboard/settings",
    "/suggestions",
    "/suggestions/all",
    "/suggestions/settings",
    "/ticket-reviews",
    "/tickets",
    "/tickets/blacklist",
    "/tickets/config",
    "/tickets/macros",
    "/tickets/performance",
    "/tickets/satisfaction",
    "/tickets/transcripts",
    "/tournaments",
    "/transcripts-list",
    "/tutoring",
    "/tutoring/programs",
    "/updates",
    "/webhooks",
];

pub fn home_of(guild_id: &str) -> String {
    format!("/dashboard/{guild_id}")
}

/// The address of the dashboard's page `path` for a server.
pub fn link_to(guild_id: &str, path: &str) -> String {
    let page = path.split(['?', '#']).next().unwrap_or(path);
    if page == "/" {
        return home_of(guild_id);
    }
    if IN_TERA.contains(&page) {
        return format!("{}{path}", home_of(guild_id));
    }
    svelte_page(guild_id, path)
}

/// `?name=value`, without the empty ones; nothing when they all are.
pub fn query_of(values: &[(&str, &str)]) -> String {
    let written: Vec<String> = values
        .iter()
        .filter(|(_, value)| !value.is_empty())
        .map(|(name, value)| format!("{name}={}", urlencoding::encode(value)))
        .collect();
    if written.is_empty() {
        String::new()
    } else {
        format!("?{}", written.join("&"))
    }
}

/// The page `path` in the Svelte dashboard, which `?guild=` opens on a server.
pub fn svelte_page(guild_id: &str, path: &str) -> String {
    let (page, anchor) = match path.split_once('#') {
        Some((page, anchor)) => (page, format!("#{anchor}")),
        None => (path, String::new()),
    };
    let separator = if page.contains('?') { '&' } else { '?' };
    format!("{page}{separator}guild={guild_id}{anchor}")
}
