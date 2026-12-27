//! The module a page sets, as `ModulePage.svelte`: whether it runs, whether the plan
//! has it, and what turns it on or off from there.
use runique::prelude::*;

use super::{
    page_frame::{ModuleState, Overview},
    side_menu::page_over,
};
use tools::{
    page::page_links::{home_of, link_to},
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text},
    },
};

/// The public demonstration, where the staff's pages are filled in.
const DEMONSTRATION: &str = "https://kotbo.fr/demo";
const STAFF: &str = "staff";

/// The section that turns any module on or off.
const MODULES: &str = "modules";

const TEXTS: &[&str] = &[
    "banner_report_issue",
    "common_beta",
    "mdn_off_body",
    "mdn_paused_body",
    "mdn_paused_title",
    "mdn_see_modules",
    "mp_disable_action",
    "mp_disable_action_desc",
    "mp_disable_confirm_action",
    "mp_disable_confirm_desc",
    "mp_disable_confirm_title",
    "mp_module_off_action",
    "mp_module_off_desc",
    "mp_module_off_title",
    "mp_page_menu",
    "mpx_demo",
    "mpx_locked_desc",
    "mpx_locked_title",
    "mpx_plan_button",
    "mpx_unlock",
];

/// What the components `page_header`, `module_menu` and `module_off` take as `module`.
#[derive(Serialize)]
pub struct PageModule {
    is_beta: bool,
    /// Wins over a module turned off: that one can't be turned on.
    locked: Option<Locked>,
    /// Stopped on every server: the bot doesn't list it.
    is_paused: bool,
    /// Where the form that turns it on is sent, for who may, while it is off.
    turns_on: Option<String>,
    /// The same to turn it off, while it runs.
    turns_off: Option<String>,
    /// The page of the modules.
    modules: String,
    text: &'static Texts,
}

/// A module the server's plan doesn't have.
#[derive(Serialize)]
struct Locked {
    /// The name of the plan that has it.
    plan: String,
    plans: String,
    /// What the module brings.
    benefit: String,
    /// The same page of the demonstration.
    example: Option<String>,
}

impl PageModule {
    /// `module`: the key of the one the page `path` sets. One the server doesn't list
    /// neither stops nor is turned off.
    pub fn of(state: &Overview, guild_id: &str, module: &str, path: &str) -> Self {
        let listed = state.modules.iter().find(|each| each.id == module);
        let listed = listed.filter(|module| !module.is_fixed);
        let is_locked = listed.is_some_and(|module| module.locked_by_plan);
        let is_off = state.is_off(module);
        let may_switch = listed.is_some()
            && !is_locked
            && (state.may_configure(MODULES) || state.may_configure(module));
        let turns = |to: &str| format!("{}/modules/{module}/{to}", home_of(guild_id));
        Self {
            is_beta: page_over(path).is_some_and(|page| page.is_beta),
            is_paused: listed.is_none() && is_off,
            locked: listed
                .filter(|_| is_locked)
                .map(|module| Locked::of(module, guild_id, path)),
            turns_on: (may_switch && is_off).then(|| turns("on")),
            turns_off: (may_switch && !is_off).then(|| turns("off")),
            modules: link_to(guild_id, "/modules"),
            text: kept_texts(TEXTS),
        }
    }
}

impl Locked {
    fn of(module: &ModuleState, guild_id: &str, path: &str) -> Self {
        Self {
            plan: module.plan_name(),
            plans: link_to(guild_id, "/billing"),
            benefit: text(&format!("mod_{}_desc", module.id)),
            example: (module.category == STAFF).then(|| format!("{DEMONSTRATION}{path}")),
        }
    }
}
