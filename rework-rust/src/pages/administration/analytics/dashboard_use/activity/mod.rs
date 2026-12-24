//! `/admin/activity`: what every server writes together, when, where and in what
//! form, as `admin/Activity.svelte`.
mod bot_answers;
mod measures;

use runique::prelude::*;

use crate::{
    layout::{
        console::Console,
        figures::{Bars, Ranked, compact},
        visit::Visit,
    },
    servers::server_sheet::{
        activity::{Heat, Mix},
        known,
        overview::{Card, DRAWINGS, drawings},
    },
};
use bot_answers::{Category, Channel, Fleet, Server};
use measures::{drawn, metrics};
use pages_core::dashboard::shared::{
    figures::measures::{MetricTab, PageTab},
    page::page_links::query_of,
    writing::translated_texts::{Texts, text, text_with, texts},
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
