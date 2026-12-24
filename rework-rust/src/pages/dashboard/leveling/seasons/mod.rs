//! `/dashboard/{guild_id}/seasons`: a ranking of the XP earned over a while,
//! with rewards at its end. The address holds the tab (`?tab=all`), the form
//! (`?new=1`, `?edit={id}`), the final ranking shown (`?board={id}`) and the
//! measure compared (`?metric=`).
mod announcements;
mod answer;
mod form;
mod prizes;
mod standings;
mod writes;

use chrono::TimeDelta;
use chrono_tz::Tz;
use runique::{
    axum::extract::rejection::QueryRejection, http::request::Request as Page, prelude::*,
};

use crate::common::response::Failure;
use crate::formulaires::leveling::SeasonDetails;
use crate::guild::access::Own;
use crate::guild::leveling::season_reading;
use crate::pages::dashboard::shared::route_answers::{path_with, read_answer};
use crate::pages::dashboard::{
    layout::page_frame::{self, Overview, Shell},
    shared::{
        assignable_roles::AssignableRoles,
        charts::{Chart, Kind, Plot, Series},
        form_choices::{self, Choice, channel_name},
        htmx_forms::is_from_htmx,
        measures::{MetricTab, PageTab},
        member_visit::{Visit, render_page},
        page_links::link_to,
        translated_texts::{Texts, day, day_and_time, number, text, text_with, texts},
    },
};
use answer::{Answer, Season, Stats, Status};
use form::Editor;
use prizes::Prizes;
use standings::{Leaderboards, Standing};
pub(in crate::pages::dashboard) use writes::instant;
pub use writes::{change_season, new_line, save_season};

const TEMPLATE: &str = "pages/dashboard/leveling/seasons.html";
/// What the buttons and the form change, for htmx.
const PART: &str = "pages/dashboard/leveling/_seasons_content.html";
const PATH: &str = "/seasons";
const MODULE: &str = "seasons";
const ECONOMY: &str = "economy";
const ALL: &str = "all";
const PODIUM: usize = 3;
/// What is left when the page says that a season ends soon.
const SOON: TimeDelta = TimeDelta::hours(24);
const BAR_COLOR: &str = "var(--series-1)";

const TEXTS: &[&str] = &[
    "common_cancel",
    "common_close",
    "mp_module_off_title",
    "nav_modules",
    "sea_announce_channel_hint",
    "sea_announce_channel_label",
    "sea_announce_channel_none",
    "sea_auto_renew_desc",
    "sea_auto_renew_label",
    "sea_board_empty",
    "sea_btn_delete",
    "sea_btn_edit",
    "sea_btn_end_season",
    "sea_btn_new_season",
    "sea_btn_retry_rewards",
    "sea_btn_start",
    "sea_btn_start_now",
    "sea_btn_view_current",
    "sea_btn_view_ranking",
    "sea_current_ranking",
    "sea_current_ranking_rp",
    "sea_editor_explainer",
    "sea_empty_cta",
    "sea_empty_desc",
    "sea_empty_title",
    "sea_field_end_date",
    "sea_field_name",
    "sea_field_start_date",
    "sea_load_error",
    "sea_name_ph",
    "sea_no_active_title",
    "sea_page_desc",
    "sea_page_title",
    "sea_progress_aria",
    "sea_ranking_empty_desc",
    "sea_ranking_empty_title",
    "sea_ranking_hint",
    "sea_ranking_rp_hint",
    "sea_recap_cta",
    "sea_recap_empty",
    "sea_recap_rewards",
    "sea_reminder_desc",
    "sea_reminder_label",
    "sea_reminder_needs_channel",
    "sea_retry",
    "sea_reward_add",
    "sea_reward_coins_label",
    "sea_reward_rank_label",
    "sea_reward_role_label",
    "sea_rewards_desc",
    "sea_rewards_economy_off",
    "sea_rewards_heading",
    "sea_rewards_none",
    "sea_role_none",
    "sea_rotate_hint",
    "sea_rotate_label",
    "sea_start_blocked",
    "sea_stat_days_left",
    "sea_stat_participants",
    "sea_stat_xp",
    "sea_stats_desc",
    "sea_stats_heading",
    "sea_stats_last_hint",
    "sea_stats_tabs_label",
    "sea_status_title",
    "sea_tabs_label",
    "sea_tier_add",
    "sea_tier_xp_label",
    "sea_tiers_desc",
    "sea_tiers_heading",
    "sea_top_role_hint",
    "sea_top_role_label",
];

