//! `/dashboard/{guild_id}/wellbeing`: the follow-up cell, whose confidential
//! cases only its members read, and the direction under an emergency access
//! that is written down.
mod access_log;
mod access_requests;
mod case_board;
mod case_content;
mod case_file;
mod case_list;
mod cell_review;
mod customization;
mod distress_signals;
mod labels;
mod lines;
mod network_cases;
mod new_case;
mod profiles;
mod resources;
mod saved;
mod settings;
mod tabs;
mod texts;
mod writes;

use chrono_tz::Tz;
use runique::{axum::extract::rejection::QueryRejection, prelude::*};

pub use lines::{entrusted_case, new_plan_task, new_resource, new_word};
pub use writes::*;

use crate::common::response::Failure;
use crate::guild::wellbeing;
use crate::guild::wellbeing::alert_preview;
use crate::guild::wellbeing::emergency_accesses;
use crate::pages::dashboard::shared::route_answers::{read_answer, read_answer_or_why};
use crate::pages::dashboard::{
    layout::page_frame::{self, Shell},
    shared::{
        form_choices,
        member_visit::Visit,
        page_links::link_to,
        shown_members::MemberFiles,
        translated_texts::{Texts, date_and_time, text_with, texts},
    },
};
use access_log::AccessLog;
use access_requests::AccessRequest;
use case_board::Board;
use case_file::{Around, CaseFile};
use case_list::{Binned, CaseList, Row};
use cell_review::CellReview;
use customization::OwnWords;
use distress_signals::Signals;
use network_cases::Entrusted;
use new_case::NewCase;
use profiles::{People, PersonFile};
use resources::{Help, Panel};
use saved::{
    AlertPreviews, Cases, CustomSources, Customization, DistressSignals, EmergencyAccesses,
    EntrustedCases, NetworkPool, OpenedCase, OpenedProfile, PanelTexts, Profiles, Resources,
    Review, SavedConfig, Status, Team,
};
use settings::Settings;
use tabs::{Tab, Waiting};

const TEMPLATE: &str = "pages/dashboard/staff/wellbeing.html";
const CASE: &str = "pages/dashboard/staff/wellbeing_case.html";
const PROFILE: &str = "pages/dashboard/staff/wellbeing_profile.html";
const LIST: &str = "pages/dashboard/staff/wellbeing_list.html";
const SIGNALS: &str = "pages/dashboard/staff/wellbeing_signals.html";
const BIN: &str = "pages/dashboard/staff/wellbeing_bin.html";
const REVIEW: &str = "pages/dashboard/staff/wellbeing_review.html";
const PATH: &str = "/wellbeing";
const MODULE: &str = "wellbeing";
/// What the templates call the page, and a part of it.
const NAME: &str = "wellbeing";
const PART: &str = "part";
/// The bot's refusal of a session opened too long ago to read the cases.
const SIGN_IN_AGAIN: &str = "WELLBEING_REAUTH";

#[derive(Default, Deserialize)]
pub struct Asked {
    /// A case to open on arrival.
    case: Option<String>,
    /// Someone whose file to open on arrival.
    profile: Option<String>,
    /// The tab to arrive on.
    tab: Option<String>,
    /// A part of the page, for its script: `case` with `open`, `profile` with
    /// `subject`, `bin`, `review`, `list` or `signals`.
    part: Option<String>,
    /// The case the script opens.
    open: Option<String>,
    /// The member whose file of notes the script opens.
    subject: Option<String>,
}

/// What `pages/dashboard/staff/wellbeing.html` shows.
#[derive(Serialize)]
struct WellbeingPage {
    is_off: bool,
    modules: String,
    /// The bot didn't say where the cell stands.
    has_failed: bool,
    /// `None` too for who the bot keeps out of it.
    cell: Option<Cell>,
    text: Texts,
}

