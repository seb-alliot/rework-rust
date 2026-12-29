//! The responses as the page lists them, or put together.
use runique::chrono_tz::Tz;
use runique::prelude::*;

use super::{
    STATISTICS,
    saved::{Question, Submission, Submissions, answer_text, answerable_questions},
};
use crate::statistics::Statistics;
use dashboard_frame::{
    people::shown_members::{MemberFiles, ShownMember},
    visit::network_origins::NetworkOrigins,
};
use tools::{
    figures::measures::CountedTab,
    writing::translated_texts::{date_and_time, text, text_with},
};

#[derive(Serialize)]
pub(super) struct Content {
    total: String,
    is_empty: bool,
    tabs: Vec<CountedTab>,
    export: String,
    /// One of them, the tab's.
    list: Option<List>,
    statistics: Option<Statistics>,
}

#[derive(Serialize)]
struct List {
    count: String,
    more: Option<More>,
    responses: Vec<Row>,
}

#[derive(Serialize)]
struct More {
    href: String,
    label: String,
}

#[derive(Serialize)]
struct Row {
    id: String,
    short_id: String,
    /// What it is found by.
    words: String,
    member: Option<ShownMember>,
    tag: Option<String>,
    date: String,
    /// The server of the network it comes from.
    origin: String,
    answers: Vec<Written>,
}

#[derive(Serialize)]
struct Written {
    question: String,
    answer: String,
}

impl Content {
    fn of(total: usize, shown: Option<usize>, address: &str) -> Self {
        let is_list = shown.is_some();
        Self {
            total: text_with(
                if total > 1 {
                    "cfr_total_other"
                } else {
                    "cfr_total_one"
                },
                &[("count", &total.to_string())],
            ),
            is_empty: total == 0,
            tabs: vec![
                CountedTab {
                    label: text("cfr_tab_list"),
                    icon: "clipboard-list",
                    href: address.to_string(),
                    active: is_list,
                    count: shown.map(|shown| shown.to_string()),
                },
                CountedTab {
                    label: text("cfr_tab_stats"),
                    icon: "pie-chart",
                    href: format!("{address}/{STATISTICS}"),
                    active: !is_list,
                    count: None,
                },
            ],
            export: format!("{address}.csv"),
            statistics: None,
            list: None,
        }
    }

    pub(super) fn of_statistics(
        responses: &Submissions,
        questions: &[Question],
        address: &str,
    ) -> Self {
        let Submissions { submissions, total } = responses;
        Self {
            statistics: Some(Statistics::of(
                &answerable_questions(questions),
                submissions,
                *total,
            )),
            ..Self::of(*total, None, address)
        }
    }

    /// `from`: how many are shown already.
    pub(super) fn of_list(
        Submissions { submissions, total }: Submissions,
        questions: &[Question],
        address: &str,
        from: usize,
        files: &MemberFiles,
        origins: &NetworkOrigins,
        zone: &Tz,
    ) -> Self {
        let shown = from + submissions.len();
        let more = shown < total && !submissions.is_empty();
        Self {
            list: Some(List {
                count: text_with("cfr_results", &[("count", &shown.to_string())]),
                more: more.then(|| More {
                    href: format!("{address}?from={shown}"),
                    label: text_with(
                        "cfr_load_more",
                        &[("count", &shown.to_string()), ("total", &total.to_string())],
                    ),
                }),
                responses: submissions
                    .into_iter()
                    .map(|one| Row::of(one, questions, files, origins, zone))
                    .collect(),
            }),
            ..Self::of(total, Some(shown), address)
        }
    }
}

impl Row {
    fn of(
        one: Submission,
        questions: &[Question],
        files: &MemberFiles,
        origins: &NetworkOrigins,
        zone: &Tz,
    ) -> Self {
        let data = one.data.iter().flatten();
        let mut answers: Vec<(usize, Written)> = data
            .map(|(id, answer)| {
                let place = questions.iter().position(|question| question.id == *id);
                let written = Written {
                    question: place.map_or(id, |at| &questions[at].label).clone(),
                    answer: if answer.is_null() {
                        "-".to_string()
                    } else {
                        answer_text(answer)
                    },
                };
                (place.unwrap_or(questions.len()), written)
            })
            .collect();
        answers.sort_by_key(|(place, _)| *place);
        let member = match (&one.user_id, &one.username) {
            (None, None) => None,
            (Some(id), name) => Some(files.show(id, name.as_deref(), one.avatar_url.as_deref())),
            (None, Some(name)) => Some(ShownMember {
                file: None,
                ..files.show("", Some(name), one.avatar_url.as_deref())
            }),
        };
        Self {
            words: one.words(),
            short_id: one.id.chars().take(8).collect(),
            member,
            tag: one.user_tag,
            date: DateTime::parse_from_rfc3339(&one.created_at)
                .map(|date| date_and_time(&date.with_timezone(&Utc), zone))
                .unwrap_or_default(),
            origin: origins.name_of(one.origin_guild_id.as_deref()),
            answers: answers.into_iter().map(|(_, written)| written).collect(),
            id: one.id,
        }
    }
}
