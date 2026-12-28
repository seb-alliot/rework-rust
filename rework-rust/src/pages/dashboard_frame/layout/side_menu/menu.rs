//! The menu once worked out for whoever reads it.
use std::borrow::Cow;

use runique::prelude::Serialize;

use super::declared_pages::Plan;
use tools::writing::translated_texts::text;

/// A line of the menu.
#[derive(Clone, Serialize)]
pub struct MenuPage {
    /// Its address in the Svelte dashboard, which the favourites are kept by.
    pub(in crate::layout) path: &'static str,
    pub(in crate::layout) href: String,
    pub(in crate::layout) name: String,
    pub(in crate::layout) icon: &'static str,
    #[serde(skip)]
    pub(super) is_hidden: bool,
    pub(super) current: bool,
    /// Its module is off: the page offers to turn it back on.
    pub(super) off: bool,
    pub(super) plan: Option<Plan>,
    pub(super) pinned: bool,
    pub(super) pin_label: String,
}

/// A group of pages, closed unless the page shown is in it.
#[derive(Serialize)]
pub struct Space {
    pub(super) key: &'static str,
    pub(super) name: String,
    pub(super) icon: &'static str,
    pub(super) current: bool,
    pub(super) pages: Vec<MenuPage>,
    /// Those only a search finds: the palette's, or the phone's.
    pub(super) hidden: Vec<MenuPage>,
}

#[derive(Serialize)]
pub struct Menu {
    pub(super) pinned: Vec<MenuPage>,
    pub(super) general: Vec<MenuPage>,
    pub(super) spaces: Vec<Space>,
    pub(super) footer: Vec<MenuPage>,
}

/// The name of a group and its pages.
pub(in crate::layout) type Group<'a> = (Cow<'a, str>, Vec<&'a MenuPage>);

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
    pub(in crate::layout) fn groups(&self) -> Vec<Group<'_>> {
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
