//! The views beside the invitation, and what its column says of it.
use runique::prelude::*;

use pages_core::dashboard::shared::{
    figures::charts::{Chart, Kind, Plot, Series},
    people::shown_members::ShownMember,
    writing::translated_texts::{number, text},
};

/// Discord's own picture, for who has none.
const NO_AVATAR: &str = "https://cdn.discordapp.com/embed/avatars/0.png";

pub(super) const DAYS: [&str; 3] = ["7", "30", "90"];

pub(super) const VIEWS: [(&str, &str); 5] = [
    ("resume", "d7_inv_tab_summary"),
    ("retention", "d7_inv_tab_retention"),
    ("qualite", "d7_inv_tab_quality"),
    ("temporalite", "d7_inv_tab_timing"),
    ("invites", "d7_inv_tab_people"),
];

#[derive(Serialize)]
pub(super) struct Picture {
    src: String,
    alt: String,
    href: Option<String>,
}

#[derive(Serialize)]
pub(super) struct Fact {
    pub(super) label: String,
    pub(super) value: String,
    pub(super) href: Option<String>,
}

#[derive(Serialize)]
pub(super) struct Bar {
    pub(super) label: String,
    pub(super) value_label: String,
    pub(super) percent: f64,
}

pub(super) fn picture(member: &ShownMember) -> Picture {
    Picture {
        src: member
            .avatar_url
            .clone()
            .unwrap_or_else(|| NO_AVATAR.to_string()),
        alt: member.name.clone(),
        href: member.file.clone(),
    }
}

pub(super) fn bars(
    names: Vec<String>,
    values: &[f64],
    label: &str,
    color: &'static str,
    with_bars: bool,
) -> Chart {
    Plot {
        color,
        names,
        series: vec![Series {
            label: text(label),
            kind: Kind::Main,
            values: values.iter().copied().map(Some).collect(),
        }],
        range: None,
        has_bars: with_bars,
        written: &|value| number(value as i64),
    }
    .draw()
}
