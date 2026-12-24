//! The modules by category, as the page lists them.
use runique::prelude::*;

use super::{
    Asked, CORE, PATH, Status,
    opened_module::{plan_name, waits_for},
    with_query,
};
use base::common::writing::format::without_accents;
use formulaires::server_modules::ModuleSwitch;
use pages_core::dashboard::{
    layout::page_frame::{ModuleState, Overview},
    shared::{
        figures::measures::PageTab,
        page::{icon_names::icon_of, page_links::link_to},
        writing::translated_texts::{text, text_with},
    },
};

/// The categories in their order (`MODULE_CATEGORIES` of `packages/contracts`):
/// their key, name and description.
const CATEGORIES: [(&str, &str, &str); 7] = [
    (CORE, "mc_cat_core_label", "mc_cat_core_desc"),
    (
        "moderation",
        "mc_cat_moderation_label",
        "mc_cat_moderation_desc",
    ),
    ("staff", "mc_cat_staff_label", "mc_cat_staff_desc"),
    (
        "community",
        "mc_cat_community_label",
        "mc_cat_community_desc",
    ),
    ("content", "mc_cat_content_label", "mc_cat_content_desc"),
    (
        "integrations",
        "mc_cat_integrations_label",
        "mc_cat_integrations_desc",
    ),
    (
        "cross_server",
        "mc_cat_cross_server_label",
        "mc_cat_cross_server_desc",
    ),
];

#[derive(Serialize)]
pub(super) struct Counted {
    #[serde(flatten)]
    link: PageTab,
    count: usize,
}

#[derive(Serialize)]
pub(super) struct Group {
    is_core: bool,
    is_open: bool,
    title: String,
    description: String,
    count: String,
    modules: Vec<Row>,
}

#[derive(Serialize)]
pub(super) struct Row {
    name: String,
    /// Its description, or why it doesn't run.
    detail: String,
    icon: String,
    href: String,
    settings: Option<String>,
    is_on: bool,
    is_blocked: bool,
    /// The plan that opens it.
    pub(super) plan: Option<String>,
    switch: Option<Switch>,
}

/// The switch of a module that can be turned off.
#[derive(Serialize)]
struct Switch {
    /// Where it is sent, and what it asks.
    address: String,
    status: &'static str,
    label: String,
    is_on: bool,
    may_use: bool,
    /// Asked before turning off the modules that need this one.
    question: Option<String>,
}

pub(super) struct Catalog<'a> {
    pub(super) guild_id: &'a str,
    pub(super) state: &'a Overview,
    pub(super) asked: &'a Asked,
    pub(super) is_admin: bool,
}

impl Catalog<'_> {
    /// The page's address, for a filter and a module.
    pub(super) fn address(&self, status: &str, module: &str) -> String {
        with_query(link_to(self.guild_id, PATH), &self.asked.q, status, module)
    }

    pub(super) fn filters(&self) -> Vec<Counted> {
        let modules = &self.state.modules;
        let picked = self.picked();
        let link = |label: &str, value: &str, active, count| Counted {
            link: PageTab {
                label: text(label),
                icon: "",
                href: self.address(value, ""),
                active,
            },
            count,
        };
        let mut filters = vec![link("mc_filter_all", "", picked.is_none(), modules.len())];
        for (status, value, label) in Status::ALL {
            let count = modules
                .iter()
                .filter(|module| Status::of(module) == status)
                .count();
            if status != Status::Locked || count > 0 {
                filters.push(link(label, value, picked == Some(status), count));
            }
        }
        filters
    }

    fn picked(&self) -> Option<Status> {
        Status::ALL
            .into_iter()
            .find(|(_, value, _)| *value == self.asked.status)
            .map(|(status, ..)| status)
    }

    pub(super) fn groups(&self) -> Vec<Group> {
        let picked = self.picked();
        let searched = without_accents(self.asked.q.trim());
        let is_found = |module: &&ModuleState| {
            picked.is_none_or(|status| Status::of(module) == status)
                && without_accents(&format!(
                    "{} {} {}",
                    name_of(&module.id),
                    description_of(&module.id),
                    module.id,
                ))
                .contains(&searched)
        };
        CATEGORIES
            .iter()
            .filter_map(|(key, name, description)| {
                let of_category = || self.state.modules.iter().filter(|m| m.category == *key);
                let found: Vec<_> = of_category().filter(is_found).collect();
                if found.is_empty() {
                    return None;
                }
                let is_core = *key == CORE;
                let active = found.iter().filter(|module| module.is_on()).count();
                Some(Group {
                    is_core,
                    // Nothing to turn off there: folded until something is searched.
                    is_open: !is_core || !searched.is_empty() || picked.is_some(),
                    title: if is_core {
                        let count = of_category().count().to_string();
                        text_with("mc_core_summary", &[("count", &count)])
                    } else {
                        text(name)
                    },
                    description: text(if is_core {
                        "mc_core_summary_desc"
                    } else {
                        description
                    }),
                    count: text_with(
                        "mc_group_active_count",
                        &[
                            ("active", &active.to_string()),
                            ("total", &found.len().to_string()),
                        ],
                    ),
                    modules: found.into_iter().map(|module| self.row(module)).collect(),
                })
            })
            .collect()
    }

    pub(super) fn row(&self, module: &ModuleState) -> Row {
        let status = Status::of(module);
        let plan = module.locked_by_plan.then(|| plan_name(module));
        Row {
            name: name_of(&module.id),
            detail: match (status, &plan) {
                (Status::Locked, Some(plan)) => text_with("mc_row_in_plan", &[("plan", plan)]),
                (Status::Blocked, _) => waits_for(module),
                _ => description_of(&module.id),
            },
            icon: icon_of(&module.icon),
            href: self.address(&self.asked.status, &module.id),
            settings: module
                .settings_path
                .as_deref()
                .filter(|_| module.is_on())
                .map(|path| link_to(self.guild_id, path)),
            is_on: module.is_on(),
            is_blocked: status == Status::Blocked,
            switch: (!module.is_fixed && plan.is_none()).then(|| self.switch(module)),
            plan,
        }
    }

    fn switch(&self, module: &ModuleState) -> Switch {
        let name = name_of(&module.id);
        let stopped: Vec<_> = module
            .dependents
            .iter()
            .filter(|key| self.find(key).is_some_and(ModuleState::is_on))
            .map(|key| name_of(key))
            .collect();
        Switch {
            address: self
                .asked
                .address_of(self.guild_id, &format!("{PATH}/{}", module.id)),
            status: if module.is_on() {
                ModuleSwitch::OFF
            } else {
                ModuleSwitch::ON
            },
            label: text_with("mc_toggle_aria", &[("name", &name)]),
            is_on: module.is_on(),
            may_use: self.may_configure(&module.id),
            question: (module.is_on() && !stopped.is_empty()).then(|| {
                format!(
                    "{}\n\n{}",
                    text_with("mc_confirm_disable_title", &[("name", &name)]),
                    text_with("mc_confirm_disable_desc", &[("list", &stopped.join(", "))]),
                )
            }),
        }
    }

    pub(super) fn may_configure(&self, key: &str) -> bool {
        self.is_admin || self.state.may_configure("modules") || self.state.may_configure(key)
    }

    pub(super) fn find(&self, key: &str) -> Option<&ModuleState> {
        self.state.modules.iter().find(|module| module.id == key)
    }
}

pub fn name_of(key: &str) -> String {
    text(&format!("mod_{key}_name"))
}

pub(super) fn description_of(key: &str) -> String {
    text(&format!("mod_{key}_desc"))
}
