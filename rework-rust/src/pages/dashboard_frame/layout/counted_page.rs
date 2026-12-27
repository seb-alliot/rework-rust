//! What the statistics of use (`src/telemetry`) call a page: one of the menu, the tab
//! open in it, and its module. Never an address, which may hold a member or a channel.
use runique::prelude::Serialize;

use super::{page_tabs::tabs_of, side_menu::Declared};

/// Read by `page_usage.js`.
#[derive(Serialize)]
pub struct CountedPage {
    page: &'static str,
    feature: &'static str,
    /// What may follow the page in its address: the rest is never sent.
    tabs: Vec<&'static str>,
}

impl CountedPage {
    pub(super) fn of(page: Declared) -> Self {
        Self {
            page: page.path,
            feature: page.feature.unwrap_or_default(),
            tabs: tabs_of(page.path).iter().map(|tab| tab.id).collect(),
        }
    }
}
