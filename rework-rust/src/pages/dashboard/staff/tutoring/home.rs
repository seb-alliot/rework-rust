//! `/tutoring`: no tabs, as `TutoringHome.svelte`: the member's own tutoring,
//! those they mentor, then all of them for who manages them.
use chrono_tz::Tz;
use runique::prelude::*;

use super::{
    Card, Choice, Targets,
    answer::{Candidate, Candidates, Overview, Summary},
};
use crate::guild::tutoring;
use crate::pages::dashboard::shared::route_answers::read_answer;
use crate::pages::dashboard::shared::{
    member_visit::Visit,
    translated_texts::{text, text_with},
};

#[derive(Serialize)]
pub struct Home {
    mine: Option<Card>,
    mentoring: Vec<Card>,
    mentoring_title: String,
    can_manage: bool,
    all: Vec<Card>,
    /// Those going on, those ended: `segmented` options.
    filters: [Choice; 2],
    /// The tutorings that wait for their report, said on the title.
    overdue: Option<String>,
    /// The member has none of them, and manages none.
    is_empty: bool,
    /// What a new tutoring is made of, for who manages them.
    create: Option<CreateForm>,
}

#[derive(Serialize)]
pub struct CreateForm {
    /// The staff in no tutoring yet.
    free: Vec<Choice>,
    tutors: Vec<Choice>,
    others: Vec<Choice>,
    targets: Targets,
    duration: i64,
    duration_hint: String,
    /// The modules a validated tutoring may open.
    features: Vec<Choice>,
}

pub async fn load(visit: &Visit, zone: &Tz) -> Option<Home> {
    let (overview, candidates) = tokio::join!(
        read_answer::<Overview>(tutoring::overview::read(
            visit.engine(),
            visit.member.clone()
        )),
        read_answer::<Candidates>(tutoring::candidates::read(
            visit.engine(),
            visit.member.clone()
        )),
    );
    let overview = overview?;
    let cards = |list: &[Summary], shows_mentor: bool| {
        list.iter()
            .map(|summary| Card::of(visit, summary, zone, shows_mentor))
            .collect::<Vec<_>>()
    };
    let overdue = overview
        .all
        .iter()
        .filter(|summary| summary.report_overdue)
        .count();
    let create = overview.can_manage.then(|| {
        create_form(
            &candidates.unwrap_or_default(),
            overview.config.min_test_days,
        )
    });
    Some(Home {
        mine: overview
            .mine
            .as_ref()
            .map(|summary| Card::of(visit, summary, zone, true)),
        mentoring_title: text_with(
            "tu_mentoring_title",
            &[("count", &overview.mentoring.len().to_string())],
        ),
        mentoring: cards(&overview.mentoring, false),
        can_manage: overview.can_manage,
        all: cards(&overview.all, true),
        filters: filters(),
        overdue: (overdue > 0)
            .then(|| text_with("tu_overdue_count", &[("count", &overdue.to_string())])),
        is_empty: overview.mine.is_none() && overview.mentoring.is_empty() && !overview.can_manage,
        create,
    })
}

fn create_form(candidates: &Candidates, min_days: i64) -> CreateForm {
    let members = &candidates.members;
    let named = |member: &Candidate| Choice::of(&member.person.id, member.person.name());
    CreateForm {
        free: members
            .iter()
            .filter(|member| !member.in_tutoring)
            .map(|member| {
                Choice::of(
                    &member.person.id,
                    format!("{} · {}", member.person.name(), member.person.grade),
                )
            })
            .collect(),
        tutors: members
            .iter()
            .filter(|member| member.is_tutor)
            .map(named)
            .collect(),
        others: members
            .iter()
            .filter(|member| !member.is_tutor)
            .map(named)
            .collect(),
        targets: Targets::of(candidates),
        duration: min_days,
        duration_hint: text_with("tu_field_duration_hint", &[("days", &min_days.to_string())]),
        features: candidates
            .features
            .iter()
            .map(|feature| Choice::of(&feature.key, &feature.label))
            .collect(),
    }
}

/// The filters of the whole list, as `FilterPills`.
fn filters() -> [Choice; 2] {
    [
        Choice::of("ongoing", text("tu_filter_ongoing")),
        Choice::of("ended", text("tu_filter_ended")),
    ]
}
