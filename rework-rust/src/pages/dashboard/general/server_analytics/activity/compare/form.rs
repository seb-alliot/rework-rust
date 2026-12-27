//! The form that picks the segments.
use std::fmt::Write as _;

use runique::prelude::*;

use super::{
    TAB,
    segments::{Kind, LETTERS},
};
use server_analytics_frame::{
    drawing::chart_card::SERIES,
    filters::{Choice, Field, Settings},
};
use tools::writing::translated_texts::{text, text_with};

#[derive(Serialize)]
pub(super) struct Form {
    pub(super) action: String,
    pub(super) kept: Vec<Field>,
    pub(super) is_period: bool,
    pub(super) picks: Vec<Pick>,
    pub(super) choices: Vec<Choice>,
    pub(super) placeholder: String,
    pub(super) since: String,
    pub(super) until: String,
}

#[derive(Serialize)]
pub(super) struct Pick {
    pub(super) id: String,
    pub(super) name: &'static str,
    pub(super) label: String,
    pub(super) color: &'static str,
    pub(super) value: String,
}

impl Form {
    pub(super) fn of(
        kind: Kind,
        picked: &[Option<String>; 3],
        [since, until]: [&str; 2],
        choices: Vec<Choice>,
        settings: &Settings,
    ) -> Self {
        Self {
            action: settings.address(TAB),
            kept: {
                let mut fields = settings.kept_fields(&["a", "b", "c", "since", "until"]);
                if kind != Kind::Role {
                    fields.push(Field {
                        name: "segment",
                        value: kind.id().to_string(),
                    });
                }
                fields
            },
            is_period: kind == Kind::Period,
            picks: (0..3)
                .map(|at| Pick {
                    id: format!("cmp-pick-{at}"),
                    name: ["a", "b", "c"][at],
                    label: {
                        let mut label = text_with("anx_cmp_segment", &[("letter", LETTERS[at])]);
                        if at == 2 {
                            let _ = write!(label, " ({})", text("anx_cmp_optional"));
                        }
                        label
                    },
                    color: SERIES[at],
                    value: picked[at].clone().unwrap_or_default(),
                })
                .collect(),
            placeholder: text(if kind == Kind::Role {
                "anx_cmp_pick_role"
            } else {
                "anx_cmp_pick_channel"
            }),
            choices,
            since: since.to_string(),
            until: until.to_string(),
        }
    }
}
