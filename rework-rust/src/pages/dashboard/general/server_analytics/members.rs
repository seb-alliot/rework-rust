//! Members, under the active members: the curve card (headcount, arrivals,
//! departures, balance, online, holders of the server's tag), then where the
//! arrivals come from (kind of source, links, inviters and the share still
//! here), the quality of the newcomers (age of the accounts, onboarding,
//! departures within 24 h), the roles. It follows the period alone.
use std::collections::HashMap;

use runique::prelude::*;

use super::{
    answers::{Anomaly, Legacy},
    chart_card::{
        Card, ChartCard, Metric, SERIES, SERIES_NEUTRAL, ServerTag, relative_delta, written_number,
    },
    overview::{Ask, read_annotations, read_legacy_of_bot},
    time_series::Aggregate,
};
use crate::guild::analytics::members_overview;
use crate::pages::dashboard::shared::{
    route_answers::{query_in, read_answer},
    shown_members::{MemberFiles, ShownMember},
    translated_texts::{change_in, percent, text, text_with},
};

/// What `/analytics/members/overview` answers.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Answer {
    member_count: Option<f64>,
    series: Vec<Day>,
    /// `None` until a first evening count exists.
    tag: Option<TagAnswer>,
    sources: Sources,
    inviters: Vec<Inviter>,
    newcomers: Newcomers,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Day {
    date_key: String,
    members: f64,
    joined: f64,
    left: f64,
    peak_online: f64,
    tag_holders: Option<f64>,
    prev_members: f64,
    prev_joined: f64,
    prev_left: f64,
    prev_peak_online: f64,
}

