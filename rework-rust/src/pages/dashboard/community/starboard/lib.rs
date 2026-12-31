//! `/dashboard/{guild_id}/starboard`: the messages the members like the most,
//! posted again in a channel of their own. The address holds the filters.
mod answer;
mod cards;
mod entries;
mod overview;
mod routes;
mod settings;
mod texts;
mod writes;

pub use routes::routes;
use runique::{
    axum::extract::rejection::{PathRejection, QueryRejection},
    http::request::Request as Page,
    prelude::*,
};

use answer::Answer;
use base_web::response::Failure;
use cards::{Reader, named};
use dashboard_frame::{
    layout::{page_frame, page_module::PageModule},
    people::shown_members::MemberFiles,
    visit::{
        member_visit::{Visit, render_page},
        server_choices,
    },
};
use entries::Entries;
use guild_starboard::showing::overview as guild_overview;
use overview::Overview;
use settings::Settings;
use tools::{
    answers::route_answers::read_answer,
    discord::emojis::Emojis,
    figures::measures::CountedTab,
    forms::{form_choices::Choice, htmx_forms::is_from_htmx},
    page::{
        page_links::{link_to, query_of},
        side_status::StatusRow,
    },
    writing::translated_texts::{Texts, date_and_time, number, text, text_with, texts},
};
pub use writes::{change_entry, exclude_author, new_threshold, new_tier, save_settings};

const TEMPLATE: &str = "pages/dashboard/community/starboard.html";
/// What the tabs and the forms change: alone when htmx asks.
const PART: &str = "pages/dashboard/community/_starboard_content.html";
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
    /// Where the forms go.
    address: String,
    is_off: bool,
    module: PageModule,
    may_manage: bool,
    tabs: Vec<CountedTab>,
    /// Empty when it can't be read.
    status: Vec<StatusRow>,
    /// One of them, the tab's; none when it can't be read.
    overview: Option<Overview>,
    entries: Option<Entries>,
    settings: Option<Settings>,
    /// The panel of the emojis, which stays in the page as the tabs change.
    emojis: Option<Emojis>,
    text: Texts,
}

pub async fn starboard(
    Extension(engine): Extension<AEngine>,
    in_path: Result<Path<InPath>, PathRejection>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let in_path = in_path.ok().and_then(|Path(InPath { tab })| tab);
    let Query(asked) = asked.unwrap_or_default();
    let name = in_path.unwrap_or_default();
    show(&engine, &visit, request, &name, asked).await
}

/// The tab `name` of the page, or its part for htmx.
async fn show(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    name: &str,
    asked: Asked,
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
    let channels = channels.unwrap_or_default();
    let access = visit.member.access;
    let id = visit.guild_id();
    let may_manage = access.can_manage_settings() || state.may_configure(MODULE);
    let advice = answer.as_ref().and_then(|answer| {
        let channel = named(answer.config.channel_id.as_deref(), &channels);
        overview::advice(answer, &channel)
    });
    let is_whole = !is_from_htmx(&request.headers);
    let mut page = StarboardPage {
        address: link_to(id, PATH),
        is_off: state.is_off(MODULE),
        module: PageModule::of(&state, id, MODULE, PATH),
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
        emojis: (is_whole && may_manage && answer.is_some()).then(|| Emojis::of(id)),
        text: texts(texts::TEXTS),
    };
    if let Some(mut answer) = answer {
        if tab == Tab::Settings {
            page.settings = Some(settings::load(visit, &state, answer, channels).await);
        } else {
            let reader = Reader {
                guild_id: id,
                zone,
                files: MemberFiles::of(visit, &state),
                settles: state.may_settle(MODULE, access),
                may_manage,
                excluded: std::mem::take(&mut answer.config.blocked_user_ids),
                channels,
            };
            if tab == Tab::Overview {
                page.overview = Some(overview::load(answer, advice, &reader));
            } else {
                let threshold = answer.config.threshold;
                page.entries = Some(entries::load(visit, threshold, &reader, &asked).await);
            }
        }
    }
    let template = if shell.is_some() { TEMPLATE } else { PART };
    Ok(render_page(
        request,
        template,
        shell.as_ref(),
        "starboard",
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
    channels: &[Choice],
    zone: &runique::chrono_tz::Tz,
) -> Vec<StatusRow> {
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
