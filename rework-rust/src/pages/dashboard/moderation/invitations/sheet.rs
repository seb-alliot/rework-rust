//! The sheet of one invitation, opened by `?invite=`, as
//! `InviteDetailsModal.svelte`: who made it and what it is in its column, five
//! views beside it, by `?view=`, over 7, 30 or 90 days, by `?days=`.
use chrono::{DateTime, Utc};
use chrono_tz::Tz;
use runique::prelude::*;

use super::{
    Asked,
    list::optional_percent,
    saved::{Details, Join, Listed},
};
use crate::formulaires::members::LONGEST_SOURCE;
use crate::pages::dashboard::shared::{
    charts::{Chart, Kind, Plot, Series},
    measures::{Change, MetricTab},
    member_visit::Visit,
    page_links::server_sheet,
    shown_members::{MemberFiles, ShownMember},
    translated_texts::{date_and_time, day, decimal, number, short_day, text, text_with},
};

/// Discord's own picture, for who has none.
const NO_AVATAR: &str = "https://cdn.discordapp.com/embed/avatars/0.png";
const DAYS: [&str; 3] = ["7", "30", "90"];
const VIEWS: [(&str, &str); 5] = [
    ("resume", "d7_inv_tab_summary"),
    ("retention", "d7_inv_tab_retention"),
    ("qualite", "d7_inv_tab_quality"),
    ("temporalite", "d7_inv_tab_timing"),
    ("invites", "d7_inv_tab_people"),
];
/// `(id, label, color, better lower)`.
const METRICS: [(&str, &str, &str, bool); 3] = [
    ("arrivals", "d7_inv_joins", "var(--series-1)", false),
    ("departures", "d7_inv_departures", "var(--series-4)", true),
    ("net", "d7_inv_remaining", "var(--series-3)", false),
];
const LATEST_JOINS: usize = 5;
const JOINS_PER_PAGE: usize = 25;
const GHOSTS: [(&str, &str); 5] = [
    ("ACTIVE", "d7_inv_ghost_active"),
    ("SPECTATOR", "d7_inv_ghost_spectator"),
    ("INACTIVE", "d7_inv_ghost_inactive"),
    ("NEW", "d7_inv_ghost_new"),
    ("UNKNOWN", "d7_inv_ghost_unknown"),
];
const WEEKDAYS: [&str; 7] = [
    "d7_inv_day_mon",
    "d7_inv_day_tue",
    "d7_inv_day_wed",
    "d7_inv_day_thu",
    "d7_inv_day_fri",
    "d7_inv_day_sat",
    "d7_inv_day_sun",
];

/// The keys of the sheet, left out of the address once it is closed.
pub const KEYS: [&str; 8] = [
    "invite", "days", "view", "metric", "jq", "jstatus", "jsort", "jpage",
];

#[derive(Serialize)]
pub struct Sheet {
    code: String,
    title: String,
    link: String,
    /// The sheet of the server.
    server: Option<String>,
    banner_url: String,
    pictures: Vec<Picture>,
    badges: Vec<Badge>,
    facts: Vec<Fact>,
    closes_to: String,
    is_suspended: bool,
    inviter_id: Option<String>,
    days: Vec<Pick>,
    views: Vec<Pick>,
    view: &'static str,
    /// Couldn't be read: the sheet says so.
    is_missing: bool,
    resume: Option<Resume>,
    retention: Option<RetentionView>,
    quality: Option<QualityView>,
    timing: Option<TimingView>,
    people: Option<People>,
    source: String,
    longest_source: u32,
    purge_confirm: String,
    delete_confirm: String,
}

#[derive(Serialize)]
struct Picture {
    src: String,
    alt: String,
    href: Option<String>,
}

#[derive(Serialize)]
struct Badge {
    label: String,
    tone: &'static str,
    icon: &'static str,
}

#[derive(Serialize)]
struct Fact {
    label: String,
    value: String,
    href: Option<String>,
}

#[derive(Serialize)]
struct Pick {
    label: String,
    href: String,
    active: bool,
}

#[derive(Serialize)]
struct Resume {
    latest: Vec<ShownMember>,
    latest_names: String,
    metrics: Vec<MetricTab>,
    chart: Option<Chart>,
    ranking: Option<RankingView>,
}