/// An estimate: Discord never ties an arrival to a tag.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct TagAnswer {
    holders: f64,
    gained: f64,
    unknown_joins: f64,
    unknown_share: Option<f64>,
    days_measured: i64,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Sources {
    tracked: f64,
    kinds: Vec<SourceKind>,
    links: Vec<Link>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct SourceKind {
    kind: String,
    joined: f64,
    retention: Option<f64>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Link {
    code: String,
    label: Option<String>,
    inviter_tag: Option<String>,
    joined: f64,
    retention: Option<f64>,
    is_vanity: bool,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Inviter {
    user_id: String,
    name: Option<String>,
    avatar_url: Option<String>,
    joined: f64,
    previous: f64,
    retention: Option<f64>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Newcomers {
    joined: f64,
    account_age: AccountAge,
    onboarding: Option<Onboarding>,
    left24h: Rate,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct AccountAge {
    known: f64,
    buckets: Vec<Bucket>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Bucket {
    key: String,
    count: f64,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Onboarding {
    rate: Option<f64>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Rate {
    rate: Option<f64>,
}

/// What `components/analytics/members.html` shows.
#[derive(Serialize)]
pub struct Members {
    card: Option<ChartCard>,
    /// The server has a tag: its card shows, empty without a count.
    has_tag: bool,
    tag: Option<TagCard>,
    sources_description: String,
    kinds: Vec<Bar>,
    quality: Vec<Tile>,
    ages: Vec<Age>,
    links: Vec<LinkRow>,
    inviters: Vec<InviterRow>,
    compare: bool,
    roles: Vec<Bar>,
    /// Where a new count of the members is asked.
    rescans: String,
}

/// As `tag_joins_card` takes it.
#[derive(Serialize)]
struct TagCard {
    holders_label: String,
    holders_value: String,
    gained_label: String,
    gained_value: String,
    unknown_label: String,
    unknown_value: String,
    unknown_hint: String,
    days_text: String,
}

/// As `bar_list` takes it.
#[derive(Serialize)]
struct Bar {
    label: String,
    value_label: String,
    percent: f64,
    color: String,
    sub: String,
}

#[derive(Serialize)]
struct Tile {
    label: String,
    hint: String,
    value: String,
}

#[derive(Serialize)]
struct Age {
    label: String,
    value: String,
    /// In percent of the largest, 1 at least.
    fill: f64,
    /// Under a week: the young accounts.
    is_young: bool,
}

#[derive(Serialize)]
struct LinkRow {
    name: String,
    /// The code under the label, when it has one.
    code: Option<String>,
    is_vanity: bool,
    inviter: String,
    joined: String,
    retention: String,
}

#[derive(Serialize)]
struct InviterRow {
    rank: usize,
    member: ShownMember,
    still_here: String,
    joined: String,
    change: String,
}

/// `None` when the bot didn't answer.
pub async fn load(ask: &Ask<'_>, members: &MemberFiles<'_>) -> Option<Members> {
    let settings = ask.settings;
    let mut path = format!("/analytics/members/overview?{}", settings.period_query());
    if settings.include_bots {
        path.push_str("&includeBots=1");
    }
    let (answer, annotations, legacy) = tokio::join!(
        read_answer::<Answer>(async {
            members_overview::read(
                ask.visit.engine(),
                ask.visit.member.clone(),
                query_in(&path)?,
            )
            .await
        }),
        read_annotations(ask),
        read_legacy_of_bot(ask),
    );
    let answer = answer?;
    let legacy = legacy.as_ref();
    let no_anomalies: &[Anomaly] = &[];
    let card = Card {
        settings,
        tab: "members",
        metrics: metrics(&answer, legacy),
        dates: answer
            .series
            .iter()
            .map(|day| day.date_key.clone())
            .collect(),
        hourly_possible: false,
        anomalies: no_anomalies,
        annotations: &annotations,
        may_annotate: true,
        member_id: &ask.visit.member.session.user_id,
        may_delete_any: ask.may_delete_any,
        forecast_allowed: false,
        here: ask.here.clone(),
    }
    .draw(None, None);
    let has_tag = legacy.is_some_and(|legacy| legacy.clan_tag.is_some());
    Some(Members {
        card,
        has_tag,
        tag: answer.tag.as_ref().map(tag_card),
        sources_description: text_with(
            "anx_mem_sources_desc",
            &[("count", &written_number(answer.sources.tracked))],
        ),
        kinds: kinds(&answer.sources.kinds),
        quality: quality(&answer.newcomers),
        ages: ages(&answer.newcomers.account_age),
        links: answer.sources.links.iter().map(link_row).collect(),
        inviters: answer
            .inviters
            .iter()
            .enumerate()
            .map(|(index, inviter)| InviterRow {
                rank: index + 1,
                member: members.show(
                    &inviter.user_id,
                    inviter.name.as_deref(),
                    inviter.avatar_url.as_deref(),
                ),
                still_here: inviter.retention.map_or_else(String::new, still_here),
                joined: written_number(inviter.joined),
                change: relative_delta(inviter.joined, inviter.previous).map_or_else(
                    || text("anx_delta_new"),
                    |delta| change_in(delta, "percent", "n"),
                ),
            })
            .collect(),
        compare: settings.compare,
        roles: legacy.map(roles).unwrap_or_default(),
        rescans: format!("{}/members/rescan", ask.here),
    })
}

fn metrics(answer: &Answer, legacy: Option<&Legacy>) -> Vec<Metric> {
    let days = &answer.series;
    let sum = |read: fn(&Day) -> f64| days.iter().map(read).sum::<f64>();
    let average = |read: fn(&Day) -> f64| {
        if days.is_empty() {
            0.0
        } else {
            sum(read) / days.len() as f64
        }
    };
    let last = days.last();
    let net = sum(|day| day.joined) - sum(|day| day.left);
    let previous_net = sum(|day| day.prev_joined) - sum(|day| day.prev_left);
    let metric = |id, label: &str, color, value: String| Metric {
        id,
        label: text(label),
        short: None,
        hint: None,
        color,
        format: written_number,
        value,
        delta: None,
        previous: None,
        invert: false,
        aggregate: Aggregate::Sum,
        daily: Vec::new(),
        prev_daily: Vec::new(),
        hourly: None,
        breakdown: None,
        anomaly_key: None,
        forecast: false,
        tag: None,
    };
    let mut list = vec![
        Metric {
            delta: last
                .filter(|day| day.prev_members > 0.0)
                .and_then(|day| relative_delta(day.members, day.prev_members)),
            aggregate: Aggregate::Average,
            daily: days.iter().map(|day| day.members).collect(),
            prev_daily: days.iter().map(|day| day.prev_members).collect(),
            ..metric(
                "members",
                "anx_mem_count",
                SERIES[0],
                written_number(
                    answer
                        .member_count
                        .or(last.map(|day| day.members))
                        .unwrap_or(0.0),
                ),
            )
        },
        Metric {
            delta: relative_delta(sum(|day| day.joined), sum(|day| day.prev_joined)),
            daily: days.iter().map(|day| day.joined).collect(),
            prev_daily: days.iter().map(|day| day.prev_joined).collect(),
            ..metric(
                "joined",
                "anx_funnel_joined",
                SERIES[2],
                written_number(sum(|day| day.joined)),
            )
        },
        Metric {
            delta: relative_delta(sum(|day| day.left), sum(|day| day.prev_left)),
            invert: true,
            daily: days.iter().map(|day| day.left).collect(),
            prev_daily: days.iter().map(|day| day.prev_left).collect(),
            ..metric(
                "left",
                "anx_growth_left",
                SERIES[1],
                written_number(sum(|day| day.left)),
            )
        },
        Metric {
            delta: if previous_net > 0.0 {
                relative_delta(net, previous_net)
            } else {
                None
            },
            daily: days.iter().map(|day| day.joined - day.left).collect(),
            prev_daily: days
                .iter()
                .map(|day| day.prev_joined - day.prev_left)
                .collect(),
            ..metric(
                "net",
                "anx_metric_net_joins",
                SERIES[3],
                format!(
                    "{}{}",
                    if net > 0.0 { "+" } else { "" },
                    written_number(net)
                ),
            )
        },
        Metric {
            hint: Some(text("anx_mem_peak_online_hint")),
            delta: relative_delta(
                average(|day| day.peak_online),
                average(|day| day.prev_peak_online),
            ),
            aggregate: Aggregate::Average,
            daily: days.iter().map(|day| day.peak_online).collect(),
            prev_daily: days.iter().map(|day| day.prev_peak_online).collect(),
            ..metric(
                "online",
                "anx_mem_peak_online",
                SERIES[6],
                written_number(average(|day| day.peak_online).round()),
            )
        },
    ];
    if let Some(legacy) = legacy
        && let Some(clan_tag) = &legacy.clan_tag
    {
        // The evening counts when they exist, else rebuilt from the arrival dates.
        let measured = answer.tag.is_some();
        let by_day: HashMap<String, f64> = legacy
            .daily_trend
            .iter()
            .map(|day| {
                (
                    day.date_key.chars().take(10).collect(),
                    day.tagged_members_count,
                )
            })
            .collect();
        if measured || !by_day.is_empty() {
            let tagged: Vec<f64> = days
                .iter()
                .map(|day| {
                    if measured {
                        day.tag_holders.unwrap_or(0.0)
                    } else {
                        by_day.get(&day.date_key).copied().unwrap_or(0.0)
                    }
                })
                .collect();
            let value = legacy
                .clan_tagged_members_count
                .or(tagged.last().copied())
                .unwrap_or(0.0);
            list.push(Metric {
                aggregate: Aggregate::Average,
                daily: tagged,
                tag: Some(ServerTag {
                    text: clan_tag.clone(),
                    badge_url: legacy.clan_tag_badge_url.clone().unwrap_or_default(),
                }),
                ..metric("tag", "mcm_server_tag", SERIES[4], written_number(value))
            });
        }
    }
    list
}

fn tag_card(tag: &TagAnswer) -> TagCard {
    TagCard {
        holders_label: text("tjc_holders"),
        holders_value: written_number(tag.holders),
        gained_label: text("tjc_gained"),
        gained_value: format!(
            "{}{}",
            if tag.gained > 0.0 { "+" } else { "" },
            written_number(tag.gained)
        ),
        unknown_label: text("tjc_unknown"),
        unknown_value: written_number(tag.unknown_joins),
        unknown_hint: text_with(
            "tjc_unknown_hint",
            &[
                ("count", &written_number(tag.unknown_joins)),
                (
                    "pct",
                    &tag.unknown_share
                        .map_or_else(|| "–".to_string(), |share| percent(share, 0)),
                ),
            ],
        ),
        days_text: text_with("tjc_days", &[("days", &tag.days_measured.to_string())]),
    }
}

fn still_here(retention: f64) -> String {
    text_with("anx_mem_still_here", &[("pct", &percent(retention, 0))])
}

/// The kinds of source with arrivals, the most first.
fn kinds(kinds: &[SourceKind]) -> Vec<Bar> {
    let mut kinds: Vec<&SourceKind> = kinds.iter().filter(|kind| kind.joined > 0.0).collect();
    kinds.sort_by(|a, b| b.joined.total_cmp(&a.joined));
    let most = kinds.first().map_or(1.0, |kind| kind.joined.max(1.0));
    kinds
        .into_iter()
        .map(|kind| {
            let (label, color) = match kind.kind.as_str() {
                "invite" => (text("anx_mem_src_invite"), SERIES[0]),
                "vanity" => (text("anx_mem_src_vanity"), SERIES[6]),
                "label" => (text("anx_mem_src_label"), SERIES[2]),
                "unknown" => (text("anx_mem_src_unknown"), SERIES_NEUTRAL),
                other => (other.to_string(), SERIES_NEUTRAL),
            };
            Bar {
                label,
                value_label: written_number(kind.joined),
                percent: kind.joined / most * 100.0,
                color: color.to_string(),
                sub: kind.retention.map_or_else(String::new, still_here),
            }
        })
        .collect()
}

fn quality(newcomers: &Newcomers) -> Vec<Tile> {
    let age = &newcomers.account_age;
    let young = (age.known > 0.0).then(|| {
        let count: f64 = age
            .buckets
            .iter()
            .filter(|bucket| is_young(&bucket.key))
            .map(|bucket| bucket.count)
            .sum();
        count / age.known * 100.0
    });
    let rate = |value: Option<f64>| value.map_or_else(|| "–".to_string(), |rate| percent(rate, 0));
    let mut tiles = vec![
        Tile {
            label: text("anx_mem_newcomers"),
            hint: String::new(),
            value: written_number(newcomers.joined),
        },
        Tile {
            label: text("anx_mem_young"),
            hint: text("anx_mem_young_hint"),
            value: rate(young),
        },
    ];
    if let Some(onboarding) = &newcomers.onboarding {
        tiles.push(Tile {
            label: text("anx_mem_onboarding"),
            hint: text("anx_mem_onboarding_hint"),
            value: rate(onboarding.rate),
        });
    }
    tiles.push(Tile {
        label: text("anx_growth_quick_leave"),
        hint: text("anx_growth_quick_leave_hint"),
        value: rate(newcomers.left24h.rate),
    });
    tiles
}

fn is_young(key: &str) -> bool {
    key == "under1d" || key == "under7d"
}

/// Empty while no account age is known.
fn ages(age: &AccountAge) -> Vec<Age> {
    if age.known <= 0.0 {
        return Vec::new();
    }
    let most = age
        .buckets
        .iter()
        .map(|bucket| bucket.count)
        .fold(1.0, f64::max);
    age.buckets
        .iter()
        .map(|bucket| Age {
            label: match bucket.key.as_str() {
                "under1d" => text("anx_tenure_1d"),
                "under7d" => text("anx_tenure_7d"),
                "under30d" => text("anx_tenure_30d"),
                "under365d" => text("anx_mem_age_year"),
                "over365d" => text("anx_mem_age_more"),
                other => other.to_string(),
            },
            value: written_number(bucket.count),
            fill: (bucket.count / most * 100.0).max(1.0),
            is_young: is_young(&bucket.key),
        })
        .collect()
}

fn link_row(link: &Link) -> LinkRow {
    LinkRow {
        name: link.label.clone().unwrap_or_else(|| link.code.clone()),
        code: link.label.as_ref().map(|_| link.code.clone()),
        is_vanity: link.is_vanity,
        inviter: link.inviter_tag.clone().unwrap_or_else(|| "–".to_string()),
        joined: written_number(link.joined),
        retention: link
            .retention
            .map_or_else(|| "–".to_string(), |rate| percent(rate, 0)),
    }
}

/// The roles and their holders; the grey of Discord is no color.
fn roles(legacy: &Legacy) -> Vec<Bar> {
    let most = legacy
        .role_distribution
        .iter()
        .map(|role| role.count)
        .fold(1.0, f64::max);
    legacy
        .role_distribution
        .iter()
        .map(|role| Bar {
            label: role.role_name.clone(),
            value_label: written_number(role.count),
            percent: role.count / most * 100.0,
            color: role
                .color
                .as_deref()
                .filter(|color| !matches!(*color, "#000000" | "#99AAB5"))
                .unwrap_or(SERIES_NEUTRAL)
                .to_string(),
            sub: String::new(),
        })
        .collect()
}
