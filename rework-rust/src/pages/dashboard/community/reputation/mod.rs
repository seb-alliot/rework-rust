//! `/dashboard/{guild_id}/reputation`: the points the members give each other,
//! the roles they lead to and the rules of both. The address holds the filters.
mod answer;
mod history;
mod overview;
mod settings;
mod texts;
mod tiers;
mod writes;

use runique::{
    axum::{
        extract::rejection::{PathRejection, QueryRejection},
        response::Redirect,
    },
    http::request::Request as Page,
    prelude::*,
};

use crate::common::response::Failure;
use crate::guild::reputation::overview as guild_overview;
use crate::pages::dashboard::{
    layout::page_frame,
    shared::{
        emojis::Emojis,
        htmx_forms::is_from_htmx,
        measures::PageTab,
        member_visit::{Visit, render_page},
        page_links::{link_to, query_of},
        route_answers::{query_in, read_answer},
        shown_members::MemberFiles,
        side_status::StatusRow,
        translated_texts::{Texts, date_and_time, number, text, text_with, texts},
    },
};
use answer::Answer;
use history::History;
use overview::Overview;
use settings::Settings;
use tiers::Tiers;
pub use writes::{
    adjust_points, new_tier, remove_vote, reset_everyone, reset_member, save_settings, save_tiers,
};

const TEMPLATE: &str = "pages/dashboard/community/reputation.html";
/// What the tabs and the forms change: alone when htmx asks.
const PART: &str = "pages/dashboard/community/_reputation_content.html";
const PATH: &str = "/reputation";
const MODULE: &str = "reputation";
/// The most points the staff gives or takes at once, and the longest reason.
const MOST_POINTS: u32 = 1000;
const LONGEST_REASON: u32 = 200;

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Overview,
    History,
    Tiers,
    Settings,
}

impl Tab {
    const ALL: [(Self, &'static str, &'static str, &'static str); 4] = [
        (Self::Overview, "", "rep_tab_overview", "crown"),
        (Self::History, "history", "rep_tab_history", "clock"),
        (Self::Tiers, "tiers", "rep_tab_tiers", "award"),
        (Self::Settings, "settings", "rep_tab_settings", "settings"),
    ];
}

/// What the points are counted over.
#[derive(Clone, Copy, PartialEq)]
enum Period {
    Week,
    Month,
    All,
}

impl Period {
    const ALL: [Self; 3] = [Self::Week, Self::Month, Self::All];

    /// Any other name is all of it, as for the bot.
    fn named(name: Option<&str>) -> Self {
        Self::ALL
            .into_iter()
            .find(|period| Some(period.code()) == name)
            .unwrap_or(Self::All)
    }

    fn code(self) -> &'static str {
        match self {
            Self::Week => "week",
            Self::Month => "month",
            Self::All => "all",
        }
    }

    /// Nothing for the usual one.
    fn in_address(self) -> &'static str {
        if self == Self::All { "" } else { self.code() }
    }

    /// The links that change it, `to` being given what the address holds.
    fn links(shown: Self, to: impl Fn(&str) -> String) -> Vec<PageTab> {
        Self::ALL
            .into_iter()
            .map(|period| PageTab {
                label: text(match period {
                    Self::Week => "rep_period_week",
                    Self::Month => "rep_period_month",
                    Self::All => "rep_period_all",
                }),
                icon: "",
                href: to(period.in_address()),
                active: period == shown,
            })
            .collect()
    }
}

#[derive(Deserialize)]
pub struct InPath {
    tab: Option<String>,
}

#[derive(Default, Deserialize)]
pub struct Asked {
    period: Option<String>,
    member: Option<String>,
    cursor: Option<String>,
}

/// What `pages/dashboard/community/reputation.html` shows.
#[derive(Serialize)]
struct ReputationPage {
    /// Where the forms go.
    address: String,
    is_off: bool,
    modules: String,
    may_manage: bool,
    tabs: Vec<PageTab>,
    /// Empty when it can't be read.
    status: Vec<StatusRow>,
    /// One of them, the tab's; none when it can't be read.
    overview: Option<Overview>,
    history: Option<History>,
    tiers: Option<Tiers>,
    settings: Option<Settings>,
    /// The dialog that gives or takes points, for who may.
    adjustment: Option<Adjustment>,
    /// The panel of the emojis, which stays in the page as the tabs change.
    emojis: Option<Emojis>,
    text: Texts,
}

#[derive(Serialize)]
pub struct Adjustment {
    most: u32,
    refused: String,
    longest_reason: u32,
    /// As `components/actions/segmented.html` takes them.
    directions: [Direction; 2],
}