#[derive(Serialize)]
struct RankingView {
    rank: String,
    total: String,
    share: String,
    codes: Vec<RankedCode>,
}

#[derive(Serialize)]
struct RankedCode {
    rank: usize,
    code: String,
    joins: String,
    href: String,
    is_this: bool,
}

#[derive(Serialize)]
struct Kpi {
    icon: &'static str,
    label: String,
    value: String,
    hint: String,
    /// `success`, `danger` or empty.
    tone: &'static str,
    hint_tone: &'static str,
}

#[derive(Serialize)]
struct Bar {
    label: String,
    value_label: String,
    percent: f64,
}

#[derive(Serialize)]
struct RetentionView {
    kpis: Vec<Kpi>,
    survival: Vec<Bar>,
}

#[derive(Serialize)]
struct QualityView {
    sampled: Option<String>,
    kpis: Vec<Kpi>,
    ghosts: Vec<Bar>,
    bots: Option<String>,
    sanctioned: Vec<SanctionedRow>,
}

#[derive(Serialize)]
struct SanctionedRow {
    member: ShownMember,
    count: String,
}

#[derive(Serialize)]
struct TimingView {
    cumulative: Option<Chart>,
    hourly: Option<Chart>,
    weekday: Option<Chart>,
    peak_hour: Option<String>,
    peak_weekday: Option<String>,
}

#[derive(Serialize)]
struct People {
    search: String,
    /// The rest of the address, kept by the form of the filters.
    kept: Vec<Kept>,
    statuses: Vec<Option3>,
    sorts: Vec<Option3>,
    entries: String,
    rows: Vec<PersonRow>,
    page: Option<Pages>,
    /// Every row the filters keep, for the exports.
    export: Vec<PersonExport>,
    file: String,
}

#[derive(Serialize)]
struct Kept {
    name: String,
    value: String,
}

#[derive(Serialize)]
struct Option3 {
    value: &'static str,
    label: String,
    picked: bool,
}

#[derive(Serialize)]
struct PersonRow {
    member: ShownMember,
    joined: String,
    messages: String,
    has_left: bool,
}

#[derive(Serialize)]
struct Pages {
    said: String,
    previous: Option<String>,
    next: Option<String>,
}

#[derive(Serialize)]
struct PersonExport {
    utilisateur: String,
    id: String,
    arrive_le: String,
    parti_le: String,
    statut: String,
    messages: i64,
}

pub struct Opened<'a> {
    pub code: &'a str,
    pub asked: &'a Asked,
    pub here: &'a str,
    pub members: &'a MemberFiles<'a>,
    pub zone: &'a Tz,
}

impl Sheet {
    pub async fn ask(visit: &Visit, listed: Option<&Listed>, at: &Opened<'_>) -> Self {
        let days = at
            .asked
            .one("days")
            .and_then(|wanted| DAYS.iter().find(|each| **each == wanted))
            .copied()
            .unwrap_or("30");
        let path = format!(
            "/invitations/{}?days={days}&tz={}",
            urlencoding::encode(at.code),
            urlencoding::encode(at.zone.name())
        );
        let details = visit.ask_bot::<Details>(&path).await;
        Self {
            server: server_sheet(visit.guild_id(), visit.guild_id()),
            ..Self::of(details, listed, days, at)
        }
    }

