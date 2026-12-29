//! `/tutoring`: no tabs, as `TutoringHome.svelte`: the member's own tutoring,
//! those they mentor, then all of them for who manages them.
use runique::chrono_tz::Tz;
use runique::prelude::*;

use super::{
    Card, Choice, Targets,
    answer::{Candidate, Candidates, Overview, Summary},
};
use dashboard_frame::visit::member_visit::Visit;
use guild_tutoring as tutoring;
use tools::{
    answers::route_answers::read_answer,
    writing::translated_texts::{text, text_with},
};

#[derive(Serialize)]
pub struct Home<'a> {
    mine: Option<Card<'a>>,
    mentoring: Vec<Card<'a>>,
    mentoring_title: String,
    can_manage: bool,
    all: Vec<Card<'a>>,
    /// Those going on, those ended: `segmented` options.
    filters: [Choice<'static>; 2],
    /// The tutorings that wait for their report, said on the title.
    overdue: Option<String>,
    /// The member has none of them, and manages none.
    is_empty: bool,
    /// What a new tutoring is made of, for who manages them.
    create: Option<CreateForm<'a>>,
}

#[derive(Serialize)]
pub struct CreateForm<'a> {
    /// The staff in no tutoring yet.
    free: Vec<Choice<'a>>,
    tutors: Vec<Choice<'a>>,
    others: Vec<Choice<'a>>,
    targets: Targets<'a>,
    duration: i64,
    duration_hint: String,
    /// The modules a validated tutoring may open.
    features: Vec<Choice<'a>>,
}

/// `None` when the bot doesn't give the tutorings.
pub async fn read(visit: &Visit) -> Option<(Overview, Candidates)> {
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
    Some((overview?, candidates.unwrap_or_default()))
}

pub fn shown<'a>(
    visit: &Visit,
    overview: &'a Overview,
    candidates: &'a Candidates,
    zone: &Tz,
) -> Home<'a> {
    let cards = |list: &'a [Summary], shows_mentor: bool| {
        list.iter()
            .map(|summary| Card::of(visit, summary, zone, shows_mentor))
            .collect::<Vec<_>>()
    };
    let overdue = overview
        .all
        .iter()
        .filter(|summary| summary.report_overdue)
        .count();
    Home {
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
        create: overview
            .can_manage
            .then(|| create_form(candidates, overview.config.min_test_days)),
    }
}

fn create_form(candidates: &Candidates, min_days: i64) -> CreateForm<'_> {
    fn named(member: &Candidate) -> Choice<'_> {
        Choice::of(&member.person.id, member.person.name())
    }
    let members = &candidates.members;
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
            .map(|feature| Choice::of(&feature.key, feature.label.as_str()))
            .collect(),
    }
}

/// The filters of the whole list, as `FilterPills`.
fn filters() -> [Choice<'static>; 2] {
    [
        Choice::of("ongoing", text("tu_filter_ongoing")),
        Choice::of("ended", text("tu_filter_ended")),
    ]
}
