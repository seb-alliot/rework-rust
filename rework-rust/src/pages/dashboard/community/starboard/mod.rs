//! `/dashboard/{guild_id}/starboard`: the messages the members like the most,
//! posted again in a channel of their own. The address holds the filters.
mod answer;
mod cards;
mod entries;
mod overview;
mod settings;
mod texts;

use runique::{
    axum::extract::rejection::{PathRejection, QueryRejection},
    prelude::*,
};

use crate::common::response::Failure;
use crate::guild::starboard::overview as guild_overview;
use crate::pages::dashboard::{
    layout::page_frame,
    shared::{
        form_choices::{self, Choice},
        measures::CountedTab,
        member_visit::Visit,
        page_links::{link_to, query_of},
        route_answers::read_answer,
        shown_members::MemberFiles,
        side_status::StatusRow,
        translated_texts::{Texts, date_and_time, number, text, text_with, texts},
    },
};
use answer::Answer;
use cards::{Reader, named};
use entries::Entries;
use overview::Overview;
use settings::Settings;

const TEMPLATE: &str = "pages/dashboard/community/starboard.html";
const PATH: &str = "/starboard";
const MODULE: &str = "starboard";

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Overview,
    Entries,
    Settings,
}

impl Tab {
    const ALL: [(Self, &'static str, &'static str, &'static str); 3] = [
        (Self::Overview, "", "starboard_tab_overview", "star"),
        (Self::Entries, "entries", "starboard_tab_entries", "list"),
        (
            Self::Settings,
            "settings",
            "starboard_tab_settings",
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
    period: Option<String>,
    sort: Option<String>,
    channel: Option<String>,
    member: Option<String>,
    cursor: Option<String>,
}

/// What `pages/dashboard/community/starboard.html` shows.
#[derive(Serialize)]
struct StarboardPage {
    is_off: bool,
    modules: String,
    may_manage: bool,
    tabs: Vec<CountedTab>,
    /// Empty when it can't be read.
    status: Vec<StatusRow>,
    /// One of them, the tab's; none when it can't be read.
    overview: Option<Overview>,
    entries: Option<Entries>,
    settings: Option<Settings>,
    text: Texts,
}

pub async fn starboard(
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
    let channels = channels.unwrap_or_default();
    let access = visit.member.access;
    let id = visit.guild_id();
    let may_manage = access.can_manage_settings() || state.may_configure(MODULE);
    let advice = answer.as_ref().and_then(|answer| {
        let channel = named(answer.config.channel_id.as_deref(), &channels);
        overview::advice(answer, &channel)
    });
    let mut page = StarboardPage {
        is_off: state.is_off(MODULE),
        modules: link_to(id, "/modules"),
        may_manage,
        tabs: Tab::ALL
            .into_iter()
            .map(|(each, name, label, icon)| CountedTab {
                label: text(label),
                icon,
                href: link_to(id, format!("{PATH}/{name}").trim_end_matches('/')),
                active: each == tab,
                count: (each == Tab::Overview && advice.is_some()).then(|| number(1)),
            })
            .collect(),
        status: answer
            .as_ref()
            .map_or_else(Vec::new, |answer| status_of(answer, &channels, &zone)),
        overview: None,
        entries: None,
        settings: None,
        text: texts(texts::TEXTS),
    };
    if let Some(answer) = answer {
        if tab == Tab::Settings {
            page.settings = Some(settings::load(&visit, &state, answer, channels).await);
        } else {
            let reader = Reader {
                guild_id: id,
                zone,
                files: MemberFiles::of(&visit, &state),
                settles: state.may_settle(MODULE, access),
                may_manage,
                excluded: answer.config.blocked_user_ids.clone(),
                channels,
            };
            if tab == Tab::Overview {
                page.overview = Some(overview::load(answer, advice, &reader));
            } else {
                let threshold = answer.config.threshold;
                page.entries = Some(entries::load(&visit, threshold, &reader, &asked).await);
            }
        }
    }
    Ok(visit.show(TEMPLATE, &shell, "starboard", &page).await)
}

/// The address of a tab with its filters.
fn address(guild_id: &str, tab: &str, filters: &[(&str, &str)]) -> String {
    link_to(guild_id, &format!("{PATH}{tab}{}", query_of(filters)))
}

/// What is saved, thus what runs on Discord.
fn status_of(answer: &Answer, channels: &[Choice], zone: &chrono_tz::Tz) -> Vec<StatusRow> {
    let Answer { config, stats, .. } = answer;
    let with = |name: &str, key: &str, value: i64| text_with(name, &[(key, &value.to_string())]);
    let counted = |name: &str, count: usize| text_with(name, &[("count", &count.to_string())]);
    let none = || text("starboard_status_none");
    let rewards: Vec<String> = [
        ("starboard_status_reward_xp", "xp", config.reward_xp),
        (
            "starboard_status_reward_coins",
            "coins",
            config.reward_coins,
        ),
    ]
    .into_iter()
    .filter(|(.., value)| *value > 0)
    .map(|(name, key, value)| with(name, key, value))
    .collect();
    [
        (
            "starboard_status_channel",
            named(config.channel_id.as_deref(), channels),
        ),
        (
            "starboard_status_threshold",
            with(
                "starboard_status_threshold_value",
                "count",
                config.threshold,
            ),
        ),
        (
            "starboard_status_votes",
            text(if config.downvote_emojis.is_empty() {
                "starboard_status_votes_up_only"
            } else {
                "starboard_status_votes_both"
            }),
        ),
        (
            "starboard_status_scope",
            match config.watched_channels.len() {
                0 => text("starboard_status_scope_all"),
                some => counted("starboard_status_scope_some", some),
            },
        ),
        (
            "starboard_status_reward",
            if rewards.is_empty() {
                none()
            } else {
                rewards.join(", ")
            },
        ),
        ("starboard_status_tiers", config.tiers.len().to_string()),
        (
            "starboard_status_guards",
            match config.guards() {
                0 => none(),
                guards => counted("starboard_guards_summary", guards),
            },
        ),
        ("starboard_status_on_board", number(stats.on_board)),
        (
            "starboard_status_last",
            stats.last_posted_at.map_or_else(
                || text("starboard_status_never"),
                |date| date_and_time(&date, zone),
            ),
        ),
    ]
    .into_iter()
    .map(|(label, value)| StatusRow::of(label, value))
    .collect()
}