    fn of(details: Option<Details>, listed: Option<&Listed>, days: &str, at: &Opened) -> Self {
        let view = at
            .asked
            .one("view")
            .and_then(|wanted| VIEWS.iter().find(|(id, _)| *id == wanted))
            .map_or("resume", |(id, _)| *id);
        let sheet_at = |changes: &[(&str, Option<&str>)]| at.asked.with(at.here, changes);
        let closes_to = at.asked.without(at.here, &KEYS);
        let code = at.code.to_string();
        let mut sheet = Sheet {
            title: text_with("d7_inv_title", &[("code", at.code)]),
            link: format!("https://discord.gg/{code}"),
            server: None,
            banner_url: String::new(),
            pictures: Vec::new(),
            badges: Vec::new(),
            facts: Vec::new(),
            closes_to,
            is_suspended: false,
            inviter_id: None,
            days: DAYS
                .iter()
                .map(|each| Pick {
                    label: text(match *each {
                        "7" => "d7_inv_days_7",
                        "90" => "d7_inv_days_90",
                        _ => "d7_inv_days_30",
                    }),
                    href: sheet_at(&[("days", Some(*each))]),
                    active: *each == days,
                })
                .collect(),
            views: VIEWS
                .iter()
                .map(|(id, label)| Pick {
                    label: text(label),
                    href: sheet_at(&[("view", Some(*id)), ("jpage", None)]),
                    active: *id == view,
                })
                .collect(),
            view,
            is_missing: details.is_none(),
            resume: None,
            retention: None,
            quality: None,
            timing: None,
            people: None,
            source: String::new(),
            longest_source: LONGEST_SOURCE,
            purge_confirm: text_with("d7_inv_purge_confirm", &[("code", at.code)]),
            delete_confirm: text_with("d7_inv_delete_confirm", &[("code", at.code)]),
            code,
        };
        let Some(details) = details else {
            return sheet;
        };
        let invite = &details.invite;
        let members = at.members;
        let mut latest: Vec<&Join> = details.joins.iter().collect();
        latest.sort_by_key(|join| std::cmp::Reverse(join.joined_at));
        latest.truncate(LATEST_JOINS);
        let inviter_avatar = invite.inviter_id.as_deref().and_then(|id| {
            listed?
                .inviter_usage
                .iter()
                .find(|usage| usage.inviter_id == id)?
                .avatar_url
                .as_deref()
        });
        let creator = invite.inviter_id.as_deref().map(|id| {
            members.show(
                id,
                Some(invite.inviter_tag.as_deref().unwrap_or(id)),
                inviter_avatar,
            )
        });
        sheet.pictures = creator
            .iter()
            .map(picture)
            .chain(latest.iter().take(3).map(|join| {
                picture(&members.show(
                    &join.user_id,
                    Some(&join.user_tag),
                    join.avatar_url.as_deref(),
                ))
            }))
            .collect();
        sheet.banner_url = details
            .server_banner_url
            .clone()
            .filter(|url| url.starts_with("https://cdn.discordapp.com/"))
            .unwrap_or_default();
        sheet.badges = [
            details
                .default_invite
                .as_ref()
                .filter(|default| default.is_this)
                .map(|_| (text("d7_inv_default_badge"), "success", "star")),
            invite
                .source_label
                .clone()
                .filter(|name| !name.is_empty())
                .map(|name| (name, "primary", "tag")),
            invite
                .is_suspended
                .then(|| (text("d7_inv_suspended_label"), "warning", "")),
            invite
                .is_deleted
                .then(|| (text("d7_inv_deleted_label"), "danger", "")),
            invite
                .is_temporary
                .then(|| (text("d7_inv_temporary"), "neutral", "")),
        ]
        .into_iter()
        .flatten()
        .map(|(label, tone, icon)| Badge { label, tone, icon })
        .collect();
        let rank = details
            .ranking
            .as_ref()
            .and_then(|ranking| Some(format!("#{} / {}", ranking.rank?, ranking.total_codes)));
        sheet.facts = [
            Some(Fact {
                label: text("d7_inv_creator"),
                value: invite
                    .inviter_tag
                    .clone()
                    .unwrap_or_else(|| text("d7_unknown")),
                href: creator.as_ref().and_then(|creator| creator.file.clone()),
            }),
            invite.inviter_id.clone().map(|id| Fact {
                label: text("d7_inv_id"),
                value: id,
                href: None,
            }),
            Some(Fact {
                label: text("d7_inv_source_label"),
                value: invite
                    .source_label
                    .clone()
                    .filter(|name| !name.is_empty())
                    .unwrap_or_else(|| text("d7_inv_source_none")),
                href: Some(sheet_at(&[("view", Some("temporalite"))])),
            }),
            Some(Fact {
                label: text("d7_inv_created_on"),
                value: optional_day(invite.created_at, at.zone),
                href: None,
            }),
            Some(Fact {
                label: text("d7_inv_uses"),
                value: format!(
                    "{} / {}",
                    number(invite.uses),
                    invite
                        .max_uses
                        .map_or_else(|| "∞".to_string(), |max| max.to_string())
                ),
                href: None,
            }),
            Some(Fact {
                label: text("d7_inv_expires"),
                value: optional_day(invite.expires_at, at.zone),
                href: None,
            }),
            rank.map(|rank| Fact {
                label: text("d7_inv_ranking_title"),
                value: rank,
                href: None,
            }),
        ]
        .into_iter()
        .flatten()
        .collect();
        sheet.is_suspended = invite.is_suspended;
        sheet.inviter_id = invite.inviter_id.clone();
        sheet.source = invite.source_label.clone().unwrap_or_default();
        match view {
            "retention" => sheet.retention = retention(&details),
            "qualite" => sheet.quality = quality(&details, members),
            "temporalite" => sheet.timing = timing(&details),
            "invites" => sheet.people = Some(people(&details, at)),
            _ => {
                let metric = at
                    .asked
                    .one("metric")
                    .and_then(|wanted| METRICS.iter().find(|(id, ..)| *id == wanted))
                    .unwrap_or(&METRICS[0]);
                sheet.resume = Some(Resume {
                    latest_names: text_with(
                        "fiche_latest_joins",
                        &[(
                            "names",
                            &latest
                                .iter()
                                .map(|join| join.user_tag.as_str())
                                .collect::<Vec<_>>()
                                .join(", "),
                        )],
                    ),
                    latest: latest
                        .iter()
                        .map(|join| {
                            members.show(
                                &join.user_id,
                                Some(&join.user_tag),
                                join.avatar_url.as_deref(),
                            )
                        })
                        .collect(),
                    metrics: METRICS
                        .iter()
                        .map(|shown| {
                            let (now, before) = series(&details, shown.0);
                            let total: f64 = now.iter().sum();
                            let previous: f64 = before.iter().sum();
                            let change =
                                (!before.is_empty()).then(|| Change::since(total, previous));
                            MetricTab {
                                change: change
                                    .map(|change| if shown.3 { change.inverted() } else { change }),
                                href: sheet_at(&[("metric", Some(shown.0))]),
                                active: shown.0 == metric.0,
                                ..MetricTab::new(text(shown.1), number(total as i64), &now, shown.2)
                            }
                        })
                        .collect(),
                    chart: (!details.trend.labels.is_empty()).then(|| {
                        let (now, before) = series(&details, metric.0);
                        let mut series = vec![Series {
                            label: text(metric.1),
                            kind: Kind::Main,
                            values: now.into_iter().map(Some).collect(),
                        }];
                        if !before.is_empty() {
                            series.push(Series {
                                label: text("th_previous_period"),
                                kind: Kind::Previous,
                                values: before.into_iter().map(Some).collect(),
                            });
                        }
                        Plot {
                            color: metric.2,
                            names: details
                                .trend
                                .labels
                                .iter()
                                .map(|key| short_day(key))
                                .collect(),
                            series,
                            range: None,
                            has_bars: false,
                            written: &|value| number(value as i64),
                        }
                        .draw()
                    }),
                    ranking: details.ranking.as_ref().map(|ranking| RankingView {
                        rank: ranking
                            .rank
                            .map_or_else(|| "–".to_string(), |rank| format!("#{rank}")),
                        total: format!("/ {}", ranking.total_codes),
                        share: text_with(
                            "d7_inv_ranking_share",
                            &[("pct", &optional_percent(ranking.share_pct))],
                        ),
                        codes: ranking
                            .top_codes
                            .iter()
                            .enumerate()
                            .map(|(rank, top)| RankedCode {
                                rank: rank + 1,
                                is_this: top.code == at.code,
                                code: top.code.clone(),
                                joins: text_with(
                                    "d7_inv_joins_count",
                                    &[("count", &top.joins.to_string())],
                                ),
                                href: at.asked.with(
                                    at.here,
                                    &[
                                        ("invite", Some(top.code.as_str())),
                                        ("view", None),
                                        ("metric", None),
                                    ],
                                ),
                            })
                            .collect(),
                    }),
                });
            }
        }
        sheet
    }
}

