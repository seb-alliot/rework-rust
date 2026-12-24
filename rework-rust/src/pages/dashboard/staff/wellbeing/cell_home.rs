//! The home of the cell: its figures, its doors and its accesses.
use chrono_tz::Tz;
use runique::prelude::*;

use super::{Asked, PATH, SIGN_IN_AGAIN, cell_answers::read_answers, tabs};
use crate::{
    cases::{
        case_board::Board, case_list::CaseList, labels, network_cases::Entrusted, new_case::NewCase,
    },
    emergency::{
        access_log::AccessLog,
        access_requests::{self, AccessRequest},
    },
    people::{distress_signals::Signals, profiles::People},
    saved::{Config, CustomSources, Customization, EmergencyAccess, Status},
    setup::{
        customization::OwnWords,
        resources::{Help, Panel},
        settings::{self, Settings},
    },
    tabs::{Tab, Waiting},
};
use pages_core::dashboard::shared::{
    forms::form_choices,
    page::{member_visit::Visit, page_links::link_to},
    people::shown_members::MemberFiles,
    writing::translated_texts::{date_and_time, text_with},
};

#[derive(Serialize)]
pub(super) struct Cell {
    /// The server's routes, for what a script reads.
    api: String,
    /// Where the page sends what it writes.
    here: String,
    is_on: bool,
    may_configure: bool,
    pub(super) is_director: bool,
    tabs: Vec<Tab>,
    /// The tab shown on arrival.
    pub(super) shown: &'static str,
    pub(super) cases: CasesDoor,
    /// Behind the door, once open.
    list: Option<CaseList>,
    /// The same cases in columns.
    board: Option<Board>,
    /// The people the cell follows, for who is of it.
    pub(super) people: Option<People>,
    pub(super) may_write: bool,
    /// Why a case is closed, which the cell says when closing it.
    close_reasons: Vec<Choice>,
    emergency: Option<Emergency>,
    closing: Option<Closing>,
    pub(super) is_review_due: bool,
    requests: Vec<AccessRequest>,
    /// An emergency access waits for someone else to approve it.
    needs_second_key: bool,
    /// The emergency accesses written down, for the cell and the direction.
    log: Option<AccessLog>,
    /// The resources of the cell and its message in a channel, for who is of it.
    help: Option<Help>,
    panel: Option<Panel>,
    /// What the cell words for itself.
    pub(super) custom: Option<OwnWords>,
    /// For the owner of the server; `None` when the bot keeps them from the member.
    settings: Option<Settings>,
    /// For who writes in the cases.
    new_case: Option<NewCase>,
    /// What waits above the cases: the distress signals to look at, and the
    /// cases of the network entrusted to the member.
    pub(super) signals: Option<Signals>,
    entrusted: Option<Entrusted>,
}

/// What stands before the cases.
#[derive(Serialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub(super) enum CasesDoor {
    /// The cell is turned off.
    Off,
    /// The member signed in too long ago.
    SignInAgain,
    /// Not of the cell, and without an emergency access.
    Closed,
    Open,
}

#[derive(Serialize)]
pub(super) struct Choice {
    pub(super) id: &'static str,
    pub(super) label: String,
}

/// The member's emergency access, while it lasts.
#[derive(Serialize)]
struct Emergency {
    lasts: String,
    /// To end it now.
    id: Option<String>,
}

/// The cell is about to be turned off.
#[derive(Serialize)]
struct Closing {
    title: String,
    asked_by: String,
}

