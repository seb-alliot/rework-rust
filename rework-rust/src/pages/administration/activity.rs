//! `/admin/activity`: what every server writes together, when, where and in what
//! form, as `admin/Activity.svelte`.
use runique::prelude::*;

use super::{
    console::Console,
    figures::{Bars, NOTHING, Ranked, compact, voice},
    server_sheet::{
        activity::{Heat, Mix},
        answer::Content,
        known,
        overview::{
            BLUE, Card, DRAWINGS, Drawn, GREEN, ORANGE, YELLOW, drawings, signed_or_zero, whole,
        },
    },
    visit::Visit,
};
use crate::pages::dashboard::shared::{
    charts::Layer,
    measures::{MetricTab, PageTab},
    page_links::query_of,
    translated_texts::{Texts, counted, number, short_day, text, text_with, texts},
};

const TEMPLATE: &str = "pages/administration/activity.html";
const PATH: &str = "/admin/activity";
const PERIODS: [(&str, &str); 3] = [
    ("7", "an_period_7d"),
    ("30", "an_period_30d"),
    ("90", "an_period_90d"),
];
const USUAL_PERIOD: &str = "30";
/// The curves, by what they are of, and the title of each.
const CURVES: [(&str, &str); 4] = [
    ("messages", "cns_act_messages_title"),
    ("activeGuilds", "cns_act_servers_title"),
    ("voice", "cns_act_voice_title"),
    ("net", "cns_flow_title"),
];
const LINES: usize = 10;
const EMPTY: &str = "cns_nothing_measured_list";
const MINUTES_PER_HOUR: f64 = 60.0;

const TEXTS: &[&str] = &[
    "cns_act_categories_about",
    "cns_act_channels_about",
    "cns_act_content_empty",
    "cns_act_curve_hint",
    "cns_act_metrics_label",
    "cns_act_too_short",
    "cns_categories_title",
    "cns_channels_about",
    "cns_channels_title",
    "cns_content_habits",
    "cns_content_title",
    "cns_content_types",
    "cns_drawing_label",
    "cns_heat_about",
    "cns_heat_title",
    "cns_heat_unit",
    "cns_nothing_measured",
    "cns_period",
    "cns_retry",
    "cns_space_servers",
];

/// What of it is shown.
#[derive(Deserialize)]
pub struct Asked {
    days: Option<String>,
    curve: Option<String>,
    drawing: Option<String>,
}

/// The same once checked.
#[derive(Clone, Copy)]
struct Picked {
    days: &'static str,
    curve: &'static str,
    drawing: &'static str,
}

