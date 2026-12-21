//! What a menu of the page holds.
use runique::prelude::Serialize;

/// As `components/actions/menu.html` takes it.
#[derive(Default, Serialize)]
pub struct MenuItem {
    pub label: String,
    pub description: String,
    pub icon: &'static str,
    pub href: String,
    pub opens_new: bool,
    pub opens: &'static str,
    pub writes: String,
    pub body: String,
    pub confirms: String,
    pub goes_to: String,
    /// What the page's script does: `data-does` on the item.
    pub step: &'static str,
}
