//! The pages opened from another one, which the menu doesn't have: the link back above
//! their title, and on a phone the arrow of the top bar.
use runique::prelude::Serialize;

use tools::{
    page::page_links::link_to,
    writing::translated_texts::{text, text_with},
};

/// What an address starts with, the name of its page, the page it goes back to and
/// the name of that one.
const OPENED: [(&str, &str, &str, &str); 4] = [
    ("/events/edit/", "bc_edit", "/events", "bc_events"),
    ("/events/control/", "bc_supervise", "/events", "bc_events"),
    (
        "/invitations/",
        "bc_detail",
        "/invitations",
        "bc_invitations",
    ),
    ("/profile/", "bc_profile", "/members", "bc_members"),
];

#[derive(Serialize)]
pub struct ParentPage {
    href: String,
    label: String,
    /// That of the page opened from it.
    #[serde(skip)]
    pub(super) opened: String,
}

impl ParentPage {
    /// That of the page `path`, without its server.
    pub(super) fn of(guild_id: &str, path: &str) -> Option<Self> {
        let (id, (_, opened, parent, name)) = OPENED.into_iter().find_map(|page| {
            let rest = path.strip_prefix(page.0)?;
            (!rest.is_empty()).then_some((rest, page))
        })?;
        Some(Self {
            href: link_to(guild_id, parent),
            label: text_with("nav_back_to", &[("page", &text(name))]),
            opened: text_with(opened, &[("id", id)]),
        })
    }
}