/// A figure of a season: its key, its label, and how to read it.
type Measure = (&'static str, &'static str, fn(&Stats) -> i64);

/// The figures of an ended season that can be compared.
const MEASURES: [Measure; 3] = [
    ("participants", "sea_stats_participants", |stats| {
        stats.participants
    }),
    ("totalXp", "sea_stats_total_xp", |stats| stats.total_xp),
    ("topXp", "sea_stats_top_xp", |stats| stats.top_xp),
];

#[derive(Default, Deserialize)]
pub struct Asked {
    tab: Option<String>,
    new: Option<String>,
    edit: Option<String>,
    board: Option<String>,
    metric: Option<String>,
}

/// What `pages/dashboard/leveling/_seasons_content.html` shows.
#[derive(Serialize)]
struct SeasonsPage {
    is_off: bool,
    modules: String,
    address: String,
    /// What is asked after it, sent back by the buttons.
    asked: String,
    may_manage: bool,
    /// `None` when the bot doesn't answer.
    content: Option<Content>,
    text: Texts,
}

#[derive(Serialize)]
struct Content {
    tabs: Vec<PageTab>,
    facts: Vec<Fact>,
    /// One of these is shown.
    editor: Option<Editor>,
    board: Option<Board>,
    now: Option<Now>,
    all: Option<All>,
}

/// A line of the panel on the side.
#[derive(Serialize)]
struct Fact {
    label: String,
    value: String,
}

/// The final ranking of an ended season.
#[derive(Serialize)]
struct Board {
    title: String,
    period: String,
    close: String,
    /// `None` when the bot doesn't answer.
    standings: Option<Vec<Standing>>,
    ranked: Vec<Standing>,
}

/// The tab of the season under way.
#[derive(Serialize)]
struct Now {
    running: Option<Running>,
    next: Option<Next>,
    recap: Option<Recap>,
}

#[derive(Serialize)]
struct Running {
    advice: Vec<Advice>,
    head: Head,
    end_question: String,
    percent: i64,
    progress: String,
    left: String,
    participants: String,
    total_xp: String,
    days_left: String,
    prizes: Prizes,
    standings: Vec<Standing>,
    ranked: Vec<Standing>,
}

#[derive(Serialize)]
struct Head {
    id: String,
    title: String,
    number: String,
    status: String,
    tone: &'static str,
    period: String,
}

#[derive(Serialize)]
struct Advice {
    level: &'static str,
    title: String,
    text: String,
    /// The label of the button to the form, if it can solve it.
    action: Option<String>,
}

#[derive(Serialize)]
struct Next {
    id: String,
    title: String,
    text: String,
    start_question: String,
}

/// What the last season gave, while none is under way.
#[derive(Serialize)]
struct Recap {
    head: Head,
    board: String,
    /// `None` when the bot doesn't answer.
    podium: Option<Vec<Standing>>,
    prizes: Prizes,
}

#[derive(Serialize)]
struct All {
    /// With two ended seasons at least.
    comparison: Option<Comparison>,
    seasons: Vec<Row>,
    /// A single season runs at a time.
    may_start: bool,
}

#[derive(Serialize)]
struct Comparison {
    metrics: Vec<MetricTab>,
    chart: Chart,
}

#[derive(Serialize)]
struct Row {
    head: Head,
    is_active: bool,
    is_upcoming: bool,
    participants: Option<String>,
    prizes: Prizes,
    board: String,
    start_question: String,
    delete_question: String,
}

