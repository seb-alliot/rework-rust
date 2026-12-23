//! `/dashboard/{guild_id}/suggestions`: what the members suggest, what the staff
//! makes of it, and how both are done. The address holds the filters.
mod answer;
mod cards;
mod history;
mod queue;
mod settings;
mod texts;

use runique::{
    axum::extract::rejection::{PathRejection, QueryRejection},
    prelude::*,
};

use crate::common::response::Failure;
use crate::guild::suggestions::overview as guild_overview;
use crate::pages::dashboard::{
    layout::page_frame,
    shared::{
        form_choices::{self, Choice},
        list_pins::PinLists,
        measures::CountedTab,
        member_visit::Visit,
        page_links::{link_to, query_of},
        route_answers::read_answer,
        shown_members::MemberFiles,
        side_status::StatusRow,
        translated_texts::{Texts, date_and_time, number, text, text_with, texts},
    },
};
use answer::{Answer, Status};
use cards::Reader;
use history::History;
use queue::Queue;
use settings::Settings;

const TEMPLATE: &str = "pages/dashboard/community/suggestions.html";
const PATH: &str = "/suggestions";
const MODULE: &str = "suggestions";
/// The longest answer to a suggestion.
const LONGEST_RESPONSE: u32 = 1000;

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
    is_off: bool,
    modules: String,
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
    /// The one of its votes.
    voters: Option<Voters>,
    text: Texts,
}

#[derive(Serialize)]
struct Voters {
    /// Where the file of a member is, `{user}` being them; empty for who may not
    /// see them.
    files: String,
}

#[derive(Serialize)]
struct Decision {
    needs_comment: bool,
    longest: u32,
    too_long: String,
    /// As `components/actions/segmented.html` takes them.
    choices: Vec<StatusChoice>,
}

#[derive(Serialize)]
struct StatusChoice {
    value: &'static str,
    label: String,
}

pub async fn suggestions(
    Extension(engine): Extension<AEngine>,
    in_path: Result<Path<InPath>, PathRejection>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
) -> Result<Response, Failure> {
    let in_path = in_path.ok().and_then(|Path(InPath { tab })| tab);
    let Query(asked) = asked.unwrap_or_default();
    let name = in_path.as_deref().unwrap_or_default();
    let Some((tab, ..)) = Tab::ALL.into_iter().find(|(_, each, ..)| *each == name) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let (shell, zone, answer, channels) = tokio::join!(
        page_frame::load(&engine, &visit.member, PATH),
        visit.timezone(&engine),
        read_answer::<Answer>(guild_overview::read(visit.engine(), visit.member.clone())),
        form_choices::writable_channels(&visit),
    );
    let Some((shell, state)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let zone = zone?;
    let answer = answer.filter(|_| !state.is_off(MODULE));
    let access = visit.member.access;
    let is_admin = access.can_manage_settings();
    let sees_members = is_admin || state.may_view("members");
    let settles = state.may_settle(MODULE, access);
    let id = visit.guild_id();
    let pending = answer.as_ref().map_or(0, |answer| answer.stats.pending);
    let shows_voters = settles && answer.as_ref().is_some_and(|all| all.config.show_voters);
    let mut page = SuggestionsPage {
        is_off: state.is_off(MODULE),
        modules: link_to(id, "/modules"),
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
        voters: (shows_voters && tab != Tab::Settings).then(|| Voters {
            files: if sees_members {
                link_to(id, "/members/{user}")
            } else {
                String::new()
            },
        }),
        text: texts(texts::TEXTS),
    };
    if let Some(answer) = answer {
        if tab == Tab::Settings {
            page.settings = Some(settings::load(&visit, &state, answer).await);
        } else {
            let reader = Reader {
                guild_id: id,
                zone,
                settles,
                deletes: is_admin || state.may_delete(MODULE),
                sees_voters: shows_voters,
                files: MemberFiles::of(&visit, &state),
                lists: PinLists::load(&visit, &state, MODULE).await,
            };
            if tab == Tab::Queue {
                page.queue = Some(queue::load(answer, &reader, &asked));
            } else {
                page.history = Some(history::load(&visit, &answer, &reader, &asked).await);
            }
        }
    }
    Ok(visit.show(TEMPLATE, &shell, "suggestions", &page).await)
}

/// The address of a tab with its filters.
fn address(guild_id: &str, tab: &str, filters: &[(&str, &str)]) -> String {
    link_to(guild_id, &format!("{PATH}{tab}{}", query_of(filters)))
}

/// What is saved, thus what runs on Discord.
fn status_of(answer: &Answer, channels: Option<&[Choice]>, zone: &chrono_tz::Tz) -> Vec<StatusRow> {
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

impl Decision {
    fn of(needs_comment: bool) -> Self {
        let choice = |status: Status, label: &str| StatusChoice {
            value: status.code(),
            label: text(label),
        };
        Self {
            needs_comment,
            longest: LONGEST_RESPONSE,
            too_long: text_with(
                "suggestions_decision_comment_too_long",
                &[("max", &LONGEST_RESPONSE.to_string())],
            ),
            choices: Status::ALL
                .into_iter()
                .filter(|status| *status != Status::Pending)
                .map(|status| choice(status, status.label()))
                // Only for one already decided: `decision.js` hides it.
                .chain([choice(Status::Pending, "suggestions_decision_reopen")])
                .collect(),
        }
    }
}