/// What the bot answers: `/api/admin/insights/activity`.
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Fleet {
    series: Vec<Day>,
    totals: Totals,
    /// Monday first, by hour, in UTC.
    heat: Option<Vec<Vec<f64>>>,
    guilds: Vec<Server>,
    silent_guilds: i64,
    channels: Vec<Channel>,
    categories: Vec<Category>,
    content: Option<Content>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Totals {
    messages_count: f64,
    reactions_count: f64,
    voice_minutes: f64,
    members_joined: i64,
    members_left: i64,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Day {
    date_key: String,
    messages_count: f64,
    reactions_count: f64,
    voice_minutes: f64,
    members_joined: f64,
    members_left: f64,
    active_guilds: f64,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Server {
    guild_id: String,
    name: Option<String>,
    icon: Option<String>,
    member_count: f64,
    messages: f64,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Channel {
    guild_id: String,
    name: Option<String>,
    guild_name: Option<String>,
    messages: f64,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Category {
    guild_id: String,
    name: Option<String>,
    guild_name: Option<String>,
    messages: f64,
    channels: i64,
}

/// What `pages/administration/activity.html` shows.
#[derive(Serialize)]
struct ActivityPage {
    /// Why nothing was measured.
    failure: Option<String>,
    periods: Vec<PageTab>,
    metrics: Vec<MetricTab>,
    cards: Vec<Card>,
    servers: Bars,
    channels: Bars,
    categories: Bars,
    heat: Option<Heat>,
    /// How many messages the mix is of.
    content_about: String,
    content: Option<Mix>,
    text: Texts,
}

pub async fn activity(Query(asked): Query<Asked>, visit: Visit) -> Response {
    let picked = Picked::of(&asked);
    let path = format!("/api/admin/insights/activity?days={}", picked.days);
    let fleet = visit.ask_bot_or_say::<Fleet>(&path).await;
    let console = Console::of(&visit.session, PATH).described(text("cns_act_desc"));
    let page = ActivityPage::of(fleet, picked);
    visit.show(TEMPLATE, &console, "activity", &page).await
}

impl Picked {
    fn of(asked: &Asked) -> Self {
        Self {
            days: known(&PERIODS, asked.days.as_deref(), USUAL_PERIOD),
            curve: known(&CURVES, asked.curve.as_deref(), CURVES[0].0),
            drawing: known(&DRAWINGS, asked.drawing.as_deref(), DRAWINGS[0].0),
        }
    }

    fn link(self) -> String {
        query_of(&[
            ("days", self.days),
            ("curve", self.curve),
            ("drawing", self.drawing),
        ])
    }
}

fn sheet_of(guild_id: &str) -> String {
    format!("/admin/servers/{guild_id}")
}

impl ActivityPage {
    fn of(fleet: Result<Fleet, String>, picked: Picked) -> Self {
        let (fleet, failure) = match fleet {
            Ok(fleet) => (Some(fleet), None),
            Err(why) => (None, Some(why)),
        };
        let metrics = metrics(fleet.as_ref(), picked);
        let fleet = fleet.unwrap_or_default();
        let content = fleet.content.as_ref();
        Self {
            failure,
            periods: PERIODS
                .iter()
                .map(|(days, label)| PageTab {
                    label: text(label),
                    icon: "",
                    href: Picked { days, ..picked }.link(),
                    active: *days == picked.days,
                })
                .collect(),
            metrics,
            cards: CURVES
                .iter()
                .map(|(name, title)| Card {
                    name,
                    title: text(title),
                    is_shown: *name == picked.curve,
                    drawings: drawings(picked.drawing, |drawing| {
                        Picked { drawing, ..picked }.link()
                    }),
                    charts: drawn(name, &fleet.series, picked.drawing),
                })
                .collect(),
            servers: ranked(fleet.guilds.iter().filter_map(Server::ranked).collect()),
            channels: ranked(fleet.channels.iter().map(Channel::ranked).collect()),
            categories: ranked(fleet.categories.iter().map(Category::ranked).collect()),
            heat: fleet.heat.as_deref().map(Heat::of),
            content_about: content
                .map(|content| {
                    text_with(
                        "cns_act_content_about",
                        &[("n", &compact(content.messages))],
                    )
                })
                .unwrap_or_default(),
            content: content.map(Mix::of),
            text: texts(TEXTS),
        }
    }
}

fn ranked(items: Vec<Ranked>) -> Bars {
    Bars::written(items, EMPTY, LINES, compact)
}

impl Server {
    /// `None` for one where nothing was written.
    fn ranked(&self) -> Option<Ranked> {
        let name = self.name.as_ref().unwrap_or(&self.guild_id);
        let members = text_with("cns_members_count", &[("n", &compact(self.member_count))]);
        (self.messages > 0.0).then(|| {
            Ranked::new(name.clone(), self.messages)
                .sub(members)
                .image(self.icon.as_deref())
                .leading_to(sheet_of(&self.guild_id))
        })
    }
}

impl Channel {
    fn ranked(&self) -> Ranked {
        let name = self.name.clone();
        let name = name.unwrap_or_else(|| text("cns_channel_deleted"));
        Ranked::new(format!("#{name}"), self.messages)
            .sub(self.guild_name.clone().unwrap_or_default())
            .leading_to(sheet_of(&self.guild_id))
    }
}

impl Category {
    fn ranked(&self) -> Ranked {
        let name = self.name.clone();
        let channels = counted(self.channels, "cns_channel_one", "cns_channel_many");
        let about = match &self.guild_name {
            Some(server) => format!("{server} · {channels}"),
            None => channels,
        };
        Ranked::new(
            name.unwrap_or_else(|| text("cns_no_category")),
            self.messages,
        )
        .sub(about)
        .leading_to(sheet_of(&self.guild_id))
    }
}

/// The figures over the curves, a dash in each when the bot didn't answer.
fn metrics(fleet: Option<&Fleet>, picked: Picked) -> Vec<MetricTab> {
    let series = fleet.map_or(&[] as &[Day], |fleet| fleet.series.as_slice());
    let metric = |curve: &'static str,
                  label: &str,
                  color: &'static str,
                  of: fn(&Day) -> f64,
                  value: Option<String>,
                  hint: Option<String>| {
        let recent: Vec<f64> = series.iter().map(of).collect();
        let value = value.unwrap_or_else(|| NOTHING.to_string());
        MetricTab {
            hint,
            href: Picked { curve, ..picked }.link(),
            active: curve == picked.curve,
            ..MetricTab::new(text(label), value, &recent, color)
        }
    };
    let totals = fleet.map(|fleet| &fleet.totals);
    let active: f64 = series.iter().map(|day| day.active_guilds).sum();
    let active = (active / series.len().max(1) as f64).round() as i64;
    vec![
        metric(
            "messages",
            "cns_messages",
            BLUE,
            |day| day.messages_count,
            totals.map(|totals| compact(totals.messages_count)),
            totals.map(|totals| {
                let count = compact(totals.reactions_count);
                text_with("cns_act_reactions", &[("n", &count)])
            }),
        ),
        metric(
            "activeGuilds",
            "cns_act_servers_by_day",
            ORANGE,
            |day| day.active_guilds,
            fleet.map(|_| number(active)),
            fleet.map(|fleet| {
                // `0 serveur`, as `1 serveur` in French.
                match fleet.silent_guilds {
                    0 => text("cns_act_silent_none"),
                    count => counted(count, "cns_act_silent_one", "cns_act_silent_many"),
                }
            }),
        ),
        metric(
            "voice",
            "cns_voice",
            GREEN,
            |day| (day.voice_minutes / MINUTES_PER_HOUR).round(),
            totals.map(|totals| voice(totals.voice_minutes)),
            None,
        ),
        metric(
            "net",
            "cns_net_members",
            YELLOW,
            |day| day.members_joined - day.members_left,
            totals.map(|totals| signed_or_zero(totals.members_joined - totals.members_left)),
            totals.map(|totals| {
                text_with(
                    "cns_net_hint",
                    &[
                        ("joined", &number(totals.members_joined)),
                        ("left", &number(totals.members_left)),
                    ],
                )
            }),
        ),
    ]
}

/// The curve in each of its drawings; none without two days to draw.
fn drawn(curve: &str, series: &[Day], picked: &str) -> Vec<Drawn> {
    if series.len() < 2 {
        return Vec::new();
    }
    let layer = |label: &str, color: &'static str, of: fn(&Day) -> f64| Layer {
        label: text(label),
        color,
        values: series.iter().map(of).collect(),
    };
    let layers = || match curve {
        "messages" => vec![
            layer("cns_messages", BLUE, |day| day.messages_count),
            layer("an_adv_row_reactions", ORANGE, |day| day.reactions_count),
        ],
        "activeGuilds" => vec![layer("cns_act_servers", ORANGE, |day| day.active_guilds)],
        "voice" => vec![layer("cns_act_voice_hours", GREEN, |day| {
            (day.voice_minutes / MINUTES_PER_HOUR * 10.0).round() / 10.0
        })],
        _ => vec![
            layer("cns_arrivals", GREEN, |day| day.members_joined),
            layer("cns_departures", YELLOW, |day| day.members_left),
        ],
    };
    let hours = |value: f64| text_with("anx_unit_hours", &[("count", &whole(value))]);
    let written: &dyn Fn(f64) -> String = if curve == "voice" { &hours } else { &whole };
    let names: Vec<String> = series.iter().map(|day| short_day(&day.date_key)).collect();
    Drawn::each(&names, layers, written, picked)
}
