//! The pages opened without the browser loading them, by `static/shared/navigation/show_part.js`.
//! Their scripts stop when they are left (`onPage` of `page_visits.js`): one that isn't
//! here yet is loaded whole, to and from the others.
use std::sync::LazyLock;

use super::page_tabs::tabs_of;

/// As the menu writes their address.
const PAGES: &[&str] = &[
    "/",
    "/setup",
    "/custom-bot",
    "/pulse",
    "/analytics",
    "/modules",
    "/notifications",
    "/updates",
    "/ticket-reviews",
    "/profile",
    "/userSettings",
    "/announcement",
    "/campaigns",
    "/embed-builder",
    "/news",
    "/regulation",
    "/social-networks",
    "/birthdays",
    "/confessions",
    "/fun",
    "/giveaways",
    "/reaction-roles",
    "/reputation",
    "/site",
    "/starboard",
    "/suggestions",
    "/tournaments",
    "/triggers",
    "/clans",
    "/drops",
    "/leveling",
    "/prestige",
    "/seasons",
    "/archipelago",
    "/economy",
    "/economy-setup",
    "/lotteries",
    "/marketplace",
    "/quests",
    "/rpg",
    "/alerts",
    "/automations",
    "/backups",
    "/billing",
    "/channel-health",
    "/channels-management",
    "/command-access",
    "/management",
    "/mcp-settings",
    "/migration",
    "/public-pages",
    "/schedules",
    "/channel-links",
    "/network",
    "/staff-server",
    "/webhooks",
    "/studio",
    "/banners",
    "/stickers",
    "/role-colors",
    "/channel-names",
    "/posters",
    "/daily-algo",
    "/partnerships",
    "/staff-management",
    "/evaluations",
    "/recruitment",
    "/tutoring",
    "/doing-lists",
    "/planning",
    "/tickets",
    "/wellbeing",
    "/members",
    "/invitations",
    "/logs",
    "/message-search",
    "/activity",
    "/events",
    "/forms",
    "/security",
    "/security/quick-setup",
    "/security/hierarchy",
    "/security/anti-raid",
    "/security/filters",
    "/security/filters/nicknames",
    "/security/aegis",
    "/security/accounts",
    "/security/sanctions",
];

/// Those opened from another one, and the tabs the search palette doesn't know. `*` is
/// for a part of the address that changes.
const UNDER: &[&str] = &[
    "/analytics/categories/*",
    "/analytics/categories/*/*",
    "/analytics/channels/*",
    "/analytics/channels/*/*",
    "/analytics/servers/*",
    "/analytics/servers/*/*",
    "/profile/*/*",
    "/welcome",
    "/welcome/*",
    "/workflows",
    "/webhooks/*",
    "/birthdays/*",
    "/clans/*",
    "/confessions/*",
    "/fun/*",
    "/reputation/*",
    "/site/edit/*",
    "/starboard/*",
    "/suggestions/*",
    "/tutoring/*",
    "/doing-lists/*",
    "/members/*",
    "/members/*/case",
    "/members/*/case/*",
    "/roles/*",
    "/roles/*/permissions",
    "/message-search/*",
    "/events/control/*",
    "/events/edit/*",
    "/forms/builder/*",
    "/forms/*/responses",
    "/forms/*/responses/*",
];

/// `/analytics/*` is for the tabs of a page.
pub(super) fn in_place_pages() -> &'static [String] {
    static LISTED: LazyLock<Vec<String>> = LazyLock::new(|| {
        let tabbed = PAGES.iter().filter(|page| !tabs_of(page).is_empty());
        PAGES
            .iter()
            .chain(UNDER)
            .map(ToString::to_string)
            .chain(tabbed.map(|page| format!("{page}/*")))
            .collect()
    });
    &LISTED
}
