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
    /// The question, then what its button says and its tone, as
    /// `declared_actions.js` reads them.
    pub confirms: String,
    pub confirm_label: String,
    pub tone: &'static str,
    pub goes_to: String,
    /// What the page's script does: `data-does` on the item.
    pub step: &'static str,
}
