//! The pages opened without the browser loading them, by `static/js/shared/show_part.js`.
//! Their scripts stop when they are left (`onPage` of `page_visits.js`): one that isn't
//! here yet is loaded whole, to and from the others.
use std::sync::LazyLock;

use super::page_tabs::tabs_of;

/// As the menu writes their address.
const PAGES: &[&str] = &[
    "/",
    "/analytics",
    "/modules",
    "/notifications",
    "/social-networks",
    "/staff-management",
    "/evaluations",
    "/recruitment",
    "/tutoring",
    "/doing-lists",
    "/planning",
    "/tickets",
];

/// Those which have others under them, besides tabs.
const WITH_MORE: &[&str] = &["/tutoring", "/doing-lists"];

/// `/analytics/*` stands for the tabs of a page.
pub(super) fn in_place_pages() -> &'static [String] {
    static LISTED: LazyLock<Vec<String>> = LazyLock::new(|| {
        let tabbed = PAGES
            .iter()
            .filter(|page| WITH_MORE.contains(page) || !tabs_of(page).is_empty());
        PAGES
            .iter()
            .map(ToString::to_string)
            .chain(tabbed.map(|page| format!("{page}/*")))
            .collect()
    });
    &LISTED
}
