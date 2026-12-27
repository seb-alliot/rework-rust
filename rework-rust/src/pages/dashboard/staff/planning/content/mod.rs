//! What the page shows of the week: the views, what is opened and the side.
mod shown_planning;
mod windows;

use std::collections::HashSet;

use runique::prelude::*;

use super::{
    EVERYONE, REQUESTS_FROM, REQUESTS_TO, TASKS, answer_if_needed, api_of, calendar_at,
    period_query, rights::Rights,
};
use crate::{
    address::{Address, Asked, View},
    answer::{AbsenceConfig, CalendarLink, Calls, Extras, Grades, Person, Staff, Superiors, Tasks},
    clock::Clock,
    forms::CallsForm,
    team_times::{availability, date_polls},
    views::days_shown,
};
use dashboard_frame::{
    layout::page_frame::Overview,
    visit::{member_visit::Visit, server_choices},
};
use guild_absences as absences;
use guild_core::access::Own;
use guild_staff::{self as staff, agenda::call_rights};
use list_pins::PinLists;
use tools::{
    answers::route_answers::{query_in, read_answer},
    forms::form_choices::Choice,
};

pub(super) use shown_planning::{Content, Planning};
use windows::Windows;

/// `None` when the bot doesn't give the calendar.
pub(super) async fn content(
    visit: &Visit,
    state: &Overview,
    asked: &Asked,
    address: &Address,
    clock: Clock,
    staff: &Staff,
    grades: &Grades,
) -> Option<Content> {
    let active: Vec<&Person> = staff
        .members
        .iter()
        .filter(|person| person.is_active())
        .collect();
    let user_id = visit.member.session.user_id.as_str();
    let me = staff
        .members
        .iter()
        .find(|person| person.user_id == user_id);
    let my_id = me.map(|me| me.id.as_str());
    let chosen = chosen(asked.who.as_deref(), &active, me);

    let is_admin = visit.member.access.can_manage_settings();
    let days = days_shown(address.view, address.day);
    let (first, last) = (*days.first()?, *days.last()?);
    let today = clock.today();
    let picks_people = address.view != View::Team && chosen.len() < active.len();
    let shown = period_query(&clock, first, last);
    let shown_path = if picks_people && !chosen.is_empty() {
        format!(
            "/absences/calendar-data{shown}&staffIds={}",
            chosen.join(",")
        )
    } else {
        format!("/absences/calendar-data{shown}")
    };
    let around = period_query(&clock, today - REQUESTS_FROM, today + REQUESTS_TO);
    let around_path = format!("/absences/calendar-data{around}");
    let extras_path = format!("/absences/planning-extras{shown}");
    let today_path = format!(
        "/absences/planning-extras{}",
        period_query(&clock, today, today)
    );
    let tasks_path = format!("/tasks?assigneeId={}", my_id.unwrap_or_default());

    let is_sharing = asked.share.is_some();
    let shows_day = Asked::is(&asked.side, "day");
    let adds_absence = Asked::is(&asked.new, "absence");
    let adds_call = Asked::is(&asked.new, "call");
    let sets_calls = is_admin && asked.calls.is_some();
    let needs_channels = adds_call || asked.open.is_some();
    let opens_task = asked
        .open
        .as_deref()
        .is_some_and(|key| key.starts_with("task:"));
    let (calendar, around, extras, today_extras, tasks, superiors, calls, config, link, lists) = tokio::join!(
        calendar_at(visit, &shown_path),
        calendar_at(visit, &around_path),
        read_answer::<Extras>(async {
            absences::read_extras(
                visit.engine(),
                Own(visit.member.clone()),
                query_in(&extras_path)?,
            )
            .await
        }),
        answer_if_needed(
            shows_day || is_sharing,
            read_answer::<Extras>(async {
                absences::read_extras(
                    visit.engine(),
                    Own(visit.member.clone()),
                    query_in(&today_path)?,
                )
                .await
            })
        ),
        answer_if_needed(
            me.is_some(),
            read_answer::<Tasks>(async {
                staff::agenda::tasks::read(
                    visit.engine(),
                    visit.member.clone(),
                    query_in(&tasks_path)?,
                )
                .await
            }),
        ),
        answer_if_needed(
            adds_absence,
            read_answer::<Superiors>(absences::read_superiors(
                visit.engine(),
                Own(visit.member.clone())
            ))
        ),
        read_answer::<Calls>(call_rights::read(visit.engine(), visit.member.clone())),
        answer_if_needed(
            is_admin,
            read_answer::<AbsenceConfig>(absences::read_settings(
                visit.engine(),
                Own(visit.member.clone()),
            )),
        ),
        answer_if_needed(
            is_sharing && me.is_some(),
            read_answer::<CalendarLink>(absences::read_ical_link(
                visit.engine(),
                Own(visit.member.clone()),
            )),
        ),
        async {
            if !opens_task {
                return None;
            }
            PinLists::load(visit, state, TASKS).await
        },
    );
    let channels = async {
        if !needs_channels {
            return Vec::new();
        }
        let (voice, written) = tokio::join!(
            server_choices::voice_channels(visit),
            server_choices::writable_channels(visit),
        );
        let voice: Vec<Choice> = voice.unwrap_or_default();
        voice
            .into_iter()
            .chain(written.unwrap_or_default())
            .collect()
    };
    let calls_form = async {
        let rights = &calls.as_ref().filter(|_| sets_calls)?.config;
        let ids: Vec<&str> = rights.allowed_user_ids.iter().map(String::as_str).collect();
        let (roles, members) = tokio::join!(
            server_choices::roles(visit),
            named_members::members(visit, &ids),
        );
        let names = members
            .into_iter()
            .map(|(id, member)| (id, member.display_name))
            .collect();
        Some(CallsForm::of(
            rights,
            roles.unwrap_or_default(),
            &names,
            address,
        ))
    };
    let polls = answer_if_needed(asked.polls.is_some(), async {
        Some(date_polls::shown(visit, address, &clock, staff).await)
    });
    let availability = answer_if_needed(asked.availability.is_some(), async {
        Some(availability::shown(visit, address, &clock, staff).await)
    });
    let (channels, calls_form, polls, availability) =
        tokio::join!(channels, calls_form, polls, availability);
    let windows = Windows {
        calls: calls_form,
        polls,
        availability,
    };

    let calendar = calendar?;
    let (around, extras) = (around.unwrap_or_default(), extras.unwrap_or_default());
    let today_extras = today_extras.unwrap_or_default();
    let tasks = tasks.unwrap_or_default().tasks;
    let creates_calls = calls.as_ref().is_none_or(|calls| calls.can_create);
    let api = api_of(visit);
    let planning = Planning {
        rights: Rights::of(visit, state, creates_calls),
        state,
        asked,
        address,
        clock,
        api: &api,
        guild_id: visit.guild_id(),
        days: &days,
        staff: &active,
        grades,
        me,
        chosen: &chosen,
        calendar: &calendar,
        around: &around,
        extras: &extras,
        today_extras: &today_extras,
        tasks: &tasks,
        requires_approval: config.is_some_and(|config| config.requires_approval()),
        channels,
        link: link.map(|link| link.path),
        lists,
    };
    Some(planning.content(superiors.unwrap_or_default(), windows))
}

/// Those picked in the address; without any, the member alone.
pub(super) fn chosen(who: Option<&str>, staff: &[&Person], me: Option<&Person>) -> Vec<String> {
    let ids = |people: &mut dyn Iterator<Item = &&Person>| -> Vec<String> {
        people.map(|person| person.id.clone()).collect()
    };
    match who {
        Some(EVERYONE) => ids(&mut staff.iter()),
        Some(who) => {
            let picked: HashSet<&str> = who.split(',').collect();
            ids(&mut staff
                .iter()
                .filter(|person| picked.contains(person.id.as_str())))
        }
        None => me
            .or(staff.first().copied())
            .map(|person| person.id.clone())
            .into_iter()
            .collect(),
    }
}
