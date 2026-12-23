//! `/dashboard/{guild_id}/analytics/channels/{channel_id}/{tab}`: the sheet of a
//! channel, as `ChannelDetailsModal.svelte`. It has an address of its own in place
//! of a window over the page; the names of the channels lead to it.
mod answer;
mod days;
mod messages;
mod settings;
mod texts;

use chrono_tz::Tz;
use runique::{
    axum::extract::rejection::{PathRejection, QueryRejection},
    prelude::*,
};

use self::{
    answer::{Answer, Contributor},
    days::{DayRow, Week},
    messages::{Deleted, Posted},
    settings::SettingsTab,
};
use super::{
    PATH,
    chart_card::{written_minutes, written_number},
    member_curve::ChartCard,
    sheet_parts::{Asked, Badge, CardFact, Fact, Person, Picture},
};
use crate::{
    common::{format::is_discord_id, response::Failure},
    pages::dashboard::{
        layout::page_frame,
        shared::{
            form_choices,
            local_dates::{LocalDate, Written},
            measures::PageTab,
            member_visit::Visit,
            page_links::link_to,
            shown_members::MemberFiles,
            translated_texts::{Texts, percent, text, text_with, texts},
        },
    },
};

const TEMPLATE: &str = "pages/dashboard/general/channel_sheet.html";
/// The periods the bot reads, in days.
const PERIODS: [(&str, &str); 3] = [
    ("7", "chd_days_7"),
    ("30", "chd_days_30"),
    ("90", "chd_days_90"),
];
const USUAL_PERIOD: &str = "30";
const SUMMARY: &str = "resume";
const ACTIVITY: &str = "activite";
const PEOPLE: &str = "membres";
const CONTENT: &str = "contenu";
const MODERATION: &str = "moderation";
const SETTINGS: &str = "config";
/// The tabs, by group: the name of the group, then the address and the name of each.
const GROUPS: [(&str, &[(&str, &str)]); 4] = [
    ("chd_tab_summary", &[(SUMMARY, "chd_tab_summary")]),
    (
        "chd_tab_activity",
        &[
            (ACTIVITY, "chd_tab_activity"),
            (PEOPLE, "chd_tab_people"),
            (CONTENT, "chd_tab_content"),
        ],
    ),
    ("chd_tab_moderation", &[(MODERATION, "chd_tab_moderation")]),
    ("chd_tab_config", &[(SETTINGS, "chd_tab_config")]),
];
const PICTURES: usize = 4;
const TOP_CONTRIBUTORS: usize = 5;

#[derive(Deserialize)]
pub struct InPath {
    channel_id: String,
    tab: Option<String>,
}

/// What `pages/dashboard/general/channel_sheet.html` shows.
#[derive(Serialize)]
struct ChannelPage {
    name: String,
    /// `None` when the bot didn't answer.
    sheet: Option<Sheet>,
    /// Why there is no sheet.
    refusal: Option<String>,
    text: Texts,
}

#[derive(Serialize)]
struct Sheet {
    rail: Rail,
    periods: Vec<PageTab>,
    groups: Vec<PageTab>,
    /// Those of the group opened, when it has several.
    tabs: Vec<PageTab>,
    tab: &'static str,
    /// The channel was deleted: its figures stay.
    is_gone: bool,
    summary: Option<Summary>,
    activity: Option<ActivityTab>,
    people: Option<People>,
    posted: Option<Posted>,
    deleted: Option<Deleted>,
    settings: Option<SettingsTab>,
}

/// As `components/data/identity_card.html` takes it.
#[derive(Serialize)]
struct Rail {
    subtitle: String,
    icon: &'static str,
    pictures: Vec<Picture>,
    badges: Vec<Badge>,
    facts: Vec<CardFact>,
}

#[derive(Serialize)]
struct Summary {
    description: String,
    peak: Option<String>,
    curve: Option<ChartCard>,
    share: String,
    rank: String,
    active_days: i64,
    period: String,
    a_day: String,
    authors: String,
    voice: String,
    voice_share: String,
    people: People,
    people_href: String,
    health_description: String,
    health: Vec<Fact>,
    is_excluded: bool,
}

