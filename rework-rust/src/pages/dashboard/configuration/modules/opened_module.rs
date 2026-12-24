//! The module being read.
use runique::prelude::*;

use super::{
    Status,
    catalog::{Catalog, Row, description_of, name_of},
};
use pages_core::dashboard::{
    layout::page_frame::ModuleState,
    shared::{
        page::page_links::link_to,
        writing::translated_texts::{text, text_with},
    },
};

/// The module whose name was clicked.
#[derive(Serialize)]
pub(super) struct Opened {
    #[serde(flatten)]
    row: Row,
    key: String,
    description: String,
    pub(super) state: String,
    state_detail: String,
    requires: Vec<Linked>,
    pub(super) dependents: Vec<Linked>,
    /// Where the rights of its roles are set, for who may.
    rights: Option<String>,
}

#[derive(Serialize)]
pub(super) struct Linked {
    name: String,
    href: String,
    is_on: bool,
}

impl Catalog<'_> {
    pub(super) fn open(&self, key: &str) -> Option<Opened> {
        let module = self.find(key)?;
        let row = self.row(module);
        let linked = |keys: &[String]| {
            keys.iter()
                .map(|key| Linked {
                    name: name_of(key),
                    href: self.address(&self.asked.status, key),
                    is_on: self.find(key).is_some_and(ModuleState::is_on),
                })
                .collect()
        };
        let (state, state_detail) = match (&row.plan, Status::of(module)) {
            (Some(plan), _) => (
                text_with("mc_state_plan", &[("plan", plan)]),
                text("mc_state_plan_desc"),
            ),
            _ if module.is_fixed => (text("mc_state_always_active"), text("mc_state_core_desc")),
            (_, Status::Blocked) => (text("mc_state_inactive"), waits_for(module)),
            _ if module.is_on() => (text("mc_state_active"), text("mc_state_active_desc")),
            _ => (text("mc_state_inactive"), text("mc_state_inactive_desc")),
        };
        Some(Opened {
            key: module.id.clone(),
            description: description_of(&module.id),
            state,
            state_detail,
            requires: linked(&module.requires),
            dependents: linked(&module.dependents),
            rights: (self.is_admin && !module.is_fixed).then(|| {
                let rights = format!("/management/acces?feature={}", module.id);
                link_to(self.guild_id, &rights)
            }),
            row,
        })
    }
}

pub(super) fn waits_for(module: &ModuleState) -> String {
    let names: Vec<_> = module.blocked_by.iter().map(|key| name_of(key)).collect();
    text_with("mc_state_blocked_desc", &[("list", &names.join(", "))])
}

/// The names of the plans aren't translated.
pub(super) fn plan_name(module: &ModuleState) -> String {
    match module.required_plan.as_deref() {
        None | Some("") => text("mc_plan_paid"),
        Some("CUSTOM") => text("mc_plan_custom"),
        Some(plan) => {
            let mut letters = plan.chars();
            letters
                .next()
                .into_iter()
                .chain(letters.flat_map(char::to_lowercase))
                .collect()
        }
    }
}
