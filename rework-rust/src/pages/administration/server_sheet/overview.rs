//! The first view of the sheet: the score of the server and why, who it is, and
//! its curves day by day.
use runique::prelude::*;

use super::{
    Picked,
    answer::{Day, Guild, Sheet},
};
use crate::pages::{
    administration::figures::{Fact, NOTHING, compact, day, share, voice},
    dashboard::shared::{
        charts::{self, Chart, Layer},
        measures::{MetricTab, PageTab},
        translated_texts::{number, short_day, signed, text, text_with},
    },
};

const HEALTHY: i64 = 75;
const FRAIL: i64 = 50;
/// The curves, by what they are of, and the title of each.
pub const CURVES: [(&str, &str); 4] = [
    ("messages", "cns_curve_messages_title"),
    ("activeMembers", "cns_curve_active_title"),
    ("voice", "cns_curve_voice_title"),
    ("net", "cns_flow_title"),
];
pub const DRAWINGS: [(&str, &str); 2] = [("line", "cns_drawing_line"), ("bar", "cns_drawing_bar")];

pub const BLUE: &str = "var(--series-1)";
pub const ORANGE: &str = "var(--series-2)";
pub const GREEN: &str = "var(--series-3)";
pub const YELLOW: &str = "var(--series-4)";

#[derive(Serialize)]
pub struct Overview {
    score: i64,
    /// `success`, `warning` or `danger`.
    tone: &'static str,
    verdict: String,
    signals: Vec<Signal>,
    identity: Vec<Fact>,
    /// The bot is there without all its rights.
    lacks_rights: bool,
    metrics: Vec<MetricTab>,
    cards: Vec<Card>,
}

#[derive(Serialize)]
struct Signal {
    tone: String,
    icon: &'static str,
    label: String,
}

/// The card of a curve, shown when its figure is picked.
#[derive(Serialize)]
pub struct Card {
    pub name: &'static str,
    pub title: String,
    pub is_shown: bool,
    pub drawings: Vec<PageTab>,
    /// None without two days to draw.
    pub charts: Vec<Drawn>,
}

#[derive(Serialize)]
pub struct Drawn {
    name: &'static str,
    is_shown: bool,
    chart: Chart,
}

impl Overview {
    pub(super) fn of(sheet: &Sheet, picked: &Picked) -> Self {
        let score = sheet.health.score;
        let (tone, verdict) = match score {
            HEALTHY.. => ("success", "cns_score_healthy"),
            FRAIL.. => ("warning", "cns_score_frail"),
            _ => ("danger", "cns_score_failing"),
        };
        Self {
            score,
            tone,
            verdict: text(verdict),
            signals: sheet
                .health
                .signals
                .iter()
                .map(|signal| Signal {
                    icon: match signal.tone.as_str() {
                        "success" => "check",
                        "info" => "info",
                        _ => "alert-triangle",
                    },
                    tone: signal.tone.clone(),
                    label: signal.label.clone(),
                })
                .collect(),
            identity: identity(&sheet.guild),
            lacks_rights: sheet.guild.bot_is_admin == Some(false),
            metrics: metrics(sheet, picked),
            cards: CURVES
                .iter()
                .map(|(name, title)| Card {
                    name,
                    title: text(title),
                    is_shown: *name == picked.curve,
                    drawings: drawings(picked.drawing, |drawing| {
                        Picked { drawing, ..*picked }.link()
                    }),
                    charts: drawn(name, &sheet.series, picked),
                })
                .collect(),
        }
    }
}

fn identity(guild: &Guild) -> Vec<Fact> {
    let or_nothing = |value: Option<String>| value.unwrap_or_else(|| NOTHING.to_string());
    let count = |value: Option<i64>| or_nothing(value.map(number));
    vec![
        Fact::code("cns_id", guild.id.clone()),
        Fact::code("cns_owner", or_nothing(guild.owner_id.clone())),
        Fact::dated("cns_created", day(guild.created_at.as_ref())),
        Fact::dated("cns_joined", day(guild.joined_at.as_ref())),
        Fact::said("cns_language", or_nothing(guild.locale.clone())),
        Fact::said(
            "cns_col_shard",
            or_nothing(guild.shard_id.map(|shard| format!("#{shard}"))),
        ),
        Fact::said(
            "cns_counts",
            [guild.channels_count, guild.roles_count, guild.emojis_count]
                .map(count)
                .join(" · "),
        ),
        Fact::said(
            "cns_boosts",
            or_nothing(guild.boosts.map(|boosts| {
                let tier = guild.premium_tier.unwrap_or_default();
                text_with(
                    "cns_boosts_tier",
                    &[("n", &number(boosts)), ("tier", &number(tier))],
                )
            })),
        ),
    ]
}

