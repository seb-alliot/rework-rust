//! What each role of the staff and each MCP key may do, by section or by holder.
//! `access_rights.js` writes the rules of the sections that changed.
use std::collections::BTreeMap;

use runique::prelude::serde_json;
use runique::prelude::*;

use super::{
    Asked, Section,
    answer::{Feature, McpKey, Roles, Rule},
    feature_groups::{self, Group},
};
use crate::pages::dashboard::{
    layout::page_frame::ModuleState,
    shared::{
        measures::PageTab,
        translated_texts::{text, text_with},
    },
};

/// The view by role, in the address.
const BY_ROLE: &str = "role";

/// What Discord gives a role without a color.
const NO_COLOR: &str = "#000000";

/// The rights: their name in a rule, their label, what they open and their icon.
const RIGHTS: [(&str, &str, &str, &str); 4] = [
    ("canView", "ma_perm_view", "ma_perm_view_desc", "eye"),
    (
        "canModerate",
        "ma_perm_moderate",
        "ma_perm_moderate_desc",
        "gavel",
    ),
    (
        "canConfigure",
        "ma_perm_configure",
        "ma_perm_configure_desc",
        "settings",
    ),
    (
        "canDelete",
        "ma_perm_delete",
        "ma_perm_delete_desc",
        "trash",
    ),
];

#[derive(Serialize)]
pub struct AccessRights {
    views: Vec<PageTab>,
    is_by_role: bool,
    has_holders: bool,
    roles_count: String,
    rights: Vec<Right>,
    /// By section.
    groups: Vec<Group<SectionRow>>,
    /// By role.
    holders: Vec<HolderRow>,
}

#[derive(Serialize)]
struct Right {
    name: &'static str,
    label: String,
    description: String,
    icon: &'static str,
}

#[derive(Serialize)]
struct SectionRow {
    name: String,
    is_on: bool,
    is_restricted: bool,
    href: String,
    hint: Option<String>,
    /// For the section that is opened: the roles, then the keys.
    forms: Vec<RightsForm>,
}

#[derive(Serialize)]
struct HolderRow {
    holder: Holder,
    ruled: Option<String>,
    href: String,
    hint: Option<String>,
    form: Option<RightsForm>,
    /// The roles that may receive the rights of this one.
    copies: Vec<Holder>,
}

/// A role or an MCP key.
#[derive(Clone, Serialize)]
struct Holder {
    id: String,
    name: String,
    color: Option<String>,
    is_key: bool,
}

/// The rules of one section, or of one holder.
#[derive(Serialize)]
struct RightsForm {
    /// `PUT`, the section in place of `{feature}`.
    address: String,
    /// The list the bot reads, and what names the holder in its rules.
    list: &'static str,
    holder: &'static str,
    column: String,
    hint: Option<String>,
    /// By section, those that don't show in the rows included: they are saved
    /// as a whole.
    rules: String,
    groups: Vec<Group<RightsRow>>,
}

#[derive(Serialize)]
struct RightsRow {
    feature: String,
    holder: Holder,
    label: String,
    has_rule: bool,
    granted: usize,
    /// In the order of `RIGHTS`.
    values: [bool; RIGHTS.len()],
}

struct Matrix<'a> {
    guild_id: &'a str,
    features: &'a [Feature],
    modules: &'a [ModuleState],
    asked: &'a Asked,
    roles: Vec<Holder>,
    keys: Vec<Holder>,
}

impl AccessRights {
    pub fn of(
        guild_id: &str,
        features: &[Feature],
        modules: &[ModuleState],
        roles: Roles,
        keys: Vec<McpKey>,
        asked: &Asked,
    ) -> Self {
        let is_by_role = asked.view == BY_ROLE;
        let matrix = Matrix {
            guild_id,
            features,
            modules,
            asked,
            roles: roles
                .discord_roles
                .into_iter()
                .filter(|role| roles.staff_role_ids.contains(&role.id))
                .map(|role| Holder {
                    id: role.id,
                    name: role.name,
                    color: Some(role.color).filter(|color| !color.is_empty() && color != NO_COLOR),
                    is_key: false,
                })
                .collect(),
            keys: keys
                .into_iter()
                .map(|key| Holder {
                    id: key.id,
                    name: key.name,
                    color: None,
                    is_key: true,
                })
                .collect(),
        };
        let view = |label: &str, view: &str, active| PageTab {
            label: text(label),
            icon: "",
            href: Section::Acces.opening(guild_id, &[("view", view), ("q", &asked.q)]),
            active,
        };
        Self {
            views: vec![
                view("ma_view_by_module", "", !is_by_role),
                view("ma_view_by_role", BY_ROLE, is_by_role),
            ],
            is_by_role,
            has_holders: !(matrix.roles.is_empty() && matrix.keys.is_empty()),
            roles_count: text_with(
                "ma_roles_loaded",
                &[("count", &matrix.roles.len().to_string())],
            ),
            rights: RIGHTS
                .iter()
                .map(|(name, label, description, icon)| Right {
                    name,
                    label: text(label),
                    description: text(description),
                    icon,
                })
                .collect(),
            groups: if is_by_role {
                Vec::new()
            } else {
                matrix.by_section()
            },
            holders: if is_by_role {
                matrix.by_holder()
            } else {
                Vec::new()
            },
        }
    }
}

