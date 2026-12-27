//! The dashboard's menu: every page, and who sees it. As `pages.ts` and
//! `navigation.svelte.ts` of the Svelte dashboard.
mod declared_pages;

use std::borrow::Cow;

use runique::prelude::{HashMap, Serialize};

use crate::layout::page_frame::Overview;
use declared_pages::{
    ADMINISTRATION, BILLING, COMMUNICATION, COMMUNITY, CONFIG, ECONOMY, GENERAL, INTEGRATIONS,
    LEVELING, MODERATION, Page, Plan, SECURITY, SETUP, STAFF, STUDIO, TICKET_REVIEWS, TUTORING,
};
use guild_core::modules::{self, plan::FREE};
use tools::{
    page::page_links::{is_under, link_to},
    writing::translated_texts::{text, text_with},
};

/// A page as the menu declares it, whoever sees it.
#[derive(Clone, Copy)]
pub struct Declared {
    pub path: &'static str,
    /// The key of its text.
    pub name: &'static str,
    pub feature: Option<&'static str>,
    /// Still tried out: its title says so.
    pub is_beta: bool,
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
        STUDIO,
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
        is_beta: page.is_beta,
    })
}

/// The pages no menu has.
const BESIDE_MENU: [Declared; 2] = [
    Declared {
        path: "/profile",
        name: "bc_profile",
        feature: None,
        is_beta: false,
    },
    Declared {
        path: "/userSettings",
        name: "nav_user_settings",
        feature: None,
        is_beta: false,
    },
];

/// The page `path` is, or is under: the longest one wins.
pub(super) fn page_over(path: &str) -> Option<Declared> {
    declared()
        .chain(BESIDE_MENU)
        .filter(|page| path == page.path || (page.path != "/" && is_under(path, page.path)))
        .max_by_key(|page| page.path.len())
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
    /// Those only a search finds: the palette's, or the phone's.
    hidden: Vec<MenuPage>,
}

#[derive(Serialize)]
pub struct Menu {
    pinned: Vec<MenuPage>,
    general: Vec<MenuPage>,
    spaces: Vec<Space>,
    footer: Vec<MenuPage>,
}

/// The name of a group and its pages.
pub(super) type Group<'a> = (Cow<'a, str>, Vec<&'a MenuPage>);

impl Menu {
    /// Whether the member sees the page `path` and its module runs.
    pub fn has_open(&self, path: &str) -> bool {
        self.spaces
            .iter()
            .flat_map(|space| &space.pages)
            .chain(&self.general)
            .any(|page| page.path == path && !page.off)
    }

    /// Every page by group, for a search.
    pub(super) fn groups(&self) -> Vec<Group<'_>> {
        let general: Group<'_> = (
            Cow::Owned(text("nav_group_general")),
            self.general.iter().collect(),
        );
        let spaces = self.spaces.iter().map(|space| {
            let pages = space.pages.iter().chain(&space.hidden);
            (Cow::Borrowed(space.name.as_str()), pages.collect())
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
                ("studio", "nav_group_studio", "palette", STUDIO),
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
            .filter(|page| !page.is_admin_only || self.is_admin)
            .filter(|page| keeps(page))
            .map(|page| self.shown(page))
            .collect()
    }

    fn shown(&self, page: &Page) -> MenuPage {
        let module = page.feature.and_then(modules::find);
        let name = text(page.name);
        let favorites = &self.state.sidebar_favorites;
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
            pinned: favorites.iter().any(|path| path == page.path),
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