pub(super) async fn cell_figures(
    visit: &Visit,
    files: &MemberFiles<'_>,
    zone: &Tz,
    status: Status,
    asked: &Asked,
) -> Cell {
    let reads_log = status.is_director || status.is_team_member;
    let in_cell = status.enabled && status.is_team_member;
    let answers = read_answers(visit, &status).await;
    let config = answers.config.map(|answer| answer.config);
    let must_sign_in_again = matches!(
        &answers.cases,
        Some(Err(refusal)) if refusal.code.as_deref() == Some(SIGN_IN_AGAIN)
    );
    let cases = answers
        .cases
        .and_then(Result::ok)
        .map_or_else(Vec::new, |answer| answer.cases);
    let viewer = visit.member.session.user_id.as_str();
    let accesses = answers.accesses.map_or_else(Vec::new, |answer| answer.logs);
    let now = Utc::now();
    let limited_to = named_members(&accesses, config.as_ref());
    let named = form_choices::members(visit, &limited_to).await;
    let requests = if status.enabled {
        access_requests::waiting(&accesses, viewer, files, &named, &now)
    } else {
        Vec::new()
    };
    let resources = answers
        .resources
        .map_or_else(Vec::new, |answer| answer.resources);
    let tabs = tabs::open_to(
        &status,
        &Waiting {
            active_cases: cases.iter().filter(|case| case.is_active()).count(),
            resources: resources.len(),
            access_requests: accesses
                .iter()
                .filter(|access| access.is_waiting(&now))
                .count(),
        },
    );
    let shown = tabs::arrival_tab(
        &status,
        &tabs,
        asked.case.is_some(),
        asked.profile.is_some(),
        asked.tab.as_deref(),
    );
    let on = status.enabled;
    let door = door_of(&status, must_sign_in_again);
    let door_is_open = door == CasesDoor::Open;
    let no_custom = Customization::default();
    let custom = status.customization.as_ref().unwrap_or(&no_custom);
    Cell {
        api: format!("/api/dashboard/guilds/{}/wellbeing", visit.guild_id()),
        here: link_to(visit.guild_id(), PATH),
        is_on: on,
        may_configure: status.can_configure,
        is_director: status.is_director,
        shown,
        tabs,
        list: door_is_open
            .then(|| CaseList::of(&cases, &status, custom, viewer, asked.case.as_deref())),
        board: door_is_open.then(|| Board::of(&status)),
        people: answers.profiles.filter(|_| door_is_open).map(|answer| {
            People::of(
                &answer.profiles,
                &cases,
                custom,
                zone,
                asked.profile.as_deref(),
            )
        }),
        cases: door,
        may_write: status.can_write_cases,
        close_reasons: labels::CLOSE_REASONS
            .into_iter()
            .map(|id| Choice {
                id,
                label: labels::close_reason(id),
            })
            .collect(),
        emergency: emergency(&status, zone),
        closing: closing(&status, zone),
        is_review_due: on && status.access_review_due,
        requests,
        needs_second_key: status.break_glass_approval,
        log: (on && reads_log)
            .then(|| AccessLog::of(&accesses, &status, viewer, files, &named, zone, &now)),
        help: in_cell.then(|| Help::of(resources)),
        panel: in_cell.then(|| {
            Panel::of(
                status.report_enabled,
                answers
                    .panel_texts
                    .map_or_else(Vec::new, |answer| answer.templates),
                answers.channels.clone().unwrap_or_default(),
            )
        }),
        settings: config.map(|config| {
            Settings::of(
                config,
                settings::Around {
                    shown: answers
                        .previews
                        .map_or_else(HashMap::new, |answer| answer.previews),
                    roles: answers.roles.unwrap_or_default(),
                    channels: answers.channels.unwrap_or_default(),
                    named: &named,
                    zone,
                    is_review_due: status.access_review_due,
                },
            )
        }),
        new_case: (on && status.can_write_cases).then(|| {
            NewCase::of(
                custom,
                answers
                    .team
                    .as_ref()
                    .map_or(&[][..], |team| &team.members[..]),
                viewer,
                zone,
            )
        }),
        signals: answers
            .signals
            .filter(|_| door_is_open)
            .and_then(|answer| Signals::of(answer.signals, zone)),
        entrusted: answers
            .entrusted
            .filter(|_| door_is_open)
            .and_then(|answer| Entrusted::of(answer.cases, custom)),
        custom: own_words(&status, answers.sources),
    }
}

/// The members the page names: those an access is limited to, those the settings list.
fn named_members<'a>(accesses: &'a [EmergencyAccess], config: Option<&'a Config>) -> Vec<&'a str> {
    let set_apart = config.into_iter().flat_map(|config| {
        let listed = [
            &config.team_user_ids,
            &config.director_user_ids,
            &config.alert_user_ids,
        ];
        listed
            .into_iter()
            .flatten()
            .chain(&config.backup_user_id)
            .map(String::as_str)
    });
    accesses
        .iter()
        .filter_map(|access| access.subject_user_id.as_deref())
        .chain(set_apart)
        .collect()
}

fn door_of(status: &Status, must_sign_in_again: bool) -> CasesDoor {
    if !status.enabled {
        CasesDoor::Off
    } else if must_sign_in_again {
        CasesDoor::SignInAgain
    } else if !status.has_case_access {
        CasesDoor::Closed
    } else {
        CasesDoor::Open
    }
}

fn emergency(status: &Status, zone: &Tz) -> Option<Emergency> {
    status
        .break_glass_expires_at
        .filter(|_| status.enabled && !status.is_team_member)
        .map(|until| Emergency {
            lasts: text_with(
                "wb_break_glass_active_desc",
                &[(
                    "time",
                    &until.with_timezone(zone).format("%H:%M:%S").to_string(),
                )],
            ),
            id: status.break_glass_log_id.clone(),
        })
}

fn closing(status: &Status, zone: &Tz) -> Option<Closing> {
    status
        .dissolution_at
        .filter(|_| status.enabled)
        .map(|date| Closing {
            title: text_with(
                "wb_dissolution_title",
                &[("date", &date_and_time(&date, zone))],
            ),
            asked_by: text_with(
                "wb_dissolution_desc",
                &[("name", status.dissolution_by_name.as_deref().unwrap_or("-"))],
            ),
        })
}

/// The words of the cell, for who is of it.
fn own_words(status: &Status, sources: Option<CustomSources>) -> Option<OwnWords> {
    status
        .customization
        .clone()
        .filter(|_| status.enabled && status.is_team_member)
        .map(|saved| {
            OwnWords::of(
                saved,
                sources.map_or_else(Vec::new, |answer| answer.sources),
            )
        })
}
