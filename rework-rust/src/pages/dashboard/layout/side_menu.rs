//! The dashboard's menu: every page, and who sees it. As `pages.ts` and
//! `navigation.svelte.ts` of the Svelte dashboard.
use runique::prelude::{HashMap, Serialize};

use crate::guild::modules::{self, plan::FREE};
use crate::pages::dashboard::{
    layout::page_frame::Overview,
    shared::{
        page_links::link_to,
        translated_texts::{text, text_with},
    },
};

/// A page of the menu. `name` is its text, `feature` the section that decides
/// who sees it.
struct Page {
    name: &'static str,
    icon: &'static str,
    path: &'static str,
    feature: Option<&'static str>,
    /// Said here when the module registry doesn't.
    plan: Option<Plan>,
    /// Opened from another page: only the search palette lists it.
    is_hidden: bool,
}

#[derive(Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
enum Plan {
    /// Only with a paid plan.
    Plus,
    /// Free up to a limit.
    Freemium,
}

const fn page(name: &'static str, icon: &'static str, path: &'static str) -> Page {
    Page {
        name,
        icon,
        path,
        feature: None,
        plan: None,
        is_hidden: false,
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

    const fn hidden(self) -> Self {
        Self {
            is_hidden: true,
            ..self
        }
    }
}

const SETUP: &str = "/setup";
const TICKET_REVIEWS: &str = "/ticket-reviews";
const TUTORING: &str = "/tutoring";

const GENERAL: &[Page] = &[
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

const MODERATION: &[Page] = &[
    page("nav_members", "users", "/members").of("members"),
    page("nav_invitations", "link", "/invitations").of("members"),
    page("nav_discord_logs", "file-text", "/logs").of("logs"),
    page("nav_message_search", "search", "/message-search").of("logs"),
    page("nav_activity_log", "history", "/activity").of("activity"),
    page("nav_events", "zap", "/events").of("events"),
    page("nav_forms", "clipboard", "/forms").of("custom_forms"),
];

const SECURITY: &[Page] = &[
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

const LEVELING: &[Page] = &[
    page("nav_leveling", "trophy", "/leveling").of("leveling"),
    page("nav_prestige", "crown", "/prestige").of("prestige"),
    page("nav_seasons", "flag", "/seasons").of("seasons"),
    page("nav_reputation", "star", "/reputation").of("reputation"),
    page("nav_clans", "shield", "/clans").of("clans"),
    page("nav_drops", "package", "/drops").of("drops"),
];

const ECONOMY: &[Page] = &[
    page("nav_economy", "coins", "/economy").of("economy"),
    page("nav_economy_quick_setup", "sparkles", "/economy-setup")
        .of("economy")
        .hidden(),
    page("nav_rpg", "swords", "/rpg").of("economy"),
    page("nav_marketplace", "shopping-bag", "/marketplace").of("marketplace"),
    page("nav_quests", "compass", "/quests").of("quests"),
];

const COMMUNITY: &[Page] = &[
    page("nav_giveaways", "sparkles", "/giveaways").of("giveaways"),
    page("nav_lottery", "ticket", "/lotteries").of("lottery"),
    page("nav_tournaments", "trophy", "/tournaments").of("tournaments"),
    page("nav_birthdays", "gift", "/birthdays").of("birthdays"),
    page("nav_suggestions", "thumbs-up", "/suggestions").of("suggestions"),
    page("nav_reaction_roles", "mouse-pointer", "/reaction-roles").of("reaction_roles"),
    page("nav_starboard", "star", "/starboard").of("starboard"),
    page("nav_fun_channels", "smile", "/fun").of("fun"),
    page("nav_triggers", "git-branch", "/triggers").of("workflows"),
];

const COMMUNICATION: &[Page] = &[
    page("nav_announcements", "megaphone", "/announcement").of("welcome_goodbye"),
    page("nav_campaigns", "send", "/campaigns").of("campaigns"),
    page("nav_embeds", "file-plus", "/embed-builder").of("embed_builder"),
    page("nav_regulation", "book", "/regulation").of("regulation"),
    page("nav_news", "rss", "/news").of("news"),
    page("nav_social_networks", "share-2", "/social-networks").of("social_networks"),
    page("nav_site", "globe", "/site").of("site"),
];

const STAFF: &[Page] = &[
    page("nav_staff_directory", "users", "/staff-management/members").of("staff_directory"),
    page("nav_staff_hierarchy", "shield", "/staff-management/roles").of("staff_roles"),
    page("nav_recruitment", "user-plus", "/recruitment").of("recruitment"),
    page("nav_tickets", "message-square", "/tickets").of("tickets"),
    page("nav_tutoring", "book-open", TUTORING).of("tutoring"),
    page("wb_title", "heart", "/wellbeing").of("wellbeing"),
    page("nav_planning", "calendar", "/planning").of("absences"),
    page("nav_doing_lists", "list-checks", "/doing-lists").of("doing_lists"),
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

const CONFIG: &[Page] = &[
    page("nav_management_center", "shield", "/management").of("centralized_config"),
    page("nav_modules", "package", "/modules").of("modules"),
    page("nav_channel_health", "activity", "/channel-health").of("channel_health"),
    page("nav_channels", "hash", "/channels-management").of("auto_thread"),
    page("nav_commands", "terminal", "/command-access").of("commands"),
    page("nav_backups", "archive", "/backups").of("settings"),
    page("nav_schedules", "calendar", "/schedules").of("settings"),
    page("nav_public_pages", "palette", "/public-pages").of("settings"),
];

const INTEGRATIONS: &[Page] = &[
    page("nav_mcp_api", "cpu", "/mcp-settings")
        .of("mcp_integrations")
        .with_plan(Plan::Plus),
    page("nav_outgoing_webhooks", "send", "/webhooks").of("settings"),
    page("nav_network", "network", "/network")
        .of("settings")
        .with_plan(Plan::Plus),
    page("nav_channel_links", "link", "/channel-links").of("channel_links"),
    page("nav_staff_servers", "shield", "/staff-server").of("staff_server"),
];

const BILLING: Page = page("nav_billing", "credit-card", "/billing");
const ADMINISTRATION: Page = page("nav_administration", "lock", "/admin");

/// A page as the menu declares it, whoever sees it.
#[derive(Clone, Copy)]
pub struct Declared {
    pub path: &'static str,
    /// The key of its text.
    pub name: &'static str,
    pub feature: Option<&'static str>,
}

/// Every page of the menu, for the statistics to name them.
pub fn declared() -> impl Iterator<Item = Declared> {
    [
        GENERAL,
        MODERATION,
        SECURITY,
        LEVELING,
        ECONOMY,
        COMMUNITY,
        COMMUNICATION,
        STAFF,
        CONFIG,
        INTEGRATIONS,
        &[BILLING, ADMINISTRATION],
    ]
    .into_iter()
    .flatten()
    .map(|page| Declared {
        path: page.path,
        name: page.name,
        feature: page.feature,
    })
}

/// A line of the menu.
#[derive(Clone, Serialize)]
pub struct MenuPage {
    /// Its address in the Svelte dashboard, which the favourites are kept by.
    pub(super) path: &'static str,
    pub(super) href: String,
    pub(super) name: String,
    pub(super) icon: &'static str,
    #[serde(skip)]
    is_hidden: bool,
    current: bool,
    /// Its module is off: the page offers to turn it back on.
    off: bool,
    plan: Option<Plan>,
    pinned: bool,
    pin_label: String,
}

/// A group of pages, closed unless the page shown is in it.
#[derive(Serialize)]
pub struct Space {
    key: &'static str,
    name: String,
    icon: &'static str,
    current: bool,
    pages: Vec<MenuPage>,
    /// Those only the search palette lists.
    #[serde(skip)]
    hidden: Vec<MenuPage>,
}

#[derive(Serialize)]
pub struct Menu {
    pinned: Vec<MenuPage>,
    general: Vec<MenuPage>,
    spaces: Vec<Space>,
    footer: Vec<MenuPage>,
}

impl Menu {
    /// Whether the member sees the page `path` and its module runs.
    pub fn has_open(&self, path: &str) -> bool {
        self.spaces
            .iter()
            .flat_map(|space| &space.pages)
            .chain(&self.general)
            .any(|page| page.path == path && !page.off)
    }

    /// Every page by group, for the search palette.
    pub(super) fn groups(&self) -> Vec<(String, Vec<&MenuPage>)> {
        let general: (String, Vec<&MenuPage>) =
            (text("nav_group_general"), self.general.iter().collect());
        let spaces = self.spaces.iter().map(|space| {
            let pages = space.pages.iter().chain(&space.hidden);
            (space.name.clone(), pages.collect())
        });
        std::iter::once(general)
            .filter(|(_, pages)| !pages.is_empty())
            .chain(spaces)
            .collect()
    }
}

/// Whose menu it is, and on which page.
pub struct Reader<'a> {
    pub guild_id: &'a str,
    /// The page shown, as the Svelte dashboard writes it.
    pub path: &'a str,
    pub state: &'a Overview,
    pub is_admin: bool,
    pub is_bot_admin: bool,
    pub sees_billing: bool,
    pub setup_done: bool,
}

impl Reader<'_> {
    pub fn menu(&self) -> Menu {
        let general = self.pages(GENERAL, |page| match page.path {
            SETUP => !self.setup_done,
            // Whoever has Tickets reads the reviews there.
            TICKET_REVIEWS => self.is_granted(page) && !self.may_view("tickets"),
            _ => true,
        });
        let staff = || ("staff", "nav_group_staff", "message-square", STAFF);
        let mut groups: Vec<(&str, &str, &str, &[Page])> = vec![
            ("moderation", "nav_group_moderation", "users", MODERATION),
            ("security", "nav_group_security", "shield-check", SECURITY),
        ];
        // On a staff server, the staff's tools are what people come for.
        if self.state.is_staff_server {
            groups.insert(0, staff());
        } else {
            groups.extend([
                ("leveling", "nav_group_xp", "trophy", LEVELING),
                ("economy", "nav_group_economy", "coins", ECONOMY),
                ("community", "nav_group_community", "sparkles", COMMUNITY),
                (
                    "communication",
                    "nav_group_communication",
                    "megaphone",
                    COMMUNICATION,
                ),
                staff(),
            ]);
        }
        if self.is_admin {
            groups.extend([
                ("config", "nav_group_config", "settings", CONFIG),
                (
                    "integrations",
                    "nav_group_integrations",
                    "link",
                    INTEGRATIONS,
                ),
            ]);
        }
        let spaces: Vec<Space> = groups
            .into_iter()
            .map(|(key, name, icon, pages)| {
                let (hidden, pages) = self
                    .pages(pages, |page| key != "staff" || self.sees_staff_page(page))
                    .into_iter()
                    .partition::<Vec<_>, _>(|page| page.is_hidden);
                Space {
                    key,
                    name: text(name),
                    icon,
                    current: pages.iter().any(|page| page.current),
                    pages,
                    hidden,
                }
            })
            .filter(|space| !space.pages.is_empty())
            .collect();

        let mut footer = Vec::new();
        if self.sees_billing {
            footer.push(self.shown(&BILLING));
        }
        if self.is_bot_admin {
            footer.push(self.shown(&ADMINISTRATION));
        }
        let by_path: HashMap<&str, &MenuPage> = general
            .iter()
            .chain(
                spaces
                    .iter()
                    .flat_map(|space| space.pages.iter().chain(&space.hidden)),
            )
            .map(|page| (page.path, page))
            .collect();
        let pinned = self
            .state
            .sidebar_favorites
            .iter()
            .filter_map(|path| by_path.get(path.as_str()).copied().cloned())
            .collect();
        Menu {
            pinned,
            general,
            spaces,
            footer,
        }
    }

    fn pages(&self, pages: &[Page], keeps: impl Fn(&Page) -> bool) -> Vec<MenuPage> {
        pages
            .iter()
            .filter(|page| page.feature.is_none_or(|feature| self.may_view(feature)))
            .filter(|page| keeps(page))
            .map(|page| self.shown(page))
            .collect()
    }

    fn shown(&self, page: &Page) -> MenuPage {
        let module = page.feature.and_then(modules::find);
        let name = text(page.name);
        MenuPage {
            pin_label: text_with("nav_favorite", &[("name", &name)]),
            path: page.path,
            href: link_to(self.guild_id, page.path),
            name,
            icon: page.icon,
            is_hidden: page.is_hidden,
            current: page.path == self.path,
            off: module
                .is_some_and(|module| self.state.module_states.get(&module.key) == Some(&false)),
            plan: page.plan.or_else(|| {
                module
                    .is_some_and(|module| !module.is_in(FREE))
                    .then_some(Plan::Plus)
            }),
            pinned: self
                .state
                .sidebar_favorites
                .iter()
                .any(|path| path == page.path),
        }
    }

    /// A section the server says nothing about is open.
    fn may_view(&self, feature: &str) -> bool {
        self.state
            .feature_access
            .get(feature)
            .is_none_or(|rights| rights.can_view)
    }

    /// Open by a rule, not for want of one: a confidential module has none.
    fn is_granted(&self, page: &Page) -> bool {
        page.feature
            .and_then(|feature| self.state.feature_access.get(feature))
            .is_some_and(|rights| rights.can_view)
    }

    fn sees_staff_page(&self, page: &Page) -> bool {
        self.is_admin || page.path == TUTORING || self.is_granted(page)
    }
}
