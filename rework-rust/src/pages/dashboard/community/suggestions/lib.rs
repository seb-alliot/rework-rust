//! `/dashboard/{guild_id}/suggestions`: what the members suggest, what the staff
//! makes of it, and how both are done. The address holds the filters.
mod answer;
mod cards;
mod decision;
mod history;
mod queue;
mod routes;
mod settings;
mod texts;
pub mod voters;
mod writes;

use runique::{
    axum::extract::rejection::{PathRejection, QueryRejection},
    http::request::Request as Page,
    prelude::*,
};

use answer::Answer;
use base_web::response::Failure;
use cards::Reader;
use dashboard_frame::{
    layout::{page_frame, page_module::PageModule},
    people::shown_members::MemberFiles,
    visit::{
        member_visit::{Visit, render_page},
        server_choices,
    },
};
use decision::Decision;
use guild_suggestions::overview as guild_overview;
use history::History;
use list_pins::PinLists;
use queue::Queue;
use settings::Settings;
use tools::{
    answers::route_answers::read_answer,
    figures::measures::CountedTab,
    forms::form_choices::Choice,
    page::{
        page_links::{link_to, query_of},
        side_status::StatusRow,
    },
    writing::translated_texts::{Texts, date_and_time, number, text, text_with, texts},
};

pub use routes::routes;
pub use voters::voters;
pub use writes::{change_suggestion, pin, refresh_messages, save_settings, unpin};

const TEMPLATE: &str = "pages/dashboard/community/suggestions.html";

/// What the tabs and the forms change: alone when htmx asks.
const PART: &str = "pages/dashboard/community/_suggestions_content.html";

const PATH: &str = "/suggestions";

const MODULE: &str = "suggestions";

/// The form of the buttons that act at once: `_suggestions_content.html`.
const DEEDS: &str = "suggestion-deeds";

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Queue,
    All,
    Settings,
}