impl Matrix<'_> {
    fn by_section(&self) -> Vec<Group<SectionRow>> {
        feature_groups::grouped(self.features, self.modules, &self.asked.q, |feature| {
            let key = &feature.feature_key;
            let is_opened = self.asked.feature.as_ref() == Some(key);
            let is_restricted = !feature.role_access_by_role.is_empty();
            SectionRow {
                name: feature_groups::title_of(feature, self.modules),
                is_on: feature_groups::is_on(feature, self.modules),
                is_restricted,
                href: Section::Acces.opening(
                    self.guild_id,
                    &[
                        ("q", &self.asked.q),
                        ("feature", if is_opened { "" } else { key }),
                    ],
                ),
                hint: is_opened.then(|| {
                    text(if is_restricted {
                        "ma_hint_restricted"
                    } else {
                        "ma_hint_open"
                    })
                }),
                forms: if is_opened {
                    [&self.roles, &self.keys]
                        .into_iter()
                        .filter(|holders| !holders.is_empty())
                        .map(|holders| self.form_of_section(feature, holders))
                        .collect()
                } else {
                    Vec::new()
                },
            }
        })
    }

    fn by_holder(&self) -> Vec<HolderRow> {
        self.roles
            .iter()
            .chain(&self.keys)
            .map(|holder| {
                let is_opened = self.asked.holder.as_ref() == Some(&holder.id);
                let ruled = self
                    .features
                    .iter()
                    .filter(|feature| holder.rule_in(feature).is_some())
                    .count();
                HolderRow {
                    ruled: (ruled > 0).then(|| {
                        text_with("ma_role_ruled_count", &[("count", &ruled.to_string())])
                    }),
                    href: Section::Acces.opening(
                        self.guild_id,
                        &[
                            ("view", BY_ROLE),
                            ("q", &self.asked.q),
                            ("holder", if is_opened { "" } else { &holder.id }),
                        ],
                    ),
                    hint: is_opened.then(|| {
                        text(if holder.is_key {
                            "ma_key_hint"
                        } else {
                            "ma_role_hint"
                        })
                    }),
                    form: is_opened.then(|| self.form_of_holder(holder)),
                    copies: if is_opened && !holder.is_key {
                        let others = self.roles.iter().filter(|role| role.id != holder.id);
                        others.cloned().collect()
                    } else {
                        Vec::new()
                    },
                    holder: holder.clone(),
                }
            })
            .collect()
    }

    fn form_of_section(&self, feature: &Feature, holders: &[Holder]) -> RightsForm {
        let is_of_keys = holders.iter().any(|holder| holder.is_key);
        RightsForm {
            hint: is_of_keys.then(|| text("ma_key_hint")),
            column: text("ma_col_role"),
            groups: vec![Group::untitled(
                holders
                    .iter()
                    .map(|holder| RightsRow::of(feature, holder, holder.name.clone()))
                    .collect(),
            )],
            ..self.form(std::slice::from_ref(feature), is_of_keys)
        }
    }

    fn form_of_holder(&self, holder: &Holder) -> RightsForm {
        RightsForm {
            column: text("ma_col_module"),
            groups: feature_groups::grouped(
                self.features,
                self.modules,
                &self.asked.q,
                |feature| {
                    RightsRow::of(
                        feature,
                        holder,
                        feature_groups::title_of(feature, self.modules),
                    )
                },
            ),
            ..self.form(self.features, holder.is_key)
        }
    }

    /// A form that writes the rules of `features`, without its rows.
    fn form(&self, features: &[Feature], is_of_keys: bool) -> RightsForm {
        let (route, list, holder) = if is_of_keys {
            ("key-access", "keyAccessConfigs", "keyId")
        } else {
            ("role-access", "roleAccessConfigs", "roleId")
        };
        let rules: BTreeMap<_, _> = features
            .iter()
            .map(|feature| (&feature.feature_key, rules_of(feature, is_of_keys)))
            .collect();
        RightsForm {
            address: format!(
                "/api/dashboard/guilds/{}/management/features/{{feature}}/{route}",
                self.guild_id
            ),
            list,
            holder,
            column: String::new(),
            hint: None,
            rules: serde_json::to_string(&rules).unwrap_or_default(),
            groups: Vec::new(),
        }
    }
}

fn rules_of(feature: &Feature, of_keys: bool) -> &[Rule] {
    if of_keys {
        &feature.key_access
    } else {
        &feature.role_access_by_role
    }
}

impl Holder {
    fn rule_in<'a>(&self, feature: &'a Feature) -> Option<&'a Rule> {
        rules_of(feature, self.is_key)
            .iter()
            .find(|rule| rule.is_of(&self.id))
    }
}

impl RightsRow {
    fn of(feature: &Feature, holder: &Holder, label: String) -> Self {
        let rule = holder.rule_in(feature);
        let values = rule.map_or([false; RIGHTS.len()], |rule| {
            [
                rule.can_view,
                rule.can_moderate,
                rule.can_configure,
                rule.can_delete,
            ]
        });
        Self {
            feature: feature.feature_key.clone(),
            holder: holder.clone(),
            label,
            has_rule: rule.is_some(),
            granted: values.iter().filter(|granted| **granted).count(),
            values,
        }
    }
}