fn picture(member: &ShownMember) -> Picture {
    Picture {
        src: member
            .avatar_url
            .clone()
            .unwrap_or_else(|| NO_AVATAR.to_string()),
        alt: member.name.clone(),
        href: member.file.clone(),
    }
}

fn optional_day(at: Option<DateTime<Utc>>, zone: &Tz) -> String {
    at.map_or_else(|| text("d7_never"), |at| day(&at, zone))
}

/// The values of `metric` over the period, then over the one before.
fn series(details: &Details, metric: &str) -> (Vec<f64>, Vec<f64>) {
    let trend = &details.trend;
    let net = |arrivals: &[f64], departures: &[f64]| -> Vec<f64> {
        arrivals
            .iter()
            .enumerate()
            .map(|(at, arrived)| arrived - departures.get(at).copied().unwrap_or_default())
            .collect()
    };
    match metric {
        "departures" => (trend.departures.clone(), trend.previous_departures.clone()),
        "net" => (
            net(&trend.counts, &trend.departures),
            net(&trend.previous_arrivals, &trend.previous_departures),
        ),
        _ => (trend.counts.clone(), trend.previous_arrivals.clone()),
    }
}

fn days_value(value: Option<f64>) -> String {
    value.map_or_else(
        || "–".to_string(),
        |value| text_with("d7_inv_days_value", &[("value", &decimal(value, 1))]),
    )
}

