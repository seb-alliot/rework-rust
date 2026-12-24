//! Who is celebrated soon.
use runique::prelude::*;

use super::{
    announcement::placeholder_mark,
    bot_answers::{Signups, Upcoming},
};
use pages_core::dashboard::shared::{
    figures::charts::{Chart, Kind, Plot, Series},
    forms::form_choices::Choice,
    writing::translated_texts::{decimal, short_day, text, text_with},
};

#[derive(Serialize)]
pub(super) struct Overview {
    pub(super) registered: String,
    pub(super) share: String,
    pub(super) visible: String,
    pub(super) has_members: bool,
    pub(super) upcoming_title: String,
    pub(super) total: String,
    pub(super) upcoming: Vec<Celebrated>,
    pub(super) signups: Chart,
    pub(super) announcement: String,
    pub(super) rewards: String,
    pub(super) members: String,
}

#[derive(Serialize)]
pub(super) struct Celebrated {
    pub(super) name: String,
    avatar_url: Option<String>,
    date: String,
    when: String,
    is_today: bool,
}

/// A word replaced in a message, as `components/forms/macro_field.html` takes it.
#[derive(Serialize)]
pub(super) struct Mark {
    pub(super) token: &'static str,
    pub(super) label: String,
}

/// The name of the choice `id`; `gone` when Discord no longer has it, `id`
/// itself when Discord doesn't answer.
pub(super) fn name_of(
    id: Option<&str>,
    choices: Option<&[Choice]>,
    none: &str,
    gone: &str,
) -> String {
    match (id, choices) {
        (None, _) => text(none),
        (Some(id), None) => id.to_string(),
        (Some(id), Some(choices)) => choices
            .iter()
            .find(|choice| choice.id == id)
            .map_or_else(|| text(gone), |choice| choice.name.clone()),
    }
}

impl Celebrated {
    pub(super) fn of(upcoming: Upcoming) -> Self {
        // A leap year: February 29 is a birthday too.
        let date = format!("2000-{:02}-{:02}", upcoming.month, upcoming.day);
        Self {
            name: upcoming.display_name.unwrap_or(upcoming.user_id),
            avatar_url: upcoming.avatar_url,
            date: short_day(&date),
            when: match upcoming.in_days {
                0 => text("bdy_today"),
                days => text_with("bdy_in_days", &[("days", &days.to_string())]),
            },
            is_today: upcoming.in_days == 0,
        }
    }
}

pub(super) fn chart_of(signups: &[Signups]) -> Chart {
    Plot {
        color: "var(--series-1)",
        // `12/2026`.
        names: signups
            .iter()
            .map(|signups| match signups.month.split_once('-') {
                Some((year, month)) => format!("{month}/{year}"),
                None => signups.month.clone(),
            })
            .collect(),
        series: vec![Series {
            label: text("bdy_stat_signups"),
            kind: Kind::Main,
            values: signups.iter().map(|signups| Some(signups.count)).collect(),
        }],
        range: None,
        has_bars: true,
        written: &|value| decimal(value, 0),
    }
    .draw()
}

/// What can be put in a message to one member.
pub(super) fn member_marks() -> Vec<Mark> {
    vec![
        placeholder_mark("{user}", "bdy_var_user"),
        placeholder_mark("{nom}", "bdy_var_name"),
        placeholder_mark("{serveur}", "bdy_var_server"),
    ]
}
