//! `/dashboard/{guild_id}/seasons`: a ranking of the XP earned over a while,
//! with rewards at its end. The address holds the tab (`?tab=all`), the form
//! (`?new=1`, `?edit={id}`), the final ranking shown (`?board={id}`) and the
//! measure compared (`?metric=`).
mod announcements;
mod answer;
mod form;
mod prizes;
mod standings;

use chrono::TimeDelta;
use chrono_tz::Tz;
use runique::{axum::extract::rejection::QueryRejection, prelude::*};

use crate::common::response::Failure;
use crate::guild::access::Own;
use crate::guild::leveling::season_reading;
use crate::pages::dashboard::shared::route_answers::{path_with, read_answer};
use crate::pages::dashboard::{
    layout::page_frame,
    shared::{
        assignable_roles::AssignableRoles,
        charts::{Chart, Kind, Plot, Series},
        form_choices::{self, Choice, channel_name},
        measures::{MetricTab, PageTab},
        member_visit::Visit,
        page_links::link_to,
        translated_texts::{Texts, day, day_and_time, number, text, text_with, texts},
    },
};
use answer::{Answer, Season, Stats, Status};
use form::Form;
use prizes::Prizes;
use standings::{Leaderboards, Standing};

const TEMPLATE: &str = "pages/dashboard/leveling/seasons.html";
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

/// What `pages/dashboard/leveling/seasons.html` shows.
#[derive(Serialize)]
struct SeasonsPage {
    is_off: bool,
    modules: String,
    address: String,
    api: String,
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
    form: Option<Form>,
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
    api: &'a str,
    zone: Tz,
}

pub async fn seasons(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
) -> Result<Response, Failure> {
    let Query(asked) = asked.unwrap_or_default();
    let (shell, answer, channels, roles, zone) = tokio::join!(
        page_frame::load(&engine, &visit.member, PATH),
        read_answer::<Answer>(season_reading::read(
            visit.engine(),
            Own(visit.member.clone())
        )),
        form_choices::writable_channels(&visit),
        AssignableRoles::ask(&visit),
        visit.timezone(&engine),
    );
    let Some((shell, state)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let zone = zone?;
    let may_manage = visit.member.access.can_manage_settings() || state.may_configure(MODULE);
    let address = link_to(visit.guild_id(), PATH);
    let api = format!("/api/dashboard/guilds/{}/seasons", visit.guild_id());
    let content = match answer {
        None => None,
        Some(mut answer) => {
            let roles = roles.given_by(answer.bot_role_access.take());
            let ranking = match answer.ranking_wanted(&asked) {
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
            let reader = Reader {
                answer: &answer,
                roles: &roles,
                channels: channels.unwrap_or_default(),
                economy_is_on: state.is_on(ECONOMY),
                may_manage,
                guild_id: visit.guild_id(),
                address: &address,
                api: &api,
                zone,
            };
            Some(reader.content(&asked, ranking))
        }
    };
    let page = SeasonsPage {
        is_off: state.is_off(MODULE),
        modules: link_to(visit.guild_id(), "/modules"),
        may_manage,
        content,
        address,
        api,
        text: texts(TEXTS),
    };
    Ok(visit.show(TEMPLATE, &shell, "seasons", &page).await)
}

impl Asked {
    fn is_all(&self) -> bool {
        self.tab.as_deref() == Some(ALL)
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
    fn content(&self, asked: &Asked, ranking: Option<Leaderboards>) -> Content {
        let form = self.form(asked);
        let board = match (&form, self.answer.board_of(asked)) {
            (None, Some(season)) => Some(season),
            _ => None,
        };
        let shows_tab = form.is_none() && board.is_none();
        let mut ranking = ranking;
        Content {
            tabs: self.tabs(asked),
            facts: self.facts(),
            form,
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

    fn form(&self, asked: &Asked) -> Option<Form> {
        if !self.may_manage {
            return None;
        }
        let edited = asked.edit.as_deref().and_then(|id| {
            self.answer
                .seasons
                .iter()
                .find(|season| season.id == id && season.status != Status::Ended)
        });
        (edited.is_some() || asked.new.is_some()).then(|| Form::of(edited, self))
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