fn kpi(icon: &'static str, label: &str, value: String, hint: String) -> Kpi {
    Kpi {
        icon,
        label: text(label),
        value,
        hint,
        tone: "",
        hint_tone: "",
    }
}

fn retention(details: &Details) -> Option<RetentionView> {
    let r = details.retention.as_ref()?;
    Some(RetentionView {
        kpis: vec![
            Kpi {
                tone: "success",
                ..kpi(
                    "user-check",
                    "d7_inv_retention_rate",
                    optional_percent(r.retention_pct),
                    text_with(
                        "d7_inv_retention_ratio",
                        &[
                            ("stayed", &r.stayed.to_string()),
                            ("total", &r.total.to_string()),
                        ],
                    ),
                )
            },
            kpi(
                "clock",
                "d7_inv_avg_lifetime",
                days_value(r.avg_lifetime_days),
                text_with(
                    "d7_inv_median_lifetime",
                    &[("value", &days_value(r.median_lifetime_days))],
                ),
            ),
            kpi(
                "log-out",
                "d7_inv_same_day_leavers",
                number(r.same_day_leavers),
                optional_percent(r.same_day_leavers_pct),
            ),
            Kpi {
                tone: "danger",
                ..kpi(
                    "user-minus",
                    "d7_inv_departures",
                    number(r.left),
                    text_with("d7_inv_total_joins", &[("count", &r.total.to_string())]),
                )
            },
        ],
        survival: [
            ("d1", "d7_inv_survival_d1"),
            ("d7", "d7_inv_survival_d7"),
            ("d30", "d7_inv_survival_d30"),
        ]
        .iter()
        .map(|(key, label)| {
            let bucket = r.survival.get(*key);
            let rate = bucket.and_then(|bucket| bucket.rate);
            Bar {
                label: text(label),
                value_label: match (rate, bucket) {
                    (Some(rate), Some(bucket)) => text_with(
                        "d7_inv_survival_value",
                        &[
                            ("pct", &decimal(rate, 1)),
                            ("eligible", &bucket.eligible.to_string()),
                        ],
                    ),
                    _ => text("d7_inv_survival_not_enough"),
                },
                percent: rate.unwrap_or_default().clamp(0.0, 100.0),
            }
        })
        .collect(),
    })
}

/// How far the invited are from the average member, in percent.
fn against_server(value: Option<f64>, server: Option<f64>) -> Option<i64> {
    let (value, server) = (value?, server?);
    (server != 0.0).then(|| ((value - server) / server * 100.0).round() as i64)
}

fn compared(delta: Option<i64>) -> (String, &'static str) {
    match delta {
        None => (text("d7_inv_no_comparison"), ""),
        Some(delta) => (
            text_with(
                "d7_inv_vs_guild",
                &[(
                    "delta",
                    &format!("{}{delta}", if delta > 0 { "+" } else { "" }),
                )],
            ),
            if delta >= 0 { "success" } else { "danger" },
        ),
    }
}

