//! The tabs of a member's file each role of the staff sees, and their order.
//! The first rule that names one of someone's roles is theirs.
use runique::prelude::*;

use super::{Asked, Section, member_file_writes::sent_to};
use crate::formulaires::management_center::MemberFileRule;
use crate::pages::dashboard::shared::{
    form_choices::{self, Choice, SelectOption, keeping},
    member_visit::Visit,
    translated_texts::{text, text_with},
};

/// The tab every file keeps.
const ALWAYS_SHOWN: &str = "resume";
/// The most rules the bot keeps.
const MOST_RULES: usize = 20;
/// `?rule=new`
pub(super) const NEW: &str = "new";

/// The tabs in their usual order (`MEMBER_CASE_TABS` of the bot): their id, name
/// and icon.
const TABS: [(&str, &str, &str); 14] = [
    (ALWAYS_SHOWN, "mcm_tab_summary", "layout-grid"),
    ("identite", "mcm_tab_identity", "user"),
    ("activite", "mcm_tab_activity", "trending-up"),
    ("analytics", "mcm_tab_analytics", "bar-chart-2"),
    ("contenu", "anx_member_content_tab", "message-square"),
    ("messages", "mcm_tab_messages", "message-square"),
    ("logs", "mcm_tab_logs", "history"),
    ("sanctions", "mcm_tab_sanctions", "gavel"),
    ("candidatures", "mcm_tab_candidates", "user-check"),
    ("invites", "mcm_tab_invites", "mail"),
    ("connexions", "mcm_tab_connections", "link"),
    ("linked_accounts", "mcm_tab_linked", "link-2"),
    ("notes", "mcm_tab_notes", "edit-3"),
    ("wellbeing", "wb_tab_label", "heart"),
];

/// `/member-case-layout`, as the bot answers it.
#[derive(Deserialize)]
pub struct Layouts {
    /// Only sent to an administrator.
    pub(super) rules: Option<Vec<LayoutRule>>,
}

/// As it is saved too: always with all the others.
#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct LayoutRule {
    pub(super) name: String,
    pub(super) role_ids: Vec<String>,
    /// The tabs it moves; the others follow in their usual order.
    pub(super) tab_order: Vec<String>,
    pub(super) hidden_tabs: Vec<String>,
}

#[derive(Serialize)]
pub struct MemberFileTabs {
    /// All of them, the new one included, in the order they are tried.
    rules: Vec<RuleRow>,
    opened: Option<Opened>,
    /// `None` once there are as many as the bot keeps.
    new_rule: Option<String>,
    preview: Preview,
}

#[derive(Serialize)]
struct RuleRow {
    #[serde(flatten)]
    rule: LayoutRule,
    href: String,
    summary: String,
    is_opened: bool,
    is_saved: bool,
    up: Option<Move>,
    down: Option<Move>,
}

/// A button that puts a rule before or after its neighbor.
#[derive(Serialize)]
struct Move {
    label: String,
    /// Where it is sent.
    address: String,
}

#[derive(Serialize)]
struct Opened {
    title: String,
    /// Where it is saved.
    address: String,
    roles: Vec<Choice>,
    tabs: Vec<Tab>,
    /// The tabs it moves, as its field holds them.
    tab_order: String,
    /// Where it is taken away; `None` for a new one.
    delete: Option<String>,
}

#[derive(Serialize)]
struct Tab {
    id: &'static str,
    name: String,
    icon: &'static str,
    is_hidden: bool,
    /// Can't be hidden.
    is_locked: bool,
    show: String,
    up: String,
    down: String,
}

#[derive(Serialize)]
struct Preview {
    caption: String,
    roles: Vec<SelectOption>,
    /// The rule opened, to come back to it.
    rule: String,
    /// Follows the form, when no role is picked.
    is_live: bool,
    tabs: Vec<Tab>,
}

