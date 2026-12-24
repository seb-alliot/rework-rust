//! The voice channels members make by joining one: which ones, what their owner
//! may do, how their panel looks, and those that are open.
mod choices;
mod generators;
mod permissions_and_panel;

use runique::prelude::*;

use crate::answer;
use generators::{Generators, generators};
use pages_core::dashboard::shared::{
    figures::measures::PageTab, forms::form_choices, page::member_visit::Visit,
    writing::translated_texts::text,
};
use permissions_and_panel::{
    OpenChannels, Panel, Permissions, TempChannel, open_channels, panel, permissions,
};

pub use choices::FALLBACKS;
pub use generators::{MOST_GENERATORS, generators_address, one_generator};

#[derive(Clone, Copy, PartialEq)]
enum Part {
    Generators,
    Permissions,
    Panel,
    Open,
}

const PARTS: [(Part, &str, &str, &str); 4] = [
    (
        Part::Generators,
        "generators",
        "cm_tv_tab_generators",
        "volume-2",
    ),
    (
        Part::Permissions,
        "permissions",
        "cm_tv_tab_permissions",
        "lock",
    ),
    (Part::Panel, "panel", "cm_tv_tab_panel", "grid"),
    (Part::Open, "active", "cm_tv_tab_active", "user"),
];

#[derive(Serialize)]
pub struct TempVoice {
    is_on: bool,
    parts: Vec<PageTab>,
    /// One of them.
    generators: Option<Generators>,
    permissions: Option<Permissions>,
    panel: Option<Panel>,
    open: Option<OpenChannels>,
}

pub async fn load(visit: &Visit, here: &str, asked: Option<&str>) -> Option<TempVoice> {
    let (answer, open, places, voices, roles) = tokio::join!(
        answer::ask(visit),
        visit.ask_bot::<Vec<TempChannel>>("/channels-management/temp-voice/channels"),
        form_choices::places(visit),
        form_choices::voice_channels(visit),
        form_choices::roles(visit),
    );
    let answer = answer?;
    let is_on = answer.temp_voice_enabled;
    let part = PARTS
        .iter()
        .find_map(|(part, name, ..)| (is_on && asked == Some(name)).then_some(*part))
        .unwrap_or(Part::Generators);
    let open = open.unwrap_or_default();
    let mut shown = TempVoice {
        is_on,
        parts: part_tabs(here, part, open.len()),
        generators: None,
        permissions: None,
        panel: None,
        open: None,
    };
    let roles = roles.unwrap_or_default();
    match part {
        Part::Generators => {
            shown.generators = Some(generators(
                generators_address(visit),
                answer,
                voices.unwrap_or_default(),
                places.unwrap_or_default().categories,
                roles,
            ));
        }
        Part::Permissions => shown.permissions = Some(permissions(answer, roles)),
        Part::Panel => shown.panel = Some(panel(answer.temp_voice_mod_permissions)),
        Part::Open => shown.open = Some(open_channels(open, roles)),
    }
    Some(shown)
}

fn part_tabs(here: &str, shown: Part, open: usize) -> Vec<PageTab> {
    PARTS
        .into_iter()
        .map(|(part, name, label, icon)| PageTab {
            label: match (part, open) {
                (Part::Open, 1..) => format!("{} ({open})", text(label)),
                _ => text(label),
            },
            icon,
            href: if part == Part::Generators {
                here.to_string()
            } else {
                format!("{here}?sub={name}")
            },
            active: part == shown,
        })
        .collect()
}