#[derive(Serialize)]
struct ActivityTab {
    curve: Option<ChartCard>,
    week: Week,
    days: Vec<DayRow>,
}

#[derive(Serialize)]
struct People {
    /// For who may open a member.
    may_open: bool,
    total: String,
    rows: Vec<Row>,
    /// Said when there is nobody.
    empty: String,
}

#[derive(Serialize)]
struct Row {
    rank: usize,
    person: Person,
    value: String,
    percent: f64,
}

/// What each tab is made from.
struct Opened<'a> {
    visit: &'a Visit,
    files: &'a MemberFiles<'a>,
    zone: &'a Tz,
    answer: &'a Answer,
    id: &'a str,
    /// `/dashboard/{guild_id}/analytics/channels/{channel_id}`
    here: &'a str,
    period: &'static str,
}

pub async fn channel_sheet(
    Extension(engine): Extension<AEngine>,
    in_path: Result<Path<InPath>, PathRejection>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
) -> Result<Response, Failure> {
    let (id, wanted) = match in_path {
        Ok(Path(InPath { channel_id, tab })) if is_discord_id(&channel_id) => (channel_id, tab),
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let Query(asked) = asked.unwrap_or_default();
    let period = PERIODS
        .iter()
        .map(|(days, _)| *days)
        .find(|days| asked.days.as_deref() == Some(*days))
        .unwrap_or(USUAL_PERIOD);
    let (shell, zone) = tokio::join!(
        page_frame::load(&engine, &visit.member, PATH),
        visit.timezone(&engine),
    );
    let Some((shell, state)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let zone = zone?;
    let path = format!(
        "/analytics/channels/{id}?days={period}&tz={}",
        urlencoding::encode(zone.name())
    );
    let answer = visit.ask_bot_to_work_or_say::<Answer>(&path).await;
    let name = answer
        .as_ref()
        .ok()
        .and_then(|answer| answer.channel.as_ref())
        .map_or_else(|| id.clone(), |channel| channel.name.clone());
    let here = link_to(visit.guild_id(), &format!("/analytics/channels/{id}"));
    let sheet = match &answer {
        Err(_) => None,
        Ok(answer) => {
            let files = MemberFiles::of(&visit, &state);
            let opened = Opened {
                visit: &visit,
                files: &files,
                zone: &zone,
                answer,
                id: &id,
                here: &here,
                period,
            };
            Some(opened.sheet(wanted.as_deref(), asked).await)
        }
    };
    let page = ChannelPage {
        name: format!("#{name}"),
        sheet,
        refusal: answer.err(),
        text: texts(texts::TEXTS),
    };
    Ok(visit.show(TEMPLATE, &shell, "page", &page).await)
}

fn link(name: &str, href: String, active: bool) -> PageTab {
    PageTab {
        label: text(name),
        icon: "",
        href,
        active,
    }
}

impl Opened<'_> {
    fn at(&self, tab: &str, period: &str) -> String {
        if period == USUAL_PERIOD {
            format!("{}/{tab}", self.here)
        } else {
            format!("{}/{tab}?days={period}", self.here)
        }
    }

    /// A date of the bot, or that it isn't known.
    fn day(&self, date: Option<&DateTime<Utc>>) -> LocalDate {
        LocalDate::or(date, Written::Day, self.zone, "chd_unknown")
    }

    fn moment(&self, date: Option<&DateTime<Utc>>) -> LocalDate {
        LocalDate::or(date, Written::Precise, self.zone, "chd_unknown")
    }

    fn guild_id(&self) -> &str {
        self.visit.guild_id()
    }

    async fn sheet(&self, wanted: Option<&str>, asked: Asked) -> Sheet {
        let wanted = wanted.unwrap_or(SUMMARY);
        let (group, tab) = GROUPS
            .iter()
            .find_map(|(name, tabs)| {
                let (id, _) = tabs.iter().find(|(id, _)| *id == wanted)?;
                Some((*name, *id))
            })
            .unwrap_or((GROUPS[0].0, SUMMARY));
        let tabs = GROUPS
            .iter()
            .find(|(name, tabs)| *name == group && tabs.len() > 1)
            .map(|(_, tabs)| {
                tabs.iter()
                    .map(|(id, name)| link(name, self.at(id, self.period), *id == tab))
                    .collect()
            })
            .unwrap_or_default();
        let mut sheet = Sheet {
            rail: self.rail(),
            periods: PERIODS
                .iter()
                .map(|(days, name)| link(name, self.at(tab, days), *days == self.period))
                .collect(),
            groups: GROUPS
                .iter()
                .map(|(name, tabs)| link(name, self.at(tabs[0].0, self.period), *name == group))
                .collect(),
            tabs,
            tab,
            is_gone: self.answer.channel.is_none(),
            summary: None,
            activity: None,
            people: None,
            posted: None,
            deleted: None,
            settings: None,
        };
        match tab {
            ACTIVITY => {
                sheet.activity = Some(ActivityTab {
                    curve: self.curve(asked, tab),
                    week: Week::of(&self.answer.heatmap, self.zone),
                    days: days::day_rows(&self.answer.activity, self.zone),
                });
            }
            PEOPLE => sheet.people = Some(self.people(&self.answer.contributors.items).await),
            CONTENT => sheet.posted = Some(Posted::of(self).await),
            MODERATION => sheet.deleted = Some(Deleted::of(self).await),
            SETTINGS => sheet.settings = Some(SettingsTab::of(self)),
            _ => sheet.summary = Some(self.summary(asked).await),
        }
        sheet
    }

    fn curve(&self, asked: Asked, tab: &str) -> Option<ChartCard> {
        let kept = if self.period == USUAL_PERIOD {
            Vec::new()
        } else {
            vec![("days", self.period.to_string())]
        };
        let here = format!("{}/{tab}", self.here);
        days::curve(&self.answer.activity, asked.curve, &here, kept)
    }

    fn rail(&self) -> Rail {
        let answer = self.answer;
        let channel = answer.channel.as_ref();
        let category = channel.and_then(|channel| channel.category_name.as_deref());
        let is_private = channel.is_some_and(|channel| channel.is_private);
        let (health, tone) = match answer.health.status.as_str() {
            "HEALTHY" => ("chd_health_healthy", "success"),
            "OVERLOADED" => ("chd_health_overloaded", "warning"),
            "UNDERUSED" => ("chd_health_underused", "warning"),
            "DEAD" => ("chd_health_dead", "danger"),
            _ => ("chd_health_unknown", "neutral"),
        };
        let mut badges = vec![Badge {
            label: text(health),
            tone,
            icon: "",
        }];
        if is_private {
            badges.push(Badge {
                label: text("chd_private"),
                tone: "warning",
                icon: "lock",
            });
        }
        let share = percent(answer.activity.share.messages_pct, 2);
        let listed = |label: &str, count: usize| {
            CardFact::new(label, count.to_string()).leading_to(self.at(CONTENT, self.period))
        };
        Rail {
            subtitle: category.map_or_else(
                || text("chd_subtitle"),
                |category| text_with("chd_subtitle_with_category", &[("category", category)]),
            ),
            icon: match channel.map(|channel| channel.kind.as_str()) {
                Some("voice" | "stage") => "mic",
                Some("forum") => "messages-square",
                Some("media") => "image",
                Some("announcement") => "megaphone",
                Some("thread") => "git-branch",
                _ => "hash",
            },
            pictures: answer
                .contributors
                .items
                .iter()
                .take(PICTURES)
                .map(|person| {
                    let name = person.user_tag.as_deref().unwrap_or(&person.user_id);
                    let avatar_url = person.avatar_url.as_deref();
                    Picture::of(self.files, &person.user_id, name, avatar_url)
                })
                .collect(),
            badges,
            facts: vec![
                CardFact::new("chd_meta_category", category.unwrap_or("–").to_string()),
                CardFact::dated(
                    "chd_meta_created",
                    self.day(channel.and_then(|channel| channel.created_at.as_ref())),
                ),
                CardFact::new("chd_meta_slowmode", self.slowmode()),
                CardFact::new(
                    "chd_meta_visibility",
                    text(if is_private {
                        "chd_private"
                    } else {
                        "chd_public"
                    }),
                ),
                CardFact::new(
                    "chd_kpi_share",
                    match self.rank() {
                        Some(rank) => format!("{share} · {rank}"),
                        None => share,
                    },
                ),
                listed("chd_meta_threads", answer.content.threads.len()),
                listed("chd_meta_pinned", answer.content.pinned.len()),
            ],
        }
    }

    /// `3e sur 42 salons`.
    fn rank(&self) -> Option<String> {
        let share = &self.answer.activity.share;
        let rank = share.rank.filter(|rank| *rank > 0)?;
        Some(text_with(
            "chd_kpi_rank",
            &[
                ("rank", &rank.to_string()),
                ("total", &share.channel_count.to_string()),
            ],
        ))
    }

    fn slowmode(&self) -> String {
        self.answer
            .channel
            .as_ref()
            .and_then(|channel| channel.rate_limit_per_user)
            .filter(|seconds| *seconds > 0)
            .map_or_else(
                || text("chd_none"),
                |seconds| text_with("chd_seconds", &[("value", &seconds.to_string())]),
            )
    }

    async fn summary(&self, asked: Asked) -> Summary {
        let Answer {
            activity,
            health,
            contributors,
            ..
        } = self.answer;
        let totals = &activity.totals;
        let top = &contributors.items[..contributors.items.len().min(TOP_CONTRIBUTORS)];
        let pace = &health.metrics;
        Summary {
            description: text_with("chd_trend_subtitle", &[("days", self.period)]),
            peak: totals.peak_date_key.as_deref().map(|key| {
                text_with(
                    "chd_peak",
                    &[
                        (
                            "date",
                            &LocalDate::of_day(key, Written::Day, self.zone).written(),
                        ),
                        ("count", &written_number(totals.peak_messages)),
                    ],
                )
            }),
            curve: self.curve(asked, SUMMARY),
            share: percent(activity.share.messages_pct, 2),
            rank: self.rank().unwrap_or_else(|| "–".to_string()),
            active_days: totals.active_days,
            period: self.period.to_string(),
            a_day: text_with(
                "chd_kpi_avg_per_day",
                &[("value", &written_number(totals.avg_messages_per_day))],
            ),
            authors: written_number(totals.unique_authors_avg),
            voice: written_minutes(totals.voice_minutes),
            voice_share: percent(activity.share.voice_pct, 2),
            people: self.people(top).await,
            people_href: self.at(PEOPLE, self.period),
            health_description: text(if health.configured {
                "chd_health_configured"
            } else {
                "chd_health_not_configured"
            }),
            health: vec![
                Fact::new("chd_health_msg_day", written_number(pace.avg_msg_per_day)),
                Fact::new("chd_health_msg_hour", written_number(pace.avg_msg_per_hour)),
                Fact::new(
                    "chd_health_authors",
                    written_number(pace.unique_authors_avg),
                ),
            ],
            is_excluded: health.excluded,
        }
    }

    async fn people(&self, shown: &[Contributor]) -> People {
        let contributors = &self.answer.contributors;
        let ids: Vec<&str> = shown.iter().map(|person| person.user_id.as_str()).collect();
        let known = form_choices::members(self.visit, &ids).await;
        People {
            may_open: self.files.are_open(),
            total: text_with(
                "chd_logged_messages",
                &[("count", &written_number(contributors.total))],
            ),
            rows: shown
                .iter()
                .enumerate()
                .map(|(at, person)| Row {
                    rank: at + 1,
                    person: Person::of(
                        self.guild_id(),
                        self.files,
                        &known,
                        &person.user_id,
                        person.user_tag.as_deref(),
                        person.avatar_url.as_deref(),
                    ),
                    value: format!(
                        "{} · {}",
                        written_number(person.messages),
                        percent(person.share_pct, 2)
                    ),
                    percent: person.share_pct.min(100.0),
                })
                .collect(),
            empty: self.nothing(contributors.available),
        }
    }

    /// Nothing to show, or the messages aren't recorded.
    fn nothing(&self, is_recorded: bool) -> String {
        text(if is_recorded {
            "chd_no_data"
        } else {
            "chd_logging_required"
        })
    }
}
