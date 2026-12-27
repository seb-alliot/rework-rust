//! The rankings of members or channels: the first eight, and the whole list
//! once « Voir tout » put it in the address.
use runique::prelude::*;

use dashboard_frame::people::shown_members::{MemberFiles, ShownMember};
use guild_analytics::activity::activity_rankings;
use server_analytics_frame::overview::Ask;
use tools::{
    answers::route_answers::{query_in, read_answer},
    figures::charts::spark,
    page::page_links::channel_sheet,
    writing::translated_texts::{text, text_with},
};

/// The rows shown in the card, on the pages of Analytics.
pub const FIRST: usize = 8;
/// The rows of the whole list.
const WHOLE: usize = 500;

/// What the bot answers to `/analytics/activity/rankings`.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Answer {
    available: bool,
    total: f64,
    prev_total: f64,
    items: Vec<Item>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Item {
    id: String,
    name: Option<String>,
    avatar_url: Option<String>,
    /// Who opened it, for a temporary voice channel.
    owner_name: Option<String>,
    value: f64,
    previous: f64,
    spark: Vec<f64>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Dimension {
    Members,
    Channels,
}

/// A ranking a view shows.
pub struct Ranking {
    /// In the address once its whole list is open.
    pub id: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    pub icon: &'static str,
    pub dimension: Dimension,
    /// `messages` or `voice`.
    pub metric: &'static str,
    pub color: &'static str,
    pub written: fn(f64) -> String,
    /// The rows shown before the whole list.
    pub rows: usize,
}

/// As `top_list` of `components/analytics/top_list.html` takes it.
#[derive(Serialize)]
pub struct TopList {
    id: &'static str,
    title: String,
    description: String,
    icon: &'static str,
    entity_label: String,
    is_members: bool,
    color: &'static str,
    compare: bool,
    /// The bot didn't answer.
    failed: bool,
    available: bool,
    rows: Vec<Row>,
    total: String,
    see_all: String,
    whole: Option<Whole>,
}

#[derive(Serialize)]
struct Row {
    rank: usize,
    name: String,
    member: Option<ShownMember>,
    /// Of a channel.
    sheet: Option<String>,
    value: String,
    previous: Option<String>,
    /// The length of its bar, in percent of the first.
    fill: f64,
    spark: Option<String>,
}

/// The whole list, open with the page.
#[derive(Serialize)]
struct Whole {
    closes_to: String,
    rows: Vec<Row>,
}

pub async fn load(
    ask: &Ask<'_>,
    tab: &str,
    members: &MemberFiles<'_>,
    ranking: &Ranking,
) -> TopList {
    let settings = ask.settings;
    let is_whole = settings.all.as_deref() == Some(ranking.id);
    let dimension = match ranking.dimension {
        Dimension::Members => "members",
        Dimension::Channels => "channels",
    };
    let path = format!(
        "/analytics/activity/rankings?{}&metric={}&dimension={dimension}&limit={}",
        settings.query(),
        ranking.metric,
        if is_whole { WHOLE } else { ranking.rows },
    );
    let answer = read_answer::<Answer>(async {
        activity_rankings::read(
            ask.visit.engine(),
            ask.visit.member.clone(),
            query_in(&path)?,
            ask.visit.request_to(&path),
        )
        .await
    })
    .await;
    let failed = answer.is_none();
    let answer = answer.unwrap_or_default();
    let rows = rows_of(ask, &answer.items, ranking, members);
    let mut total = text_with(
        "anx_top_total",
        &[("value", &(ranking.written)(answer.total))],
    );
    if settings.compare && answer.prev_total > 0.0 {
        total.push_str(" · ");
        total.push_str(&text_with(
            "anx_previous_period",
            &[("value", &(ranking.written)(answer.prev_total))],
        ));
    }
    TopList {
        id: ranking.id,
        title: text(ranking.title),
        description: text(ranking.description),
        icon: ranking.icon,
        entity_label: text(match ranking.dimension {
            Dimension::Members => "anx_top_member",
            Dimension::Channels => "anx_top_channel",
        }),
        is_members: ranking.dimension == Dimension::Members,
        color: ranking.color,
        compare: settings.compare,
        failed,
        available: answer.available || failed,
        see_all: settings.href(tab, &[("all", Some(ranking.id.to_string()))]),
        whole: is_whole.then(|| Whole {
            closes_to: settings.href(tab, &[]),
            rows: rows_of(ask, &answer.items, ranking, members),
        }),
        rows: rows.into_iter().take(ranking.rows).collect(),
        total,
    }
}

fn rows_of(
    ask: &Ask<'_>,
    items: &[Item],
    ranking: &Ranking,
    members: &MemberFiles<'_>,
) -> Vec<Row> {
    let highest = items.first().map_or(1.0, |item| item.value).max(1.0);
    items
        .iter()
        .enumerate()
        .map(|(at, item)| {
            let (name, member) = match ranking.dimension {
                Dimension::Channels => (channel_name(item), None),
                Dimension::Members => {
                    let name = item
                        .name
                        .clone()
                        .unwrap_or_else(|| text("an_member_fallback"));
                    let member =
                        members.show(&item.id, Some(name.as_str()), item.avatar_url.as_deref());
                    (name, Some(member))
                }
            };
            Row {
                rank: at + 1,
                sheet: (ranking.dimension == Dimension::Channels)
                    .then(|| channel_sheet(ask.visit.guild_id(), &item.id))
                    .flatten(),
                name,
                member,
                value: (ranking.written)(item.value),
                previous: ask
                    .settings
                    .compare
                    .then(|| (ranking.written)(item.previous)),
                fill: (item.value / highest * 100.0).max(1.5),
                spark: spark(&item.spark),
            }
        })
        .collect()
}

fn channel_name(item: &Item) -> String {
    let Some(name) = &item.name else {
        return text("anx_channel_deleted");
    };
    let name = format!("#{name}");
    match item.owner_name.as_deref() {
        Some(owner) if !owner.is_empty() => {
            text_with("anx_channel_owner", &[("name", &name), ("owner", owner)])
        }
        _ => name,
    }
}
