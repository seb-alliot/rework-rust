//! The threads the bot opens under new messages: one form for the rules of a
//! channel. The address says which one is edited (`?config=`).
mod edited;
mod naming;
mod saved;

use runique::prelude::*;

use crate::Asked;
use dashboard_frame::visit::{member_visit::Visit, server_choices};
use edited::Edited;
use guild_channels::threads::{
    auto_threads,
    thread_drafts::{self, Making},
    thread_rows,
};
use guild_core::access::Own;
use saved::{Answer, Config};
use tools::{
    answers::route_answers::read_answer,
    forms::form_choices::{Choice, SelectOption, channel_name, with_missing_choices},
    writing::translated_texts::text,
};

pub use edited::{archives, options_with_picked};
pub use naming::{moved, naming_address, one_rule, usual_rule};

/// In an address, the one that is started.
pub const NEW: &str = "new";

#[derive(Serialize)]
pub struct AutoThreads {
    /// Where a new one is started, unless too many already are.
    new: String,
    is_full: bool,
    /// What opens one: `config`, and the panel edited beside.
    picker: Picker,
    /// `None` when the server has none yet.
    edited: Option<Edited>,
}

/// The list one is picked from, sent as an address.
#[derive(Serialize)]
pub struct Picker {
    pub address: String,
    /// The one of the other list, kept.
    pub other: Option<String>,
    pub options: Vec<SelectOption>,
}

pub async fn load(visit: &Visit, here: &str, asked: &Asked) -> Option<AutoThreads> {
    let Extension(engine) = visit.engine();
    let (answer, channels, roles, drafts) = tokio::join!(
        read_answer::<Answer>(auto_threads::read_configs(
            visit.engine(),
            Own(visit.member.clone())
        )),
        server_choices::text_channels(visit),
        server_choices::roles(visit),
        thread_drafts::all_drafts(&engine, &visit.member, Making::Rules),
    );
    let configs = answer?.configs;
    let drafts: Vec<Config> = drafts.ok()?.into_iter().map(Config::drafted).collect();
    let listed_ones = || configs.iter().chain(&drafts);
    let saved: Vec<_> = listed_ones().map(|config| &config.channel_id).collect();
    let channels = with_missing_choices(channels.unwrap_or_default(), &saved, "");
    // The last one started comes back first, unless another one is asked for.
    let edited = listed_ones()
        .find(|config| config.id == asked.config)
        .or(drafts.last())
        .or(configs.first())
        .cloned();
    let has_changed_rows = match edited.as_ref().filter(|config| !config.is_draft) {
        Some(config) => {
            let id = config.id.as_deref().unwrap_or_default();
            let rules = config.naming_rules.as_deref().unwrap_or_default();
            let changed = thread_rows::have_changed(&engine, visit.guild_id(), id, rules);
            changed.await.ok()?
        }
        None => false,
    };
    let at = Addresses {
        here,
        name: "config",
        other: ("panel", asked.panel.as_deref()),
    };
    let mut options: Vec<SelectOption> = configs
        .iter()
        .map(|config| SelectOption {
            value: config.id.clone().unwrap_or_default(),
            label: listed(&config.channel_id, &config.name, config.enabled, &channels),
            picked: edited.as_ref().is_some_and(|edited| edited.id == config.id),
        })
        .collect();
    let named = drafts.iter().map(|draft| (&draft.id, &draft.name));
    let shown = edited.as_ref().and_then(|edited| edited.id.as_deref());
    options.extend(draft_options("at_new_config", named, shown));
    Some(AutoThreads {
        is_full: drafts.len() >= thread_drafts::MOST,
        new: at.start(
            "rules",
            edited
                .as_ref()
                .and_then(|edited| edited.channel_id.as_deref()),
        ),
        picker: at.picker(options),
        edited: edited.map(|edited| Edited {
            has_changed_rows,
            ..Edited::of(edited, &configs, channels, roles.unwrap_or_default(), &at)
        }),
    })
}

/// How one is named in its list.
pub fn listed(channel: &Option<String>, name: &str, is_on: bool, channels: &[Choice]) -> String {
    let channel = match channel {
        Some(id) => channel_name(id, channels),
        None => text("at_no_channel"),
    };
    let state = text(if is_on { "at_state_on" } else { "at_state_off" });
    format!("{channel} · {name} · {state}")
}

/// Those of the drafts, each with its id and its name: told apart once there are
/// several.
pub fn draft_options<'a>(
    new: &str,
    drafts: impl ExactSizeIterator<Item = (&'a Option<String>, &'a String)>,
    shown: Option<&str>,
) -> Vec<SelectOption> {
    let new = text(new);
    let is_alone = drafts.len() == 1;
    let numbered = drafts.enumerate();
    numbered
        .map(|(at, (id, name))| SelectOption {
            value: id.clone().unwrap_or_default(),
            label: if is_alone {
                new.clone()
            } else {
                format!("{new} {} · {name}", at + 1)
            },
            picked: id.as_deref() == shown,
        })
        .collect()
}

/// The addresses of one list, which keep what the other one shows.
pub struct Addresses<'a> {
    pub here: &'a str,
    pub name: &'static str,
    pub other: (&'static str, Option<&'a str>),
}

impl Addresses<'_> {
    /// What comes after the address of a page or of a form, for the one of this
    /// `id`.
    pub fn shown(&self, id: Option<&str>) -> String {
        let kept = match self.other {
            (name, Some(id)) => format!("&{name}={}", runique::urlencoding::encode(id)),
            _ => String::new(),
        };
        format!("?{}={}{kept}", self.name, id.unwrap_or(NEW))
    }

    /// Where a new one is started, in the list at the address `list`.
    pub fn start(&self, list: &str, channel: Option<&str>) -> String {
        let address = format!("{}/{list}/{NEW}/start{}", self.here, self.shown(None));
        match channel {
            Some(id) => format!("{address}&channel={id}"),
            None => address,
        }
    }

    pub fn picker(&self, options: Vec<SelectOption>) -> Picker {
        Picker {
            address: self.here.to_string(),
            other: self.other.1.map(str::to_string),
            options,
        }
    }
}
