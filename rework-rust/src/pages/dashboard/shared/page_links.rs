//! The addresses of the dashboard's pages, in Tera or in Svelte.
use crate::common::format::is_discord_id;

/// The pages written in Tera, besides the home: the others are the Svelte
/// dashboard's.
const IN_TERA: &[&str] = &[
    "/absences",
    "/activity",
    "/alerts",
    "/analytics",
    "/analytics/alerts",
    "/analytics/boosts",
    "/analytics/channel-health",
    "/analytics/channels",
    "/analytics/churn",
    "/analytics/climate",
    "/analytics/cohorts",
    "/analytics/commands",
    "/analytics/compare",
    "/analytics/concentration",
    "/analytics/content",
    "/analytics/emojis",
    "/analytics/engagement",
    "/analytics/formatting",
    "/analytics/funnel",
    "/analytics/ghosts",
    "/analytics/gifs",
    "/analytics/growth",
    "/analytics/heatmap",
    "/analytics/interactions",
    "/analytics/lifecycle",
    "/analytics/live",
    "/analytics/members",
    "/analytics/messages",
    "/analytics/mod-advanced",
    "/analytics/moderation",
    "/analytics/performance",
    "/analytics/pulse",
    "/analytics/reaction-roles",
    "/analytics/reports",
    "/analytics/responses",
    "/analytics/server-tags",
    "/analytics/sites",
    "/analytics/social",
    "/analytics/staff",
    "/analytics/stickers",
    "/analytics/tickets",
    "/analytics/voice",
    "/analytics/website",
    "/analytics/weekly",
    "/analytics/words",
    "/announcement",
    "/announcement/autoroles",
    "/announcement/boost",
    "/announcement/experiments",
    "/announcement/leave",
    "/announcement/thread",
    "/automations",
    "/backups",
    "/billing",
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
    "/clans",
    "/clans/admin",
    "/clans/bets",
    "/clans/points",
    "/clans/seasons",
    "/command-access",
    "/custom-bot",
    "/daily-algo",
    "/doing-lists",
    "/drops",
    "/economy",
    "/economy-setup",
    "/economy/blackmarket",
    "/economy/boutique",
    "/economy/items",
    "/economy/players",
    "/embed-builder",
    "/evaluations",
    "/events",
    "/forms",
    "/fun",
    "/fun/confessions",
    "/fun/riddles",
    "/fun/settings",
    "/giveaways",
    "/giveaways/configuration",
    "/giveaways/modeles",
    "/inbox",
    "/invitations",
    "/invitations/sources",
    "/invitations/suspensions",
    "/invitations/top",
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
    "/mcp-settings",
    "/meetings",
    "/members",
    "/message-search",
    "/message-search/settings",
    "/migration",
    "/modules",
    "/network",
    "/news",
    "/news/configs",
    "/notifications",
    "/onboarding",
    "/partnerships",
    "/planning",
    "/planning/absence",
    "/planning/call",
    "/planning/meeting",
    "/planning/task",
    "/predictions",
    "/prestige",
    "/prestige/annonces",
    "/prestige/classement",
    "/prestige/echelle",
    "/prestige/evenements",
    "/prestige/gains",
    "/profile",
    "/public-pages",
    "/pulse",
    "/pulse/predictions",
    "/pulse/sante",
    "/quests",
    "/reaction-roles",
    "/recruitment",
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
    "/security/anti-raid/captcha",
    "/security/anti-raid/detection",
    "/security/anti-raid/invites",
    "/security/anti-raid/jail",
    "/security/anti-raid/queues",
    "/security/anti-raid/scams",
    "/security/anti-raid/vision",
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
    "/security/sanctions",
    "/security/sanctions/admin-approval",
    "/security/sanctions/appeals",
    "/security/sanctions/automod",
    "/security/sanctions/sanctions",
    "/security/sanctions/settings",
    "/server-template",
    "/setup",
    "/site",
    "/site/apparence",
    "/site/contenu",
    "/site/croissance",
    "/site/reglages",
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
    "/triggers",
    "/tutoring",
    "/tutoring/programs",
    "/updates",
    "/userSettings",
    "/userSettings/widget",
    "/webhooks",
    "/welcome",
    "/welcome/autoroles",
    "/welcome/boost",
    "/welcome/experiments",
    "/welcome/leave",
    "/welcome/thread",
    "/wellbeing",
    "/workflows",
];