#[derive(Serialize)]
struct Direction {
    value: &'static str,
    label: String,
}

pub async fn reputation(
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
    let id = visit.guild_id();
    // From the file of a member, whose link names no tab.
    if let (Tab::Overview, Some(member)) = (tab, &asked.member) {
        let theirs = address(id, "/history", &[("member", member)]);
        return Ok(Redirect::to(&theirs).into_response());
    }
    let period = Period::named(asked.period.as_deref());
    // The ranking is only shown in its tab: elsewhere it names members.
    let ranked_over = if tab == Tab::Overview {
        period
    } else {
        Period::All
    };
    let path = format!("{PATH}?period={}", ranked_over.code());
    let (shell, zone, answer) = tokio::join!(
        page_frame::load(engine, &visit.member, PATH),
        visit.timezone(engine),
        read_answer::<Answer>(async {
            Ok::<_, Failure>(
                guild_overview::read(visit.engine(), visit.member.clone(), query_in(&path)?).await,
            )
        }),
    );
    let Some((shell, state)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let zone = zone?;
    let answer = answer.filter(|_| !state.is_off(MODULE));
    let may_manage = visit.member.access.can_manage_settings() || state.may_configure(MODULE);
    let is_whole = !is_from_htmx(&request.headers);
    let mut page = ReputationPage {
        address: link_to(id, PATH),
        is_off: state.is_off(MODULE),
        modules: link_to(id, "/modules"),
        may_manage,
        tabs: Tab::ALL
            .into_iter()
            .map(|(each, name, label, icon)| PageTab {
                label: text(label),
                icon,
                href: link_to(id, format!("{PATH}/{name}").trim_end_matches('/')),
                active: each == tab,
            })
            .collect(),
        status: answer
            .as_ref()
            .map_or_else(Vec::new, |answer| status_of(answer, &zone)),
        overview: None,
        history: None,
        tiers: None,
        settings: None,
        adjustment: (may_manage && matches!(tab, Tab::Overview | Tab::Settings))
            .then(Adjustment::new),
        emojis: (is_whole && may_manage && answer.is_some()).then(|| Emojis::of(id)),
        text: texts(texts::TEXTS),
    };
    if let Some(answer) = answer {
        let files = MemberFiles::of(visit, &state);
        match tab {
            Tab::Overview => page.overview = Some(overview::load(answer, &files, id, period)),
            Tab::History => {
                page.history = Some(history::load(visit, &answer, &files, &zone, &asked).await);
            }
            Tab::Tiers => page.tiers = Some(tiers::load(visit, answer).await),
            Tab::Settings => page.settings = Some(settings::load(visit, &state, answer).await),
        }
    }
    let (template, shell) = if is_whole {
        (TEMPLATE, Some(&shell))
    } else {
        (PART, None)
    };
    Ok(render_page(request, template, shell, "reputation", &page))
}

/// The address of a tab with its filters.
fn address(guild_id: &str, tab: &str, filters: &[(&str, &str)]) -> String {
    link_to(guild_id, &format!("{PATH}{tab}{}", query_of(filters)))
}

/// What is saved, thus what runs on Discord.
fn status_of(answer: &Answer, zone: &chrono_tz::Tz) -> Vec<StatusRow> {
    let Answer { config, stats, .. } = answer;
    [
        (
            "rep_status_daily_limit",
            text_with(
                "rep_status_daily_limit_value",
                &[("count", &config.daily_limit.to_string())],
            ),
        ),
        ("rep_votes_last_7_days", number(stats.votes_this_week)),
        ("rep_status_active_givers", number(stats.givers_this_week)),
        ("rep_status_tiers", config.tiers.len().to_string()),
        (
            "rep_status_guards",
            match config.guards() {
                0 => text("rep_guards_off"),
                guards => text_with("rep_guards_summary", &[("count", &guards.to_string())]),
            },
        ),
        (
            "rep_status_last_vote",
            stats.last_vote_at.map_or_else(
                || text("rep_status_never"),
                |date| date_and_time(&date, zone),
            ),
        ),
    ]
    .into_iter()
    .map(|(label, value)| StatusRow::of(label, value))
    .collect()
}

impl Adjustment {
    pub fn new() -> Self {
        let direction = |value, label| Direction {
            value,
            label: text(label),
        };
        Self {
            most: MOST_POINTS,
            refused: text_with(
                "rep_adjust_amount_error",
                &[("max", &MOST_POINTS.to_string())],
            ),
            longest_reason: LONGEST_REASON,
            directions: [
                direction("add", "rep_adjust_add"),
                direction("remove", "rep_adjust_remove"),
            ],
        }
    }
}