impl MemberFileTabs {
    /// `None` for who isn't an administrator.
    pub async fn of(visit: &Visit, layouts: Layouts, asked: &Asked) -> Option<Self> {
        let saved = layouts.rules?;
        let id = visit.guild_id();
        let roles = form_choices::roles(visit).await.unwrap_or_default();
        let address =
            |rule: usize| Section::FicheMembre.opening(id, &[("rule", &rule.to_string())]);

        let has_room = saved.len() < MOST_RULES;
        let is_new = has_room && asked.rule.as_deref() == Some(NEW);
        let mut rules = saved.clone();
        if is_new {
            let number = (saved.len() + 1).to_string();
            rules.push(LayoutRule {
                name: text_with("mcl_rule_default_name", &[("n", &number)]),
                ..Default::default()
            });
        }
        let opened = if is_new {
            Some(saved.len())
        } else {
            let asked = asked.rule.as_deref().and_then(|rule| rule.parse().ok());
            let last = saved.len().checked_sub(1);
            last.map(|last| asked.unwrap_or(0).min(last))
        };
        let moved = |label: &str, change: &str, from: usize, to: Option<usize>| {
            to.filter(|to| from < saved.len() && *to < saved.len())?;
            Some(Move {
                label: text_with(label, &[("name", &saved[from].name)]),
                address: sent_to(id, change, &opened.unwrap_or(0).to_string(), Some(from)),
            })
        };

        Some(Self {
            new_rule: has_room.then(|| Section::FicheMembre.opening(id, &[("rule", NEW)])),
            preview: Preview::of(&rules, opened, &roles, asked),
            opened: opened.map(|at| Opened {
                title: text_with("mcl_editor_label", &[("name", &rules[at].name)]),
                address: if is_new {
                    sent_to(id, "save", NEW, None)
                } else {
                    sent_to(id, "save", &at.to_string(), None)
                },
                roles: {
                    let given: Vec<_> = rules[at].role_ids.iter().cloned().map(Some).collect();
                    keeping(roles.clone(), &given.iter().collect::<Vec<_>>(), "@")
                },
                tabs: tabs_of(Some(&rules[at])),
                tab_order: rules[at].tab_order.join(","),
                delete: (!is_new).then(|| sent_to(id, "delete", &at.to_string(), None)),
            }),
            rules: rules
                .into_iter()
                .enumerate()
                .map(|(at, rule)| RuleRow {
                    href: address(at),
                    summary: text_with(
                        "mcl_rule_summary",
                        &[
                            ("roles", &rule.role_ids.len().to_string()),
                            ("hidden", &rule.hidden_tabs.len().to_string()),
                        ],
                    ),
                    is_opened: opened == Some(at),
                    is_saved: at < saved.len(),
                    up: moved("mcl_rule_up", "up", at, at.checked_sub(1)),
                    down: moved("mcl_rule_down", "down", at, Some(at + 1)),
                    rule,
                })
                .collect(),
        })
    }
}

impl Preview {
    fn of(rules: &[LayoutRule], opened: Option<usize>, roles: &[Choice], asked: &Asked) -> Self {
        let role = roles
            .iter()
            .find(|role| asked.preview.as_ref() == Some(&role.id));
        let (rule, caption) = match role {
            Some(role) => {
                let rule = rules.iter().find(|rule| rule.role_ids.contains(&role.id));
                // The texts put the @ themselves.
                let name = role.name.trim_start_matches('@');
                let caption = match rule {
                    Some(rule) => text_with(
                        "mcl_preview_role_rule",
                        &[("role", name), ("rule", &rule.name)],
                    ),
                    None => text_with("mcl_preview_role_none", &[("role", name)]),
                };
                (rule, caption)
            }
            None => {
                let rule = opened.map(|at| &rules[at]);
                let caption = match rule {
                    Some(rule) => text_with("mcl_preview_selected", &[("rule", &rule.name)]),
                    None => text("mcl_preview_default"),
                };
                (rule, caption)
            }
        };
        let picked = role.map(|role| role.id.as_str());
        Self {
            caption,
            roles: std::iter::once(SelectOption::of(
                "",
                "mcl_preview_as_rule",
                picked.is_none(),
            ))
            .chain(roles.iter().map(|role| SelectOption {
                value: role.id.clone(),
                label: role.name.clone(),
                picked: picked == Some(role.id.as_str()),
            }))
            .collect(),
            rule: asked.rule.clone().unwrap_or_default(),
            is_live: role.is_none() && opened.is_some(),
            tabs: tabs_of(rule),
        }
    }
}

/// Every tab, in the order of `rule`: those it ranks, then the others.
fn tabs_of(rule: Option<&LayoutRule>) -> Vec<Tab> {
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
    pub(super) fn take(&mut self, sent: &MemberFileRule) {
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