fn quality(details: &Details, members: &MemberFiles) -> Option<QualityView> {
    let q = details.quality.as_ref()?;
    let (messages, messages_tone) = compared(against_server(q.avg_messages, q.guild_avg_messages));
    let (level, level_tone) = compared(against_server(q.avg_level, q.guild_avg_level));
    let average =
        |value: Option<f64>| value.map_or_else(|| "–".to_string(), |value| decimal(value, 1));
    Some(QualityView {
        sampled: q.sampled.then(|| {
            text_with(
                "d7_inv_quality_sampled",
                &[("count", &q.analyzed.to_string())],
            )
        }),
        kpis: vec![
            Kpi {
                hint_tone: messages_tone,
                ..kpi(
                    "message-square",
                    "d7_inv_avg_messages",
                    average(q.avg_messages),
                    messages,
                )
            },
            Kpi {
                hint_tone: level_tone,
                ..kpi("star", "d7_inv_avg_level", average(q.avg_level), level)
            },
            kpi(
                "baby",
                "d7_inv_young_accounts",
                number(q.young_accounts),
                format!(
                    "{} · {}",
                    optional_percent(q.young_accounts_pct),
                    text("d7_inv_young_hint")
                ),
            ),
            Kpi {
                tone: "danger",
                ..kpi(
                    "gavel",
                    "d7_inv_sanctioned",
                    number(q.sanctioned_members),
                    text_with(
                        "d7_inv_sanctions_total",
                        &[("count", &q.sanctions_count.to_string())],
                    ),
                )
            },
        ],
        ghosts: GHOSTS
            .iter()
            .filter_map(|(key, label)| {
                let count = q.ghost.get(*key).copied().filter(|count| *count > 0)?;
                let share = if q.analyzed > 0 {
                    (count as f64 / q.analyzed as f64 * 100.0).round()
                } else {
                    0.0
                };
                Some(Bar {
                    label: text(label),
                    value_label: format!("{count} ({share} %)"),
                    percent: share.min(100.0),
                })
            })
            .collect(),
        bots: (q.bots > 0)
            .then(|| text_with("d7_inv_bots_detected", &[("count", &q.bots.to_string())])),
        sanctioned: q
            .top_sanctioned
            .iter()
            .map(|row| SanctionedRow {
                member: members.show(&row.user_id, Some(&row.user_tag), None),
                count: number(row.count),
            })
            .collect(),
    })
}

fn bars(
    names: Vec<String>,
    values: &[f64],
    label: &str,
    color: &'static str,
    with_bars: bool,
) -> Chart {
    Plot {
        color,
        names,
        series: vec![Series {
            label: text(label),
            kind: Kind::Main,
            values: values.iter().copied().map(Some).collect(),
        }],
        range: None,
        has_bars: with_bars,
        written: &|value| number(value as i64),
    }
    .draw()
}

fn timing(details: &Details) -> Option<TimingView> {
    let t = details.timing.as_ref()?;
    let weekdays: Vec<String> = WEEKDAYS.iter().map(|day| text(day)).collect();
    Some(TimingView {
        cumulative: (!t.cumulative.is_empty()).then(|| {
            bars(
                t.labels.iter().map(|key| short_day(key)).collect(),
                &t.cumulative,
                "d7_inv_cumulative",
                "var(--series-1)",
                false,
            )
        }),
        hourly: (!t.hourly.is_empty()).then(|| {
            bars(
                (0..t.hourly.len())
                    .map(|hour| format!("{hour:02}h"))
                    .collect(),
                &t.hourly,
                "d7_inv_arrivals",
                "var(--series-1)",
                true,
            )
        }),
        weekday: (!t.weekday.is_empty()).then(|| {
            bars(
                weekdays.clone(),
                &t.weekday,
                "d7_inv_arrivals",
                "var(--series-2)",
                true,
            )
        }),
        peak_hour: t
            .peak_hour
            .map(|hour| text_with("d7_inv_peak_hour", &[("hour", &format!("{hour:02}"))])),
        peak_weekday: t
            .peak_weekday
            .and_then(|at| weekdays.get(at))
            .map(|day| text_with("d7_inv_peak_weekday", &[("day", day)])),
    })
}

