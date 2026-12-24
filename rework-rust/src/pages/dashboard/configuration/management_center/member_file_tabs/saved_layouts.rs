//! The tabs each role sees, as they are kept.
use runique::prelude::*;

use super::{ALWAYS_SHOWN, TABS, Tab};
use formulaires::management_center::MemberFileRule;
use pages_core::dashboard::shared::writing::translated_texts::{text, text_with};

/// `/member-case-layout`, as the bot answers it.
#[derive(Deserialize)]
pub struct Layouts {
    /// Only sent to an administrator.
    pub(crate) rules: Option<Vec<LayoutRule>>,
}

/// As it is saved too: always with all the others.
#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct LayoutRule {
    pub(crate) name: String,
    pub(crate) role_ids: Vec<String>,
    /// The tabs it moves; the others follow in their usual order.
    pub(crate) tab_order: Vec<String>,
    pub(crate) hidden_tabs: Vec<String>,
}

/// Every tab, in the order of `rule`: those it ranks, then the others.
pub(super) fn tabs_of(rule: Option<&LayoutRule>) -> Vec<Tab> {
    let rank = |id: &str| {
        let place = rule.and_then(|rule| rule.tab_order.iter().position(|tab| tab == id));
        place.unwrap_or(usize::MAX)
    };
    let mut ordered = TABS;
    ordered.sort_by_key(|(id, ..)| rank(id));
    ordered
        .into_iter()
        .map(|(id, name, icon)| {
            let name = text(name);
            let is_locked = id == ALWAYS_SHOWN;
            let named = |label: &str| text_with(label, &[("name", &name)]);
            Tab {
                id,
                icon,
                is_hidden: !is_locked
                    && rule.is_some_and(|rule| rule.hidden_tabs.iter().any(|tab| tab == id)),
                is_locked,
                show: named("mcl_tab_show"),
                up: named("mcl_tab_up"),
                down: named("mcl_tab_down"),
                name,
            }
        })
        .collect()
}

impl LayoutRule {
    /// What was sent for this rule.
    pub(crate) fn take(&mut self, sent: &MemberFileRule) {
        self.name = sent.rule_name();
        self.role_ids = sent.role_ids();
        self.tab_order = sent.tab_order();
        let shown = sent.shown_tabs();
        // What this page doesn't list stays hidden.
        self.hidden_tabs
            .retain(|tab| !TABS.iter().any(|(id, ..)| tab == id));
        let hidden = TABS
            .iter()
            .map(|(id, ..)| (*id).to_string())
            .filter(|tab| tab != ALWAYS_SHOWN && !shown.contains(tab));
        self.hidden_tabs.extend(hidden);
        if let Some((tab, goes_up)) = sent.moved_tab() {
            self.move_tab(&tab, goes_up);
        }
    }

    fn move_tab(&mut self, tab: &str, goes_up: bool) {
        let mut order: Vec<_> = tabs_of(Some(self))
            .into_iter()
            .map(|tab| tab.id.to_string())
            .collect();
        let Some(from) = order.iter().position(|id| id == tab) else {
            return;
        };
        let to = if goes_up {
            from.checked_sub(1)
        } else {
            Some(from + 1).filter(|to| *to < order.len())
        };
        if let Some(to) = to {
            order.swap(from, to);
            self.tab_order = order;
        }
    }
}
