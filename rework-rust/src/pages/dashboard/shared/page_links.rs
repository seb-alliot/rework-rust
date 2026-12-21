//! The addresses of the dashboard's pages, in Tera or in Svelte.

/// The pages written in Tera, besides the home: the others are the Svelte
/// dashboard's.
const IN_TERA: &[&str] = &[
    "/activity",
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
    "/command-access",
    "/economy",
    "/economy/blackmarket",
    "/economy/boutique",
    "/economy/items",
    "/economy/players",
    "/evaluations",
    "/events",
    "/fun",
    "/fun/confessions",
    "/fun/riddles",
    "/fun/settings",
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
    "/members",
    "/message-search",
    "/message-search/settings",
    "/modules",
    "/network",
    "/notifications",
    "/planning",
    "/planning/absence",
    "/planning/call",
    "/planning/meeting",
    "/planning/task",
    "/public-pages",
    "/pulse",
    "/pulse/predictions",
    "/pulse/sante",
    "/quests",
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
    "/schedules",
    "/seasons",
    "/security/filters/servers",
    "/setup",
    "/social-networks",
    "/social-networks/github",
    "/social-networks/huggingface",
    "/social-networks/twitch",
    "/staff-server",
    "/ticket-reviews",
    "/tournaments",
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

/// The page `path` in the Svelte dashboard, which `?guild=` opens on a server.
pub fn svelte_page(guild_id: &str, path: &str) -> String {
    let (page, anchor) = match path.split_once('#') {
        Some((page, anchor)) => (page, format!("#{anchor}")),
        None => (path, String::new()),
    };
    let separator = if page.contains('?') { '&' } else { '?' };
    format!("{page}{separator}guild={guild_id}{anchor}")
}
