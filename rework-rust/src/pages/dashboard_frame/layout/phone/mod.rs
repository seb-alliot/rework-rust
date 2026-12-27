//! The frame of a phone, in place of the menu and of the top bar: a bar above with the
//! server and the account, one below with the member's shortcuts, and what they open
//! (`sheets`).
pub mod sheets;

use runique::prelude::Serialize;

use super::{parent_page::ParentPage, side_menu::Declared};
use tools::writing::translated_texts::text;

/// What `components/dashboard/phone/` shows on every page.
#[derive(Serialize)]
pub struct PhoneBar {
    /// The page shown, as the menu writes its address.
    path: String,
    title: String,
}

impl PhoneBar {
    /// `page`: the one of the menu that `path` is under.
    pub(super) fn of(path: &str, parent: Option<&ParentPage>, page: Option<Declared>) -> Self {
        Self {
            path: path.to_string(),
            title: match (parent, page) {
                (Some(parent), _) => parent.opened.clone(),
                (None, Some(page)) => text(page.name),
                (None, None) => written_out(path),
            },
        }
    }
}

/// For a page without a name: `/channel-sheet/12` is "Channel sheet".
fn written_out(path: &str) -> String {
    let first = path.split('/').find(|part| !part.is_empty());
    let words = first.unwrap_or_default().replace('-', " ");
    let mut letters = words.chars();
    match letters.next() {
        Some(first) => first.to_uppercase().chain(letters).collect(),
        None => String::new(),
    }
}
