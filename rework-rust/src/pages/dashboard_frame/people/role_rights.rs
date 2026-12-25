//! What each role may do in a section, for the page of this section to change it.
//! The management centre shows them for all the sections.
use runique::prelude::*;

use crate::visit::{member_visit::Visit, server_choices};
use guild_core::notifications::feature_settings;
use tools::{
    answers::route_answers::read_answer,
    forms::form_choices::{Choice, with_missing_choices},
    writing::translated_texts::{Texts, text, text_with, texts},
};

/// Their name in a rule, and their label.
const RIGHTS: [(&str, &str); 4] = [
    ("canView", "rp_perm_view"),
    ("canModerate", "rp_perm_moderate"),
    ("canConfigure", "rp_perm_configure"),
    ("canDelete", "rp_perm_delete"),
];

const TEXTS: &[&str] = &[
    "rp_add_role",
    "rp_delete_rule_title",
    "rp_desc",
    "rp_empty_state",
    "rp_save_permissions",
    "rp_select_role_placeholder",
    "rp_title",
];

/// `/notifications/features`, as the bot answers it.
#[derive(Deserialize)]
struct Answer {
    features: Vec<Feature>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Feature {
    feature_key: String,
    #[serde(default)]
    role_access_by_role: Vec<Rule>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Rule {
    role_id: String,
    #[serde(default)]
    can_view: bool,
    #[serde(default)]
    can_moderate: bool,
    #[serde(default)]
    can_configure: bool,
    #[serde(default)]
    can_delete: bool,
}

/// As `components/forms/role_rights.html` takes it.
#[derive(Serialize)]
pub struct RoleRights {
    writes: String,
    count: Option<String>,
    roles: Vec<Choice>,
    rows: Vec<Row>,
    /// What a role just added may do.
    new: Vec<Right>,
    text: Texts,
}

#[derive(Serialize)]
struct Row {
    role: String,
    rights: Vec<Right>,
}

#[derive(Serialize)]
struct Right {
    name: &'static str,
    label: String,
    is_on: bool,
}

impl RoleRights {
    /// Those of `section`; `None` when the bot doesn't know it, or doesn't answer.
    pub async fn ask(visit: &Visit, section: &str) -> Option<Self> {
        let (answer, roles) = tokio::join!(
            read_answer::<Answer>(feature_settings::read(visit.engine(), visit.member.clone())),
            server_choices::roles(visit),
        );
        let feature = answer?
            .features
            .into_iter()
            .find(|feature| feature.feature_key == section)?;
        let rules = feature.role_access_by_role;
        let saved: Vec<_> = rules
            .iter()
            .map(|rule| Some(rule.role_id.clone()))
            .collect();
        Some(Self {
            writes: format!(
                "PUT /api/dashboard/guilds/{}/management/features/{section}/role-access",
                visit.guild_id()
            ),
            count: (!rules.is_empty()).then(|| {
                text_with(
                    "rp_configured_count",
                    &[("count", &rules.len().to_string())],
                )
            }),
            roles: with_missing_choices(
                roles.unwrap_or_default(),
                &saved.iter().collect::<Vec<_>>(),
                "@",
            ),
            rows: rules
                .into_iter()
                .map(|rule| Row {
                    rights: rights([
                        rule.can_view,
                        rule.can_moderate,
                        rule.can_configure,
                        rule.can_delete,
                    ]),
                    role: rule.role_id,
                })
                .collect(),
            new: rights([true, false, false, false]),
            text: texts(TEXTS),
        })
    }
}

fn rights(values: [bool; RIGHTS.len()]) -> Vec<Right> {
    RIGHTS
        .into_iter()
        .zip(values)
        .map(|((name, label), is_on)| Right {
            name,
            label: text(label),
            is_on,
        })
        .collect()
}