#[derive(Serialize)]
struct Cell {
    /// The server's routes, for what a script reads.
    api: String,
    /// Where the page sends what it writes.
    here: String,
    is_on: bool,
    may_configure: bool,
    is_director: bool,
    tabs: Vec<Tab>,
    /// The tab shown on arrival.
    shown: &'static str,
    cases: CasesDoor,
    /// Behind the door, once open.
    list: Option<CaseList>,
    /// The same cases in columns.
    board: Option<Board>,
    /// The people the cell follows, for who is of it.
    people: Option<People>,
    may_write: bool,
    /// Why a case is closed, which the cell says when closing it.
    close_reasons: Vec<Choice>,
    emergency: Option<Emergency>,
    closing: Option<Closing>,
    is_review_due: bool,
    requests: Vec<AccessRequest>,
    /// An emergency access waits for someone else to approve it.
    needs_second_key: bool,
    /// The emergency accesses written down, for the cell and the direction.
    log: Option<AccessLog>,
    /// The resources of the cell and its message in a channel, for who is of it.
    help: Option<Help>,
    panel: Option<Panel>,
    /// What the cell words for itself.
    custom: Option<OwnWords>,
    /// For the owner of the server; `None` when the bot keeps them from the member.
    settings: Option<Settings>,
    /// For who writes in the cases.
    new_case: Option<NewCase>,
    /// What waits above the cases: the distress signals to look at, and the
    /// cases of the network entrusted to the member.
    signals: Option<Signals>,
    entrusted: Option<Entrusted>,
}

/// What stands before the cases.
#[derive(Serialize, PartialEq)]
#[serde(rename_all = "snake_case")]
enum CasesDoor {
    /// The cell is turned off.
    Off,
    /// The member signed in too long ago.
    SignInAgain,
    /// Not of the cell, and without an emergency access.
    Closed,
    Open,
}

#[derive(Serialize)]
struct Choice {
    id: &'static str,
    label: String,
}

/// What `pages/dashboard/staff/wellbeing_case.html` shows: the case the script
/// opened, and its line of the list as it is now.
#[derive(Serialize)]
struct CasePart {
    file: Option<CaseFile>,
    row: Option<Row>,
    /// The bot asks the member to sign in again before it shows a case.
    must_sign_in_again: bool,
    text: Texts,
}

/// What `pages/dashboard/staff/wellbeing_profile.html` shows.
#[derive(Serialize)]
struct ProfilePart {
    /// `None` when the bot didn't answer.
    file: Option<PersonFile>,
    /// Where what is written about them goes.
    here: String,
    must_sign_in_again: bool,
    text: Texts,
}

/// What `pages/dashboard/staff/wellbeing_review.html` shows.
#[derive(Serialize)]
struct ReviewPart {
    /// `None` when the bot didn't answer, or keeps the figures from the member.
    review: Option<CellReview>,
    text: Texts,
}

/// What `pages/dashboard/staff/wellbeing_bin.html` shows.
#[derive(Serialize)]
struct BinPart {
    /// The bot didn't answer.
    has_failed: bool,
    binned: Vec<Binned>,
    here: String,
    text: Texts,
}

/// What `pages/dashboard/staff/wellbeing_list.html` shows: the lines read again
/// once a case is added, or once the steps of the board changed.
#[derive(Serialize)]
struct ListPart {
    list: CaseList,
    people: Option<People>,
    text: Texts,
}

