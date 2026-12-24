//! The rights by section or by holder.
use runique::prelude::*;

use super::{BY_ROLE, Holder, HolderRow, SectionRow};
use crate::{
    Asked, Section,
    answer::{Feature, Rule},
    feature_groups::{self, Group},
};
use formulaires::management_center::{Holders, RIGHTS};
use pages_core::dashboard::{
    layout::page_frame::ModuleState,
    shared::writing::translated_texts::{text, text_with},
};

/// The rules of one section, or of one holder.
#[derive(Serialize)]
pub(super) struct RightsForm {
    /// Whose they are, as `AccessRules` reads it.
    holders: &'static str,
    column: String,
    hint: Option<String>,
    groups: Vec<Group<RightsRow>>,
}

#[derive(Serialize)]
struct RightsRow {
    /// `{section}:{holder}`
    key: String,
    holder: Holder,
    label: String,
    has_rule: bool,
    granted: usize,
    /// In the order of `RIGHTS`.
    values: [bool; RIGHTS.len()],
}

pub(super) struct Matrix<'a> {
    pub(super) guild_id: &'a str,
    pub(super) features: &'a [Feature],
    pub(super) modules: &'a [ModuleState],
    pub(super) asked: &'a Asked,
    pub(super) roles: Vec<Holder>,
    pub(super) keys: Vec<Holder>,
}

impl Matrix<'_> {
    pub(super) fn by_section(&self) -> Vec<Group<SectionRow>> {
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

    pub(super) fn by_holder(&self) -> Vec<HolderRow> {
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
            holders: holders_of(is_of_keys).name(),
            column: text("ma_col_role"),
            groups: vec![Group::untitled(
                holders
                    .iter()
                    .map(|holder| RightsRow::of(feature, holder, holder.name.clone()))
                    .collect(),
            )],
        }
    }

    fn form_of_holder(&self, holder: &Holder) -> RightsForm {
        RightsForm {
            hint: None,
            holders: holders_of(holder.is_key).name(),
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
        }
    }
}

fn holders_of(are_keys: bool) -> Holders {
    if are_keys {
        Holders::Keys
    } else {
        Holders::Roles
    }
}

pub(super) fn rules_of(feature: &Feature, of_keys: bool) -> &[Rule] {
    if of_keys {
        &feature.key_access
    } else {
        &feature.role_access_by_role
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
            key: format!("{}:{}", feature.feature_key, holder.id),
            holder: holder.clone(),
            label,
            has_rule: rule.is_some(),
            granted: values.iter().filter(|granted| **granted).count(),
            values,
        }
    }
}
