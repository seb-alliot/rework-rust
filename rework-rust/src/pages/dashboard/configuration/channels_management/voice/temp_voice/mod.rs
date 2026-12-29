//! The voice channels members make by joining one: which ones, what their owner
//! may do, how their panel looks, and those that are open.
mod choices;
mod generators;
mod permissions_and_panel;
mod statistics;

use runique::prelude::*;

use crate::answer;
use dashboard_frame::{
    people::shown_members::MemberFiles,
    visit::{member_visit::Visit, server_choices},
};
use generators::{Generators, generators};
use guild_channels::management::open_temp_channels;
use guild_core::access::Own;
use permissions_and_panel::{
    OpenChannels, Panel, Permissions, TempChannel, open_channels, panel, permissions,
};
use statistics::{Statistics, statistics};
use tools::{
    answers::route_answers::read_answer, figures::measures::PageTab,
    writing::translated_texts::text,
};

pub use choices::FALLBACKS;
pub use generators::{MOST_GENERATORS, generators_address, one_generator};

#[derive(Clone, Copy, PartialEq)]
enum Part {
    Generators,
    Permissions,
    Panel,
    Open,
    Statistics,
}

const PARTS: [(Part, &str, &str, &str); 5] = [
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
    (Part::Statistics, "stats", "cm_tv_tab_stats", "bar-chart"),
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
    /// `statistics` is empty when they can't be read.
    shows_statistics: bool,
    statistics: Option<Statistics>,
}

pub async fn load(
    visit: &Visit,
    members: &MemberFiles<'_>,
    here: &str,
    asked: Option<&str>,
) -> Option<TempVoice> {
    let (answer, open, places, voices, roles) = tokio::join!(
        answer::ask(visit),
        read_answer::<Vec<TempChannel>>(open_temp_channels::read(
            visit.engine(),
            Own(visit.member.clone()),
        )),
        server_choices::places(visit),
        server_choices::voice_channels(visit),
        server_choices::roles(visit),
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
        shows_statistics: part == Part::Statistics,
        statistics: None,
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
        Part::Statistics => shown.statistics = statistics(visit, members).await,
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
