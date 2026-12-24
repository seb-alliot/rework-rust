//! What each role of the staff and each MCP key may do, by section or by holder.
//! `access_rights.js` follows the boxes; `AccessRules` writes what changed.
mod matrix;

use runique::prelude::*;

use super::{
    Asked, Section,
    answer::{Feature, McpKey, Roles, Rule},
    feature_groups::Group,
};
use formulaires::management_center::RIGHTS;
use matrix::{Matrix, RightsForm, rules_of};
use pages_core::dashboard::{
    layout::page_frame::ModuleState,
    shared::{
        figures::measures::PageTab,
        writing::translated_texts::{text, text_with},
    },
};

/// The view by role, in the address.
const BY_ROLE: &str = "role";

/// What Discord gives a role without a color.
const NO_COLOR: &str = "#000000";

/// The texts of `RIGHTS`: their label, what they open and their icon.
const SHOWN_RIGHTS: [(&str, &str, &str); RIGHTS.len()] = [
    ("ma_perm_view", "ma_perm_view_desc", "eye"),
    ("ma_perm_moderate", "ma_perm_moderate_desc", "gavel"),
    ("ma_perm_configure", "ma_perm_configure_desc", "settings"),
    ("ma_perm_delete", "ma_perm_delete_desc", "trash"),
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
                .into_iter()
                .zip(SHOWN_RIGHTS)
                .map(|(name, (label, description, icon))| Right {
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

impl Holder {
    fn rule_in<'a>(&self, feature: &'a Feature) -> Option<&'a Rule> {
        rules_of(feature, self.is_key)
            .iter()
            .find(|rule| rule.is_of(&self.id))
    }
}