fn metrics(sheet: &Sheet, picked: &Picked) -> Vec<MetricTab> {
    let totals = &sheet.totals;
    let metric = |curve: &'static str,
                  label: &str,
                  value: String,
                  color: &'static str,
                  of: fn(&Day) -> f64,
                  hint: Option<String>| {
        let recent: Vec<f64> = sheet.series.iter().map(of).collect();
        MetricTab {
            hint,
            href: Picked { curve, ..*picked }.link(),
            active: curve == picked.curve,
            ..MetricTab::new(text(label), value, &recent, color)
        }
    };
    let active = totals.active_members_avg;
    vec![
        metric(
            "messages",
            "cns_messages",
            compact(totals.messages),
            BLUE,
            |day| day.messages,
            (sheet.fleet.median > 0.0)
                .then(|| text_with("cns_fleet_median", &[("n", &compact(sheet.fleet.median))])),
        ),
        metric(
            "activeMembers",
            "cns_active_by_day",
            number(active as i64),
            ORANGE,
            |day| day.active_members,
            Some(text_with(
                "cns_active_share",
                &[("share", &share(active, totals.member_count as f64, 1))],
            )),
        ),
        metric(
            "voice",
            "cns_voice",
            voice(totals.voice_minutes),
            GREEN,
            |day| day.voice_minutes,
            None,
        ),
        metric(
            "net",
            "cns_net_members",
            signed_or_zero(totals.joined - totals.left),
            YELLOW,
            |day| day.joined - day.left,
            Some(text_with(
                "cns_net_hint",
                &[
                    ("joined", &number(totals.joined)),
                    ("left", &number(totals.left)),
                ],
            )),
        ),
    ]
}

/// `+0` too, as for a gain.
pub fn signed_or_zero(value: i64) -> String {
    if value == 0 {
        "+0".to_string()
    } else {
        signed(value)
    }
}

fn layer(series: &[Day], label: &str, color: &'static str, of: fn(&Day) -> f64) -> Layer {
    Layer {
        label: text(label),
        color,
        values: series.iter().map(of).collect(),
    }
}

fn names(series: &[Day]) -> Vec<String> {
    series.iter().map(|day| short_day(&day.date_key)).collect()
}

/// Who came and who left, each day; `None` without two days to draw.
pub fn flow(series: &[Day]) -> Option<Chart> {
    (series.len() > 1).then(|| charts::lines(names(series), flow_layers(series), &whole))
}

fn flow_layers(series: &[Day]) -> Vec<Layer> {
    vec![
        layer(series, "cns_arrivals", ORANGE, |day| day.joined),
        layer(series, "cns_departures", YELLOW, |day| day.left),
    ]
}

pub fn whole(value: f64) -> String {
    number(value.round() as i64)
}

/// The links from one drawing to the other, `picked` being shown.
pub fn drawings(picked: &str, link: impl Fn(&'static str) -> String) -> Vec<PageTab> {
    DRAWINGS
        .iter()
        .map(|(drawing, label)| PageTab {
            label: text(label),
            icon: "",
            href: link(drawing),
            active: *drawing == picked,
        })
        .collect()
}

impl Drawn {
    /// `layers` over `names` in each of the drawings, `picked` being shown.
    pub fn each(
        names: &[String],
        layers: impl Fn() -> Vec<Layer>,
        written: &dyn Fn(f64) -> String,
        picked: &str,
    ) -> Vec<Self> {
        DRAWINGS
            .iter()
            .map(|(name, _)| {
                let draw = if *name == "bar" {
                    charts::grouped
                } else {
                    charts::lines
                };
                Self {
                    name,
                    is_shown: *name == picked,
                    chart: draw(names.to_vec(), layers(), written),
                }
            })
            .collect()
    }
}

/// The curve in each of its drawings.
fn drawn(curve: &str, series: &[Day], picked: &Picked) -> Vec<Drawn> {
    if series.len() < 2 {
        return Vec::new();
    }
    let layers = || match curve {
        "messages" => vec![
            layer(series, "cns_messages", BLUE, |day| day.messages),
            layer(series, "cns_active_members", ORANGE, |day| {
                day.active_members
            }),
        ],
        "activeMembers" => vec![layer(series, "cns_active_members", ORANGE, |day| {
            day.active_members
        })],
        "voice" => vec![layer(series, "cns_voice_minutes", GREEN, |day| {
            day.voice_minutes
        })],
        _ => flow_layers(series),
    };
    let written: &dyn Fn(f64) -> String = if curve == "voice" { &voice } else { &whole };
    Drawn::each(&names(series), layers, written, picked.drawing)
}
