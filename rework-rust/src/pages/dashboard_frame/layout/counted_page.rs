//! What the statistics of use (`src/telemetry`) call a page: one of the menu, the tab
//! open in it, and its module. Never an address, which may hold a member or a channel.
use runique::prelude::Serialize;

use super::{page_tabs::tabs_of, side_menu::declared};

/// Those no menu has.
const BESIDE_MENU: [&str; 2] = ["/profile", "/userSettings"];

/// Read by `page_usage.js`.
#[derive(Serialize)]
pub struct CountedPage {
    page: &'static str,
    feature: &'static str,
    /// What may follow the page in its address: the rest is never sent.
    tabs: Vec<&'static str>,
}

impl CountedPage {
    /// The page `path` is, or is under: the longest one wins.
    pub(super) fn of(path: &str) -> Option<Self> {
        let beside = BESIDE_MENU.into_iter().map(|page| (page, ""));
        let (page, feature) = declared()
            .map(|page| (page.path, page.feature.unwrap_or_default()))
            .chain(beside)
            .filter(|(page, _)| is_under(path, page))
            .max_by_key(|(page, _)| page.len())?;
        Some(Self {
            page,
            feature,
            tabs: tabs_of(page).iter().map(|tab| tab.id).collect(),
        })
    }
}

fn is_under(path: &str, page: &str) -> bool {
    path.strip_prefix(page)
        .is_some_and(|rest| rest.is_empty() || (page != "/" && rest.starts_with('/')))
}