/// What `pages/dashboard/staff/wellbeing_signals.html` shows.
#[derive(Serialize)]
struct SignalsPart {
    waiting: Option<Signals>,
    here: String,
    text: Texts,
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

pub async fn wellbeing(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
) -> Result<Response, Failure> {
    let asked = asked.map_or_else(|_| Asked::default(), |Query(asked)| asked);
    match (asked.part.as_deref(), asked.open.as_deref()) {
        (Some("case"), Some(id)) => return opened_case(&engine, visit, id).await,
        (Some("bin"), _) => return bin(&engine, visit).await,
        (Some("review"), _) => return review(visit).await,
        (Some("list"), _) => return list(&engine, visit).await,
        (Some("signals"), _) => {
            let part = signals_of(&engine, &visit).await?;
            return Ok(visit.show_part(SIGNALS, PART, &part).await);
        }
        _ => {}
    }
    if let (Some("profile"), Some(subject)) = (asked.part.as_deref(), asked.subject.as_deref()) {
        return person_file(&engine, visit, subject).await;
    }
    let Some((shell, page)) = page_of(&engine, &visit, &asked).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    Ok(visit.show(TEMPLATE, &shell, NAME, &page).await)
}

/// The page, with what surrounds it; `None` for a server that isn't there.
async fn page_of(
    engine: &AEngine,
    visit: &Visit,
    asked: &Asked,
) -> Result<Option<(Shell, WellbeingPage)>, Failure> {
    let (shell, zone, status) = tokio::join!(
        page_frame::load(engine, &visit.member, PATH),
        visit.timezone(engine),
        read_answer_or_why::<Status>(wellbeing::status::read(
            visit.engine(),
            visit.member.clone()
        )),
    );
    let Some((shell, state)) = shell? else {
        return Ok(None);
    };
    let zone = zone?;
    let is_off = state.is_off(MODULE);
    let has_failed = !is_off
        && status
            .as_ref()
            .is_err_and(|refusal| refusal.status != StatusCode::FORBIDDEN);
    let cell = match status {
        Ok(status) if !is_off => {
            let files = MemberFiles::of(visit, &state);
            Some(cell(visit, &files, &zone, status, asked).await)
        }
        _ => None,
    };
    let page = WellbeingPage {
        is_off,
        modules: link_to(visit.guild_id(), "/modules"),
        has_failed,
        cell,
        text: texts(texts::TEXTS),
    };
    Ok(Some((shell, page)))
}

async fn cell(
    visit: &Visit,
    files: &MemberFiles<'_>,
    zone: &Tz,
    status: Status,
    asked: &Asked,
) -> Cell {
    let reads_log = status.is_director || status.is_team_member;
    // Asked as the page of the bot does: each only by who the bot answers.
    let in_cell = status.enabled && status.is_team_member;
    let sets = status.can_configure;
    let (
        cases,
        resources,
        accesses,
        profiles,
        panel_texts,
        channels,
        sources,
        config,
        previews,
        roles,
        (team, signals, entrusted),
    ) = tokio::join!(
        async {
            if status.has_case_access {
                Some(visit.ask_bot_or_why::<Cases>("/wellbeing/cases").await)
            } else {
                None
            }
        },
        async {
            if status.is_team_member {
                read_answer::<Resources>(wellbeing::help::read_resources(
                    visit.engine(),
                    visit.member.clone(),
                ))
                .await
            } else {
                None
            }
        },
        async {
            if reads_log {
                read_answer::<EmergencyAccesses>(emergency_accesses::read(
                    visit.engine(),
                    visit.member.clone(),
                ))
                .await
            } else {
                None
            }
        },
        async {
            if status.is_team_member && status.can_write_cases {
                read_answer::<Profiles>(wellbeing::profiles::read(
                    visit.engine(),
                    visit.member.clone(),
                ))
                .await
            } else {
                None
            }
        },
        async {
            if in_cell && status.report_enabled {
                read_answer::<PanelTexts>(wellbeing::help::read_panels(
                    visit.engine(),
                    visit.member.clone(),
                ))
                .await
            } else {
                None
            }
        },
        async {
            if in_cell || sets {
                form_choices::text_channels(visit).await
            } else {
                None
            }
        },
        async {
            if in_cell {
                read_answer::<CustomSources>(wellbeing::customization::read_sources(
                    visit.engine(),
                    visit.member.clone(),
                ))
                .await
            } else {
                None
            }
        },
        async {
            if sets {
                read_answer::<SavedConfig>(wellbeing::settings::read(
                    visit.engine(),
                    visit.member.clone(),
                ))
                .await
            } else {
                None
            }
        },
        async {
            if sets {
                read_answer::<AlertPreviews>(alert_preview::read(
                    visit.engine(),
                    visit.member.clone(),
                ))
                .await
            } else {
                None
            }
        },
        async {
            if sets {
                form_choices::roles(visit).await
            } else {
                None
            }
        },
        written_from(visit, &status),
    );
    let config = config.map(|answer| answer.config);
    let must_sign_in_again = matches!(
        &cases,
        Some(Err(refusal)) if refusal.code.as_deref() == Some(SIGN_IN_AGAIN)
    );
    let cases = cases
        .and_then(Result::ok)
        .map_or_else(Vec::new, |answer| answer.cases);
    let viewer = visit.member.session.user_id.as_str();
    let accesses = accesses.map_or_else(Vec::new, |answer| answer.logs);
    let now = Utc::now();
    // The members the page names: those an access is limited to, those the settings list.
    let set_apart = config.iter().flat_map(|config| {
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
    let limited_to: Vec<&str> = accesses
        .iter()
        .filter_map(|access| access.subject_user_id.as_deref())
        .chain(set_apart)
        .collect();
    let named = form_choices::members(visit, &limited_to).await;
    let requests = if status.enabled {
        access_requests::waiting(&accesses, viewer, files, &named, &now)
    } else {
        Vec::new()
    };
    let resources = resources.map_or_else(Vec::new, |answer| answer.resources);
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
    let shown = tabs::arrival(
        &status,
        &tabs,
        asked.case.is_some(),
        asked.profile.is_some(),
        asked.tab.as_deref(),
    );
    let on = status.enabled;
    let door = if !on {
        CasesDoor::Off
    } else if must_sign_in_again {
        CasesDoor::SignInAgain
    } else if !status.has_case_access {
        CasesDoor::Closed
    } else {
        CasesDoor::Open
    };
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
        people: profiles.filter(|_| door_is_open).map(|answer| {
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
        emergency: status
            .break_glass_expires_at
            .filter(|_| on && !status.is_team_member)
            .map(|until| Emergency {
                lasts: text_with(
                    "wb_break_glass_active_desc",
                    &[(
                        "time",
                        &until.with_timezone(zone).format("%H:%M:%S").to_string(),
                    )],
                ),
                id: status.break_glass_log_id.clone(),
            }),
        closing: status.dissolution_at.filter(|_| on).map(|date| Closing {
            title: text_with(
                "wb_dissolution_title",
                &[("date", &date_and_time(&date, zone))],
            ),
            asked_by: text_with(
                "wb_dissolution_desc",
                &[("name", status.dissolution_by_name.as_deref().unwrap_or("-"))],
            ),
        }),
        is_review_due: on && status.access_review_due,
        requests,
        needs_second_key: status.break_glass_approval,
        log: (on && reads_log)
            .then(|| AccessLog::of(&accesses, &status, viewer, files, &named, zone, &now)),
        help: in_cell.then(|| Help::of(resources)),
        panel: in_cell.then(|| {
            Panel::of(
                status.report_enabled,
                panel_texts.map_or_else(Vec::new, |answer| answer.templates),
                channels.clone().unwrap_or_default(),
            )
        }),
        settings: config.map(|config| {
            Settings::of(
                config,
                settings::Around {
                    shown: previews.map_or_else(HashMap::new, |answer| answer.previews),
                    roles: roles.unwrap_or_default(),
                    channels: channels.unwrap_or_default(),
                    named: &named,
                    zone,
                    is_review_due: status.access_review_due,
                },
            )
        }),
        new_case: (on && status.can_write_cases).then(|| {
            NewCase::of(
                custom,
                team.as_ref().map_or(&[][..], |team| &team.members[..]),
                viewer,
                zone,
            )
        }),
        signals: signals
            .filter(|_| door_is_open)
            .and_then(|answer| Signals::of(answer.signals, zone)),
        entrusted: entrusted
            .filter(|_| door_is_open)
            .and_then(|answer| Entrusted::of(answer.cases, custom)),
        custom: status
            .customization
            .clone()
            .filter(|_| in_cell)
            .map(|saved| {
                OwnWords::of(
                    saved,
                    sources.map_or_else(Vec::new, |answer| answer.sources),
                )
            }),
    }
}

/// What the page offers to who writes in the cases: the members of the cell a
/// new case may be given to, and what waits above the cases. The bot answers
/// the last two only once the cases are open to the member.
async fn written_from(
    visit: &Visit,
    status: &Status,
) -> (
    Option<Team>,
    Option<DistressSignals>,
    Option<EntrustedCases>,
) {
    if !(status.enabled && status.can_write_cases) {
        return (None, None, None);
    }
    let waiting = async {
        if status.has_case_access {
            tokio::join!(
                read_answer::<DistressSignals>(wellbeing::help::read_signals(
                    visit.engine(),
                    visit.member.clone()
                )),
                read_answer::<EntrustedCases>(wellbeing::network_cases::read(
                    visit.engine(),
                    visit.member.clone()
                )),
            )
        } else {
            (None, None)
        }
    };
    let (team, (signals, entrusted)) = tokio::join!(
        read_answer::<Team>(wellbeing::team::read(
            visit.engine(),
            visit.member.clone(),
            visit.request_to("/wellbeing/team")
        )),
        waiting
    );
    (team, signals, entrusted)
}

/// The case the script opens, read from the bot which writes the opening down.
async fn opened_case(engine: &AEngine, visit: Visit, id: &str) -> Result<Response, Failure> {
    let case = format!("/wellbeing/cases/{}", urlencoding::encode(id));
    let (shell, zone, status, opened, resources) = tokio::join!(
        page_frame::load(engine, &visit.member, PATH),
        visit.timezone(engine),
        read_answer::<Status>(wellbeing::status::read(
            visit.engine(),
            visit.member.clone()
        )),
        visit.ask_bot_or_why::<OpenedCase>(&case),
        read_answer::<Resources>(wellbeing::help::read_resources(
            visit.engine(),
            visit.member.clone()
        )),
    );
    let Some((_, state)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let zone = zone?;
    let must_sign_in_again = matches!(
        &opened,
        Err(refusal) if refusal.code.as_deref() == Some(SIGN_IN_AGAIN)
    );
    let (file, row) = match (status, opened) {
        (Some(status), Ok(opened)) => {
            let files = MemberFiles::of(&visit, &state);
            let no_custom = Customization::default();
            let custom = status.customization.as_ref().unwrap_or(&no_custom);
            let viewer = visit.member.session.user_id.as_str();
            let (team, pool) = written_with(&visit, &status, &opened).await;
            let around = Around {
                status: &status,
                custom,
                files: &files,
                zone: &zone,
                has_resources: resources.is_some_and(|answer| !answer.resources.is_empty()),
                viewer,
                team: team.as_ref().map_or(&[][..], |team| &team.members[..]),
                pool: pool.as_ref(),
            };
            (
                Some(CaseFile::of(&visit, &opened, &around).await),
                Some(case_file::row(&opened, custom, viewer)),
            )
        }
        _ => (None, None),
    };
    let part = CasePart {
        file,
        row,
        must_sign_in_again,
        text: texts(texts::TEXTS),
    };
    Ok(visit.show_part(CASE, PART, &part).await)
}

/// The file of notes the script opens, read from the bot which writes the
/// opening down. The viewer's own is never asked: the bot keeps it from them.
async fn person_file(engine: &AEngine, visit: Visit, subject: &str) -> Result<Response, Failure> {
    let viewer = visit.member.session.user_id.as_str();
    let is_self = subject == viewer;
    let path = format!("/wellbeing/profiles/{}", urlencoding::encode(subject));
    let subjects = [subject];
    let (zone, status, opened, named) = tokio::join!(
        visit.timezone(engine),
        read_answer::<Status>(wellbeing::status::read(
            visit.engine(),
            visit.member.clone()
        )),
        async {
            if is_self {
                Ok(OpenedProfile { profile: None })
            } else {
                visit.ask_bot_or_why::<OpenedProfile>(&path).await
            }
        },
        form_choices::members(&visit, &subjects),
    );
    let zone = zone?;
    let must_sign_in_again = matches!(
        &opened,
        Err(refusal) if refusal.code.as_deref() == Some(SIGN_IN_AGAIN)
    );
    let file = match (status, opened) {
        (Some(status), Ok(opened)) if status.can_write_cases => {
            let no_custom = Customization::default();
            let custom = status.customization.as_ref().unwrap_or(&no_custom);
            Some(PersonFile::of(
                subject,
                named
                    .get(subject)
                    .map(|member| member.display_name.as_str()),
                opened.profile.as_ref(),
                custom,
                viewer,
                &zone,
            ))
        }
        _ => None,
    };
    let here = link_to(visit.guild_id(), PATH);
    let part = ProfilePart {
        file,
        here: format!("{here}/profiles/{}", urlencoding::encode(subject)),
        must_sign_in_again,
        text: texts(texts::TEXTS),
    };
    Ok(visit.show_part(PROFILE, PART, &part).await)
}

/// Who a case may be given to: the cell, and the other cells of the network
/// for a referent there. The bot tells it to who writes in the cases only.
async fn written_with(
    visit: &Visit,
    status: &Status,
    opened: &OpenedCase,
) -> (Option<Team>, Option<NetworkPool>) {
    if !status.can_write_cases {
        return (None, None);
    }
    let pool = match opened.item.header.subject_user_id.as_deref() {
        Some(subject) => format!(
            "/wellbeing/network/pool?subjectUserId={}",
            urlencoding::encode(subject)
        ),
        None => "/wellbeing/network/pool".to_string(),
    };
    tokio::join!(
        read_answer::<Team>(wellbeing::team::read(
            visit.engine(),
            visit.member.clone(),
            visit.request_to("/wellbeing/team")
        )),
        visit.ask_bot::<NetworkPool>(&pool),
    )
}

/// The cases the cell threw away, which it still puts back.
async fn bin(engine: &AEngine, visit: Visit) -> Result<Response, Failure> {
    let part = bin_of(engine, &visit).await?;
    Ok(visit.show_part(BIN, PART, &part).await)
}

async fn bin_of(engine: &AEngine, visit: &Visit) -> Result<BinPart, Failure> {
    let (zone, binned) = tokio::join!(
        visit.timezone(engine),
        visit.ask_bot::<Cases>("/wellbeing/cases?trash=1"),
    );
    let zone = zone?;
    let viewer = visit.member.session.user_id.as_str();
    Ok(BinPart {
        has_failed: binned.is_none(),
        binned: binned.map_or_else(Vec::new, |answer| {
            case_list::bin(&answer.cases, viewer, &zone)
        }),
        here: link_to(visit.guild_id(), PATH),
        text: texts(texts::TEXTS),
    })
}

/// The cases and the people as they are now, without opening any.
async fn list(engine: &AEngine, visit: Visit) -> Result<Response, Failure> {
    let (zone, status, cases, profiles) = tokio::join!(
        visit.timezone(engine),
        read_answer::<Status>(wellbeing::status::read(
            visit.engine(),
            visit.member.clone()
        )),
        visit.ask_bot::<Cases>("/wellbeing/cases"),
        read_answer::<Profiles>(wellbeing::profiles::read(
            visit.engine(),
            visit.member.clone(),
        )),
    );
    let zone = zone?;
    let (Some(status), Some(Cases { cases })) = (status, cases) else {
        return Ok(StatusCode::BAD_GATEWAY.into_response());
    };
    let no_custom = Customization::default();
    let custom = status.customization.as_ref().unwrap_or(&no_custom);
    let viewer = visit.member.session.user_id.as_str();
    let part = ListPart {
        list: CaseList::of(&cases, &status, custom, viewer, None),
        people: profiles.map(|answer| People::of(&answer.profiles, &cases, custom, &zone, None)),
        text: texts(texts::TEXTS),
    };
    Ok(visit.show_part(LIST, PART, &part).await)
}

/// The distress signals nobody looked at yet.
async fn signals_of(engine: &AEngine, visit: &Visit) -> Result<SignalsPart, Failure> {
    let zone = visit.timezone(engine).await?;
    let signals = read_answer::<DistressSignals>(wellbeing::help::read_signals(
        visit.engine(),
        visit.member.clone(),
    ))
    .await;
    Ok(SignalsPart {
        waiting: signals.and_then(|answer| Signals::of(answer.signals, &zone)),
        here: link_to(visit.guild_id(), PATH),
        text: texts(texts::TEXTS),
    })
}

/// The cell in figures, counted again each time its tab opens.
async fn review(visit: Visit) -> Result<Response, Failure> {
    let (status, counted) = tokio::join!(
        read_answer::<Status>(wellbeing::status::read(
            visit.engine(),
            visit.member.clone()
        )),
        read_answer::<Review>(wellbeing::figures::read(
            visit.engine(),
            visit.member.clone(),
            visit.request_to("/wellbeing/stats")
        )),
    );
    let review = match counted {
        Some(counted) => {
            let carrying: Vec<&str> = counted
                .load
                .iter()
                .map(|entry| entry.user_id.as_str())
                .collect();
            let named = form_choices::members(&visit, &carrying).await;
            let no_custom = Customization::default();
            let custom = status
                .as_ref()
                .and_then(|status| status.customization.as_ref());
            Some(CellReview::of(
                &counted,
                custom.unwrap_or(&no_custom),
                &named,
            ))
        }
        None => None,
    };
    let part = ReviewPart {
        review,
        text: texts(texts::TEXTS),
    };
    Ok(visit.show_part(REVIEW, PART, &part).await)
}