/// What the page is made from.
struct Reader<'a> {
    answer: &'a Answer,
    roles: &'a AssignableRoles,
    channels: Vec<Choice>,
    economy_is_on: bool,
    may_manage: bool,
    guild_id: &'a str,
    address: &'a str,
    zone: Tz,
}

/// What every answer of the page reads.
struct Loaded {
    shell: Shell,
    state: Overview,
    /// `None` when it can't be read.
    answer: Option<Answer>,
    roles: AssignableRoles,
    channels: Vec<Choice>,
    zone: Tz,
    guild_id: String,
    address: String,
    may_manage: bool,
}

pub async fn seasons(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let Query(asked) = asked.unwrap_or_default();
    let Some(loaded) = load(&engine, &visit).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    show(&visit, request, &asked, loaded, None).await
}

/// `None` for a server the database doesn't know.
async fn load(engine: &AEngine, visit: &Visit) -> Result<Option<Loaded>, Failure> {
    let (shell, answer, channels, roles, zone) = tokio::join!(
        page_frame::load(engine, &visit.member, PATH),
        read_answer::<Answer>(season_reading::read(
            visit.engine(),
            Own(visit.member.clone())
        )),
        form_choices::writable_channels(visit),
        AssignableRoles::ask(visit),
        visit.timezone(engine),
    );
    let Some((shell, state)) = shell? else {
        return Ok(None);
    };
    let mut answer = answer;
    let rights = answer
        .as_mut()
        .and_then(|answer| answer.bot_role_access.take());
    Ok(Some(Loaded {
        may_manage: visit.member.access.can_manage_settings() || state.may_configure(MODULE),
        address: link_to(visit.guild_id(), PATH),
        guild_id: visit.guild_id().to_string(),
        channels: channels.unwrap_or_default(),
        roles: roles.given_by(rights),
        zone: zone?,
        shell,
        state,
        answer,
    }))
}

impl Loaded {
    fn reader<'a>(&'a self, answer: &'a Answer) -> Reader<'a> {
        Reader {
            answer,
            roles: &self.roles,
            channels: self.channels.clone(),
            economy_is_on: self.state.is_on(ECONOMY),
            may_manage: self.may_manage,
            guild_id: &self.guild_id,
            address: &self.address,
            zone: self.zone,
        }
    }
}

/// The page, or its part for htmx. `sent`: the season that was refused.
async fn show(
    visit: &Visit,
    request: Page,
    asked: &Asked,
    loaded: Loaded,
    sent: Option<SeasonDetails>,
) -> Result<Response, Failure> {
    let content = match &loaded.answer {
        None => None,
        Some(answer) => {
            let ranking = match answer.ranking_wanted(asked) {
                Some(id) => {
                    read_answer(async {
                        season_reading::read_leaderboard(
                            visit.engine(),
                            Own(visit.member.clone()),
                            path_with("season_id", id)?,
                        )
                        .await
                    })
                    .await
                }
                None => None,
            };
            let editor = loaded.reader(answer).editor(&request, asked, sent);
            Some(loaded.reader(answer).content(asked, ranking, editor))
        }
    };
    let page = SeasonsPage {
        is_off: loaded.state.is_off(MODULE),
        modules: link_to(visit.guild_id(), "/modules"),
        may_manage: loaded.may_manage,
        content,
        address: loaded.address,
        asked: asked.query(),
        text: texts(TEXTS),
    };
    let (template, shell) = if is_from_htmx(&request.headers) {
        (PART, None)
    } else {
        (TEMPLATE, Some(&loaded.shell))
    };
    Ok(render_page(request, template, shell, "seasons", &page))
}

impl Asked {
    fn is_all(&self) -> bool {
        self.tab.as_deref() == Some(ALL)
    }