fn people(details: &Details, at: &Opened) -> People {
    let asked = at.asked;
    let search = asked.one("jq").unwrap_or_default().trim().to_string();
    let query = search.to_lowercase();
    let status = match asked.one("jstatus") {
        Some("present") => "present",
        Some("left") => "left",
        _ => "all",
    };
    let sort = match asked.one("jsort") {
        Some("oldest") => "oldest",
        Some("messages") => "messages",
        _ => "recent",
    };
    let mut kept: Vec<&Join> = details
        .joins
        .iter()
        .filter(|join| match status {
            "present" => join.left_at.is_none(),
            "left" => join.left_at.is_some(),
            _ => true,
        })
        .filter(|join| {
            query.is_empty()
                || join.user_tag.to_lowercase().contains(&query)
                || join.user_id.contains(&query)
        })
        .collect();
    kept.sort_by(|a, b| match sort {
        "messages" => b.message_count.cmp(&a.message_count),
        "oldest" => a.joined_at.cmp(&b.joined_at),
        _ => b.joined_at.cmp(&a.joined_at),
    });
    let pages = kept.len().div_ceil(JOINS_PER_PAGE).max(1);
    let page = asked
        .one("jpage")
        .and_then(|page| page.parse::<usize>().ok())
        .unwrap_or(1)
        .clamp(1, pages);
    let page_at = |page: usize| {
        let written = page.to_string();
        asked.with(at.here, &[("jpage", Some(written.as_str()))])
    };
    let when = |date: Option<DateTime<Utc>>| {
        date.map_or_else(|| text("d7_unknown"), |date| date_and_time(&date, at.zone))
    };
    let state = |join: &Join| {
        text(if join.left_at.is_some() {
            "d7_inv_left"
        } else {
            "d7_inv_present"
        })
    };
    People {
        statuses: [
            ("all", "d7_inv_filter_all"),
            ("present", "d7_inv_present"),
            ("left", "d7_inv_left"),
        ]
        .iter()
        .map(|(value, label)| Option3 {
            value,
            label: text(label),
            picked: *value == status,
        })
        .collect(),
        sorts: [
            ("recent", "d7_inv_sort_recent"),
            ("oldest", "d7_inv_sort_oldest"),
            ("messages", "d7_inv_sort_messages"),
        ]
        .iter()
        .map(|(value, label)| Option3 {
            value,
            label: text(label),
            picked: *value == sort,
        })
        .collect(),
        entries: text_with("d7_inv_entries", &[("count", &kept.len().to_string())]),
        rows: kept
            .iter()
            .skip((page - 1) * JOINS_PER_PAGE)
            .take(JOINS_PER_PAGE)
            .map(|join| PersonRow {
                member: at.members.show(
                    &join.user_id,
                    Some(&join.user_tag),
                    join.avatar_url.as_deref(),
                ),
                joined: when(join.joined_at),
                messages: number(join.message_count),
                has_left: join.left_at.is_some(),
            })
            .collect(),
        page: (pages > 1).then(|| Pages {
            said: text_with(
                "d7_inv_page_of",
                &[
                    ("current", &page.to_string()),
                    ("total", &pages.to_string()),
                ],
            ),
            previous: (page > 1).then(|| page_at(page - 1)),
            next: (page < pages).then(|| page_at(page + 1)),
        }),
        export: kept
            .iter()
            .map(|join| PersonExport {
                utilisateur: join.user_tag.clone(),
                id: join.user_id.clone(),
                arrive_le: when(join.joined_at),
                parti_le: join
                    .left_at
                    .map(|left| date_and_time(&left, at.zone))
                    .unwrap_or_default(),
                statut: state(join),
                messages: join.message_count,
            })
            .collect(),
        file: format!("invites_{}", at.code),
        kept: asked
            .kept(&["jq", "jstatus", "jsort", "jpage"])
            .into_iter()
            .map(|(name, value)| Kept { name, value })
            .collect(),
        search,
    }
}
