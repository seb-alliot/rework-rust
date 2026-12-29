//! The home of the cell: its figures, its doors and its accesses.
use runique::chrono_tz::Tz;
use runique::prelude::*;

use super::{
    Asked, PATH,
    cell_answers::CellAnswers,
    cell_door::{CasesDoor, Closing, Emergency, closing, door_of, emergency},
    tabs,
};
use crate::{
    cases::{
        case_board::Board, case_list::CaseList, labels, network_cases::Entrusted, new_case::NewCase,
    },
    emergency::{
        access_log::AccessLog,
        access_requests::{self, AccessRequest},
    },
    people::{distress_signals::Signals, profiles::People},
    saved::Status,
    setup::{
        customization::OwnWords,
        resources::{Help, Panel},
        settings::{self, Settings},
    },
    tabs::{Tab, Waiting},
};
use dashboard_frame::people::shown_members::MemberFiles;
use named_members::Identity;
use tools::page::page_links::link_to;

#[derive(Serialize)]
pub(super) struct Cell<'a> {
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
    list: Option<CaseList<'a>>,
    /// The same cases in columns.
    board: Option<Board<'a>>,
    /// The people the cell follows, for who is of it.
    pub(super) people: Option<People<'a>>,
    pub(super) may_write: bool,
    /// Why a case is closed, which the cell says when closing it.
    close_reasons: [Choice; labels::CLOSE_REASONS.len()],
    emergency: Option<Emergency<'a>>,
    closing: Option<Closing>,
    pub(super) is_review_due: bool,
    requests: Vec<AccessRequest<'a>>,
    /// An emergency access waits for someone else to approve it.
    needs_second_key: bool,
    /// The emergency accesses written down, for the cell and the direction.
    log: Option<AccessLog<'a>>,
    /// The resources of the cell and its message in a channel, for who is of it.
    help: Option<Help<'a>>,
    panel: Option<Panel<'a>>,
    /// What the cell words for itself.
    pub(super) custom: Option<OwnWords<'a>>,
    /// For the owner of the server; `None` when they are kept from the member.
    settings: Option<Settings<'a>>,
    /// For who writes in the cases.
    new_case: Option<NewCase<'a>>,
    /// What waits above the cases: the distress signals to look at, and the
    /// cases of the network entrusted to the member.
    pub(super) signals: Option<Signals<'a>>,
    entrusted: Option<Entrusted<'a>>,
}

#[derive(Serialize)]
pub(super) struct Choice {
    pub(super) id: &'static str,
    pub(super) label: String,
}

/// What the page knows of the cell once its routes answered.
pub(super) struct Known<'a> {
    pub(super) status: &'a Status,
    pub(super) answers: &'a CellAnswers,
    /// The members of `mentioned`, as the bot knows them.
    pub(super) named: &'a HashMap<String, Identity>,
    pub(super) files: &'a MemberFiles<'a>,
    pub(super) zone: &'a Tz,
    pub(super) viewer: &'a str,
}

impl<'a> Cell<'a> {
    pub(super) fn of(guild_id: &str, known: &Known<'a>, asked: &'a Asked) -> Self {
        let Known {
            status,
            answers,
            named,
            files,
            zone,
            viewer,
        } = *known;
        let on = status.enabled;
        let in_cell = on && status.is_team_member;
        let cases = answers.shown_cases();
        let accesses = answers.shown_accesses();
        let now = Utc::now();
        let tabs = tabs::open_to(status, &waiting(answers, &now));
        let door = door_of(status, answers.must_sign_in_again());
        let door_is_open = door == CasesDoor::Open;
        let custom = status.words();
        Self {
            api: format!("/api/dashboard/guilds/{guild_id}/wellbeing"),
            here: link_to(guild_id, PATH),
            is_on: on,
            may_configure: status.can_configure,
            is_director: status.is_director,
            shown: tabs::arrival_tab(
                status,
                &tabs,
                asked.case.is_some(),
                asked.profile.is_some(),
                asked.tab.as_deref(),
            ),
            tabs,
            list: door_is_open
                .then(|| CaseList::of(cases, status, custom, viewer, asked.case.as_deref())),
            board: door_is_open.then(|| Board::of(status)),
            people: answers
                .profiles
                .as_ref()
                .filter(|_| door_is_open)
                .map(|answer| {
                    let asked = asked.profile.as_deref();
                    People::of(&answer.profiles, cases, custom, zone, asked)
                }),
            cases: door,
            may_write: status.can_write_cases,
            close_reasons: labels::CLOSE_REASONS.map(|id| Choice {
                id,
                label: labels::close_reason(id),
            }),
            emergency: emergency(status, zone),
            closing: closing(status, zone),
            is_review_due: on && status.access_review_due,
            requests: if on {
                access_requests::waiting(accesses, viewer, files, named, &now)
            } else {
                Vec::new()
            },
            needs_second_key: status.break_glass_approval,
            log: (on && (status.is_director || status.is_team_member))
                .then(|| AccessLog::of(accesses, status, viewer, files, named, zone, &now)),
            help: in_cell.then(|| Help::of(answers.shown_resources())),
            panel: in_cell.then(|| panel(status, answers)),
            settings: answers
                .config
                .as_ref()
                .map(|answer| Settings::of(&answer.config, &around_settings(known))),
            new_case: (on && status.can_write_cases).then(|| {
                let team = answers.team.as_ref();
                let team = team.map_or(&[][..], |team| &team.members);
                NewCase::of(custom, team, viewer, zone)
            }),
            signals: answers
                .signals
                .as_ref()
                .filter(|_| door_is_open)
                .and_then(|answer| Signals::of(&answer.signals, zone)),
            entrusted: answers
                .entrusted
                .as_ref()
                .filter(|_| door_is_open)
                .and_then(|answer| Entrusted::of(&answer.cases, custom)),
            custom: status
                .customization
                .as_ref()
                .filter(|_| in_cell)
                .map(|own| {
                    let sources = answers.sources.as_ref();
                    OwnWords::of(own, sources.map_or(&[][..], |answer| &answer.sources))
                }),
        }
    }
}

fn waiting(answers: &CellAnswers, now: &DateTime<Utc>) -> Waiting {
    let cases = answers.shown_cases().iter();
    let accesses = answers.shown_accesses().iter();
    Waiting {
        active_cases: cases.filter(|case| case.is_active()).count(),
        resources: answers.shown_resources().len(),
        access_requests: accesses.filter(|access| access.is_waiting(now)).count(),
    }
}

fn panel<'a>(status: &Status, answers: &'a CellAnswers) -> Panel<'a> {
    let texts = answers.panel_texts.as_ref();
    Panel::of(
        status.report_enabled,
        texts.map_or(&[][..], |answer| &answer.templates),
        answers.channels.as_deref().unwrap_or_default(),
    )
}

fn around_settings<'a>(known: &Known<'a>) -> settings::Around<'a> {
    let answers = known.answers;
    settings::Around {
        shown: answers.previews.as_ref().map(|answer| &answer.previews),
        roles: answers.roles.as_deref().unwrap_or_default(),
        channels: answers.channels.as_deref().unwrap_or_default(),
        named: known.named,
        zone: known.zone,
        is_review_due: known.status.access_review_due,
    }
}

/// The members the page names: those an access is limited to, those the settings list.
pub(super) fn mentioned(answers: &CellAnswers) -> Vec<&str> {
    let config = answers.config.as_ref().map(|answer| &answer.config);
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
    let accesses = answers.shown_accesses().iter();
    accesses
        .filter_map(|access| access.subject_user_id.as_deref())
        .chain(set_apart)
        .collect()
}