impl Tab {
    const ALL: [(Self, &'static str, &'static str, &'static str); 3] = [
        (Self::Queue, "", "suggestions_tab_queue", "inbox"),
        (Self::All, "all", "suggestions_tab_all", "list"),
        (
            Self::Settings,
            "settings",
            "suggestions_tab_settings",
            "settings",
        ),
    ];
}

#[derive(Deserialize)]
pub struct InPath {
    tab: Option<String>,
}

#[derive(Default, Deserialize)]
pub struct Asked {
    sort: Option<String>,
    status: Option<String>,
    category: Option<String>,
    member: Option<String>,
    cursor: Option<String>,
}

/// What `pages/dashboard/community/suggestions.html` shows.
#[derive(Serialize)]
struct SuggestionsPage {
    /// Where the forms go.
    address: String,
    is_off: bool,
    module: PageModule,
    may_manage: bool,
    tabs: Vec<CountedTab>,
    /// Empty when it can't be read.
    status: Vec<StatusRow>,
    /// One of them, the tab's; none when it can't be read.
    queue: Option<Queue>,
    history: Option<History>,
    settings: Option<Settings>,
    /// The dialog that decides, for who may.
    decision: Option<Decision>,
    /// With the dialog of the votes.
    shows_voters: bool,
    text: Texts,
}

pub async fn suggestions(
    Extension(engine): Extension<AEngine>,
    in_path: Result<Path<InPath>, PathRejection>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let in_path = in_path.ok().and_then(|Path(InPath { tab })| tab);
    let Query(asked) = asked.unwrap_or_default();
    let name = in_path.unwrap_or_default();
    show(&engine, &visit, request, &name, &asked).await
}

/// The tab `name` of the page, or its part for htmx.
async fn show(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    name: &str,
    asked: &Asked,
) -> Result<Response, Failure> {
    let Some((tab, ..)) = Tab::ALL.into_iter().find(|(_, each, ..)| *each == name) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let (shell, zone, answer, channels) = tokio::join!(
        page_frame::load_asked(engine, &visit.member, PATH, &request.headers),
        visit.timezone(engine),
        read_answer::<Answer>(guild_overview::read(visit.engine(), visit.member.clone())),
        server_choices::writable_channels(visit),
    );
    let Some((shell, state)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let zone = zone?;
    let answer = answer.filter(|_| !state.is_off(MODULE));
    let access = visit.member.access;
    let is_admin = access.can_manage_settings();
    let settles = state.may_settle(MODULE, access);
    let id = visit.guild_id();
    let pending = answer.as_ref().map_or(0, |answer| answer.stats.pending);
    let shows_voters = answer.as_ref().is_some_and(|all| {
        let config = &all.config;
        config.show_voters && (is_admin || config.voters_for_moderators && settles)
    });
    let mut page = SuggestionsPage {
        address: link_to(id, PATH),
        is_off: state.is_off(MODULE),
        module: PageModule::of(&state, id, MODULE, PATH),
        may_manage: is_admin || state.may_configure(MODULE),
        tabs: Tab::ALL
            .into_iter()
            .map(|(each, name, label, icon)| CountedTab {
                label: text(label),
                icon,
                href: link_to(id, format!("{PATH}/{name}").trim_end_matches('/')),
                active: each == tab,
                count: (each == Tab::Queue && pending > 0).then(|| number(pending)),
            })
            .collect(),
        status: answer.as_ref().map_or_else(Vec::new, |answer| {
            status_of(answer, channels.as_deref(), &zone)
        }),
        queue: None,
        history: None,
        settings: None,
        decision: answer
            .as_ref()
            .filter(|_| settles && tab != Tab::Settings)
            .map(|answer| Decision::of(answer.config.require_comment)),
        shows_voters: shows_voters && tab != Tab::Settings,
        text: texts(texts::TEXTS),
    };
    if let Some(answer) = answer {
        if tab == Tab::Settings {
            page.settings = Some(settings::load(visit, &state, answer, channels).await);
        } else {
            let reader = Reader {
                guild_id: id,
                zone,
                settles,
                deletes: is_admin || state.may_delete(MODULE),
                sees_voters: shows_voters,
                files: MemberFiles::of(visit, &state),
                lists: PinLists::load(visit, &state, MODULE).await,
            };
            if tab == Tab::Queue {
                page.queue = Some(queue::load(answer, &reader, asked));
            } else {
                page.history = Some(history::load(visit, &answer, &reader, asked).await);
            }
        }
    }
    let template = if shell.is_some() { TEMPLATE } else { PART };
    Ok(render_page(
        request,
        template,
        shell.as_ref(),
        "suggestions",
        &page,
    ))
}

/// The address of a tab with its filters.
fn address(guild_id: &str, tab: &str, filters: &[(&str, &str)]) -> String {
    link_to(guild_id, &format!("{PATH}{tab}{}", query_of(filters)))
}

/// What is saved, thus what runs on Discord.
fn status_of(
    answer: &Answer,
    channels: Option<&[Choice]>,
    zone: &runique::chrono_tz::Tz,
) -> Vec<StatusRow> {
    let Answer { config, stats, .. } = answer;
    let one_of = |is_first, first: &str, second: &str| text(if is_first { first } else { second });
    let counted = |label: &str, count: usize| text_with(label, &[("count", &count.to_string())]);
    let none = || text("suggestions_status_none");
    let channel = match (&config.channel_id, channels) {
        (None, _) => text("suggestions_channel_fallback"),
        (Some(_), None) => "-".to_string(),
        (Some(id), Some(channels)) => channels
            .iter()
            .find(|channel| channel.id == *id)
            .map_or_else(
                || text("suggestions_channel_unknown"),
                |channel| channel.name.clone(),
            ),
    };
    let (roles, guards) = (config.allowed_role_ids.len(), config.guards());
    [
        ("suggestions_status_channel", channel),
        ("suggestions_status_pending_label", number(stats.pending)),
        (
            "suggestions_status_comment",
            one_of(
                config.require_comment,
                "suggestions_status_required",
                "suggestions_status_optional",
            ),
        ),
        (
            "suggestions_status_votes_after",
            one_of(
                config.vote_while_approved,
                "suggestions_status_open",
                "suggestions_status_closed",
            ),
        ),
        (
            "suggestions_status_who",
            match roles {
                0 => text("suggestions_status_everyone"),
                _ => counted("suggestions_status_roles", roles),
            },
        ),
        (
            "suggestions_status_threshold",
            config.vote_threshold.map_or_else(none, |votes| {
                text_with(
                    "suggestions_status_threshold_value",
                    &[("count", &votes.to_string())],
                )
            }),
        ),
        (
            "suggestions_status_guards",
            match guards {
                0 => none(),
                _ => counted("suggestions_guards_summary", guards),
            },
        ),
        (
            "suggestions_status_last",
            stats.last_created_at.map_or_else(
                || text("suggestions_status_never"),
                |date| date_and_time(&date, zone),
            ),
        ),
    ]
    .into_iter()
    .map(|(label, value)| StatusRow::of(label, value))
    .collect()
}