    /// What the address of the page holds, `?` included.
    fn query(&self) -> String {
        let asked = [
            ("tab", &self.tab),
            ("new", &self.new),
            ("edit", &self.edit),
            ("board", &self.board),
            ("metric", &self.metric),
        ];
        let asked: Vec<_> = asked
            .into_iter()
            .filter_map(|(name, value)| {
                let value = urlencoding::encode(value.as_ref()?);
                Some(format!("{name}={value}"))
            })
            .collect();
        if asked.is_empty() {
            return String::new();
        }
        format!("?{}", asked.join("&"))
    }

    fn address(&self, guild_id: &str) -> String {
        format!("{}{}", link_to(guild_id, PATH), self.query())
    }
}

impl Head {
    fn of(season: &Season, title: String, period: String) -> Self {
        let (status, tone) = match season.status {
            Status::Upcoming => ("sea_status_upcoming", "primary"),
            Status::Active => ("sea_status_active", "success"),
            Status::Ended => ("sea_status_ended", "neutral"),
        };
        Self {
            id: season.id.clone(),
            title,
            number: format!("#{}", season.number),
            status: text(status),
            tone,
            period,
        }
    }
}

impl Reader<'_> {
    fn content(
        &self,
        asked: &Asked,
        ranking: Option<Leaderboards>,
        editor: Option<Editor>,
    ) -> Content {
        let board = match (&editor, self.answer.board_of(asked)) {
            (None, Some(season)) => Some(season),
            _ => None,
        };
        let shows_tab = editor.is_none() && board.is_none();
        let mut ranking = ranking;
        Content {
            tabs: self.tabs(asked),
            facts: self.facts(),
            editor,
            board: board.map(|season| self.board(season, ranking.take())),
            all: (shows_tab && asked.is_all()).then(|| self.all(asked.metric.as_deref())),
            now: (shows_tab && !asked.is_all()).then(|| self.now(ranking)),
        }
    }

    fn all_address(&self) -> String {
        format!("{}?tab={ALL}", self.address)
    }

    fn board_address(&self, season: &Season) -> String {
        format!("{}&board={}", self.all_address(), season.id)
    }

    fn tabs(&self, asked: &Asked) -> Vec<PageTab> {
        let count = self.answer.seasons.len();
        let all = text("sea_tab_all");
        vec![
            PageTab {
                label: text("sea_tab_current"),
                icon: "trophy",
                href: self.address.to_owned(),
                active: !asked.is_all(),
            },
            PageTab {
                label: if count > 0 {
                    format!("{all} ({count})")
                } else {
                    all
                },
                icon: "clock",
                href: self.all_address(),
                active: asked.is_all(),
            },
        ]
    }

    fn editor(&self, request: &Page, asked: &Asked, sent: Option<SeasonDetails>) -> Option<Editor> {
        if !self.may_manage {
            return None;
        }
        let edited = self.answer.edited(asked);
        let is_open = edited.is_some() || asked.new.is_some();
        let action = format!("{}{}", self.address, asked.query());
        is_open.then(|| Editor::of(request, action, edited, sent, self))
    }

    fn facts(&self) -> Vec<Fact> {
        let fact = |label: &str, value: String| Fact {
            label: text(label),
            value,
        };
        let none = || text("sea_status_none");
        let active = self.answer.active_season.as_ref();
        let mut facts = vec![fact(
            "sea_status_current",
            active.map_or_else(none, |season| season.name.clone()),
        )];
        if let Some(season) = active {
            let channel = season.announce_channel_id.as_deref();
            facts.extend([
                fact(
                    "sea_stat_days_left",
                    season.days_left(Utc::now()).to_string(),
                ),
                fact("sea_status_rewards", season.count_rewards().to_string()),
                fact(
                    "sea_announce_channel_label",
                    channel.map_or_else(none, |id| channel_name(id, &self.channels)),
                ),
                fact(
                    "sea_status_auto_renew",
                    text(if season.auto_renew {
                        "sea_status_on"
                    } else {
                        "sea_status_off"
                    }),
                ),
            ]);
        }
        let next = self.answer.next().map(|season| {
            let date = day(&season.start_date, &self.zone);
            text_with(
                "sea_status_next_value",
                &[("name", &season.name), ("date", &date)],
            )
        });
        let last = self.answer.last_ended();
        facts.extend([
            fact("sea_status_next", next.unwrap_or_else(none)),
            fact(
                "sea_status_last_ended",
                last.map_or_else(
                    || text("sea_status_never"),
                    |season| day(&season.end_date, &self.zone),
                ),
            ),
        ]);
        facts
    }

    fn now(&self, ranking: Option<Leaderboards>) -> Now {
        let active = self.answer.active_season.as_ref();
        if let Some(season) = active {
            return Now {
                running: Some(self.running(season)),
                next: None,
                recap: None,
            };
        }
        Now {
            running: None,
            next: self.answer.next().map(|season| {
                let date = day(&season.start_date, &self.zone);
                Next {
                    id: season.id.clone(),
                    title: text_with("sea_next_title", &[("name", &season.name)]),
                    text: text_with("sea_next_desc", &[("date", &date)]),
                    start_question: season.start_question(),
                }
            }),
            recap: self.answer.last_ended().map(|season| {
                let date = day(&season.end_date, &self.zone);
                Recap {
                    head: Head::of(
                        season,
                        text_with("sea_recap_title", &[("name", &season.name)]),
                        text_with("sea_recap_desc", &[("date", &date)]),
                    ),
                    board: self.board_address(season),
                    podium: ranking.map(|ranking| {
                        let podium = ranking.leaderboard.iter().take(PODIUM);
                        standings::by_xp(podium, self.guild_id)
                    }),
                    prizes: Prizes::of(season, self.roles),
                }
            }),
        }
    }

    fn running(&self, season: &Season) -> Running {
        let now = Utc::now();
        let answer = self.answer;
        let percent = season.progress(now);
        let left = season.days_left(now).to_string();
        let (participants, total_xp) = answer
            .active_totals
            .as_ref()
            .map_or((answer.active_leaderboard.len() as i64, 0), |totals| {
                (totals.participants, totals.total_xp)
            });
        Running {
            advice: self.advice(season, now),
            head: Head::of(season, season.name.clone(), season.period(&self.zone)),
            end_question: season.end_question(),
            percent,
            progress: text_with("sea_progress", &[("percent", &percent.to_string())]),
            left: text_with("sea_days_left", &[("count", &left)]),
            participants: number(participants),
            total_xp: number(total_xp),
            days_left: left,
            prizes: Prizes::of(season, self.roles),
            standings: standings::by_xp(answer.active_leaderboard.iter(), self.guild_id),
            ranked: standings::by_points(&answer.active_ranked_leaderboard, self.guild_id),
        }
    }

    /// What to know of the season under way, the most pressing first.
    fn advice(&self, season: &Season, now: DateTime<Utc>) -> Vec<Advice> {
        let mut advice = Vec::new();
        // Its first day has come: nothing else says why it doesn't open.
        if let Some(waiting) = self.answer.next().filter(|next| next.start_date <= now) {
            advice.push(Advice {
                level: "info",
                title: text_with("sea_advice_queued_title", &[("name", &waiting.name)]),
                text: text("sea_advice_queued_desc"),
                action: None,
            });
        }
        let blocked: Vec<_> = season
            .role_ids()
            .into_iter()
            .filter_map(|id| {
                let reason = self.roles.refusal(id)?.reason();
                let role = self.roles.name(id);
                let line = text_with("sea_blocked_line", &[("role", role), ("reason", &reason)]);
                Some(format!("• {line}"))
            })
            .collect();
        if !blocked.is_empty() {
            advice.push(Advice {
                level: "warning",
                title: text("sea_advice_blocked_title"),
                text: format!(
                    "{}\n{}",
                    text("sea_advice_blocked_desc"),
                    blocked.join("\n")
                ),
                action: Some(text("sea_btn_edit")),
            });
        }
        if season.count_rewards() == 0 {
            advice.push(Advice {
                level: "info",
                title: text("sea_advice_no_rewards_title"),
                text: text("sea_advice_no_rewards_desc"),
                action: Some(text("sea_advice_no_rewards_action")),
            });
        }
        if season.gives_coins() && !self.economy_is_on {
            advice.push(Advice {
                level: "warning",
                title: text("sea_advice_economy_off_title"),
                text: text("sea_rewards_economy_off"),
                action: None,
            });
        }
        if season.announce_channel_id.is_none() {
            advice.push(Advice {
                level: "info",
                title: text("sea_advice_no_announce_title"),
                text: text("sea_advice_no_announce_desc"),
                action: Some(text("sea_advice_no_announce_action")),
            });
        }
        if season.end_date - now < SOON {
            let date = day_and_time(&season.end_date, &self.zone);
            advice.push(Advice {
                level: "info",
                title: text("sea_advice_ends_soon_title"),
                text: text_with("sea_advice_ends_soon_desc", &[("date", &date)]),
                action: None,
            });
        }
        advice
    }

    fn board(&self, season: &Season, ranking: Option<Leaderboards>) -> Board {
        let ranked = ranking
            .as_ref()
            .map(|ranking| &ranking.ranked_standings[..]);
        Board {
            title: text_with("sea_board_title", &[("name", &season.name)]),
            period: season.period(&self.zone),
            close: self.all_address(),
            ranked: standings::by_points(ranked.unwrap_or_default(), self.guild_id),
            standings: ranking
                .map(|ranking| standings::by_xp(ranking.leaderboard.iter(), self.guild_id)),
        }
    }

    fn all(&self, metric: Option<&str>) -> All {
        All {
            comparison: self.comparison(metric),
            may_start: self.answer.active_season.is_none(),
            seasons: self
                .answer
                .seasons
                .iter()
                .map(|season| Row {
                    head: Head::of(season, season.name.clone(), season.period(&self.zone)),
                    is_active: season.status == Status::Active,
                    is_upcoming: season.status == Status::Upcoming,
                    participants: (season.status == Status::Ended).then(|| {
                        let count = season.count.as_ref().map_or(0, |count| count.snapshots);
                        text_with("sea_participants_count", &[("count", &number(count))])
                    }),
                    prizes: Prizes::of(season, self.roles),
                    board: self.board_address(season),
                    start_question: season.start_question(),
                    delete_question: season.delete_question(),
                })
                .collect(),
        }
    }

    /// The ended seasons side by side, the oldest first: one measure at a time,
    /// their scales have nothing in common.
    fn comparison(&self, metric: Option<&str>) -> Option<Comparison> {
        let mut ended: Vec<_> = self
            .answer
            .seasons
            .iter()
            .filter(|season| season.status == Status::Ended)
            .filter_map(|season| Some((season.number, season.stats.as_ref()?)))
            .collect();
        ended.sort_by_key(|(number, _)| *number);
        let (_, last) = ended.last().filter(|_| ended.len() > 1)?;
        let shown = MEASURES
            .iter()
            .find(|(id, ..)| Some(*id) == metric)
            .unwrap_or(&MEASURES[0]);
        let values = |of: fn(&Stats) -> i64| -> Vec<f64> {
            ended.iter().map(|(_, stats)| of(stats) as f64).collect()
        };
        Some(Comparison {
            metrics: MEASURES
                .iter()
                .map(|(id, label, of)| MetricTab {
                    href: format!("{}&metric={id}", self.all_address()),
                    active: *id == shown.0,
                    ..MetricTab::new(text(label), number(of(last)), &values(*of), BAR_COLOR)
                })
                .collect(),
            chart: Plot {
                color: BAR_COLOR,
                names: ended
                    .iter()
                    .map(|(number, _)| {
                        text_with("sea_stats_season_label", &[("number", &number.to_string())])
                    })
                    .collect(),
                series: vec![Series {
                    label: text(shown.1),
                    kind: Kind::Main,
                    values: values(shown.2).into_iter().map(Some).collect(),
                }],
                range: None,
                has_bars: true,
                written: &|value| number(value.round() as i64),
            }
            .draw(),
        })
    }
}