/// A member's profile, their id and a tab after it: in Tera whoever it is.
const MEMBER_PROFILE: &str = "/profile/";
/// The sheet of a member, their id after it.
const MEMBER_SHEET: &str = "/members/";
/// The sheet of a channel, its id and a tab after it.
const CHANNEL_SHEET: &str = "/analytics/channels/";
/// The sheet of a category of channels, its id and a tab after it.
const CATEGORY_SHEET: &str = "/analytics/categories/";
/// The sheet of a server, its id and a tab after it.
const SERVER_SHEET: &str = "/analytics/servers/";
/// A doing list, its id after it.
const DOING_LIST: &str = "/doing-lists/";
/// A form's builder, its id after it.
const FORM_BUILDER: &str = "/forms/builder/";
/// The editor of an event, its id after it.
const EVENT_EDITOR: &str = "/events/edit/";
/// The page an event is run from, its id after it.
const EVENT_CONTROL: &str = "/events/control/";
/// The editor of a page of the site, its id after it.
const SITE_PAGE_EDITOR: &str = "/site/edit/";

/// A form's responses, `/forms/{id}/responses` and a tab after it.
fn is_form_responses(page: &str) -> bool {
    page.strip_prefix("/forms/")
        .and_then(|rest| rest.split_once('/'))
        .is_some_and(|(_, tail)| tail == "responses" || tail.starts_with("responses/"))
}

pub fn home_of(guild_id: &str) -> String {
    format!("/dashboard/{guild_id}")
}

fn is_in_tera(page: &str) -> bool {
    IN_TERA.contains(&page)
        || page.starts_with(MEMBER_PROFILE)
        || page.starts_with(MEMBER_SHEET)
        || page.starts_with(CHANNEL_SHEET)
        || page.starts_with(CATEGORY_SHEET)
        || page.starts_with(SERVER_SHEET)
        || page.starts_with(DOING_LIST)
        || page.starts_with(FORM_BUILDER)
        || page.starts_with(EVENT_EDITOR)
        || page.starts_with(EVENT_CONTROL)
        || page.starts_with(SITE_PAGE_EDITOR)
        || is_form_responses(page)
}

/// The address of the dashboard's page `path` for a server.
pub fn link_to(guild_id: &str, path: &str) -> String {
    let page = path.split(['?', '#']).next().unwrap_or(path);
    if page == "/" {
        return home_of(guild_id);
    }
    if is_in_tera(page) {
        return format!("{}{path}", home_of(guild_id));
    }
    svelte_page(guild_id, path)
}

/// The address of the tab `id` of `page`. The first one is the page itself, as
/// the only one of a page that shows everything at once.
pub fn tab_link(guild_id: &str, page: &str, id: &str) -> String {
    let path = format!("{page}/{id}");
    if is_in_tera(page) && !is_in_tera(&path) {
        return link_to(guild_id, page);
    }
    link_to(guild_id, &path)
}

/// The sheet of a channel; `None` for what isn't the id of one.
pub fn channel_sheet(guild_id: &str, channel_id: &str) -> Option<String> {
    is_discord_id(channel_id).then(|| link_to(guild_id, &format!("{CHANNEL_SHEET}{channel_id}")))
}

/// The sheet of a category of channels; `None` for what isn't the id of one.
pub fn category_sheet(guild_id: &str, category_id: &str) -> Option<String> {
    is_discord_id(category_id).then(|| link_to(guild_id, &format!("{CATEGORY_SHEET}{category_id}")))
}

/// The sheet of a server whose tag, emojis or stickers are seen here; `None` for
/// what isn't the id of one.
pub fn server_sheet(guild_id: &str, server_id: &str) -> Option<String> {
    is_discord_id(server_id).then(|| link_to(guild_id, &format!("{SERVER_SHEET}{server_id}")))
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
fn svelte_page(guild_id: &str, path: &str) -> String {
    let (page, anchor) = match path.split_once('#') {
        Some((page, anchor)) => (page, format!("#{anchor}")),
        None => (path, String::new()),
    };
    let separator = if page.contains('?') { '&' } else { '?' };
    format!("{page}{separator}guild={guild_id}{anchor}")
}
