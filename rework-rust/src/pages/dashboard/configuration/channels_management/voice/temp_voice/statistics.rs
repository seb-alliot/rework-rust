//! How the temporary voice channels are used.
use runique::prelude::*;

use dashboard_frame::{
    people::shown_members::{MemberFiles, ShownMember},
    visit::member_visit::Visit,
};
use guild_channels::management::temp_voice_statistics;
use guild_core::access::Own;
use tools::{
    answers::route_answers::read_answer,
    figures::charts::{Chart, Kind, Plot, Series},
    writing::translated_texts::{decimal, text, text_with},
};

const COLOR: &str = "var(--series-1)";

/// `/channels-management/temp-voice/stats`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Answer {
    days: i64,
    created: usize,
    creators: usize,
    avg_minutes: Option<i64>,
    voice_minutes: i64,
    per_day: Vec<OpenedInDay>,
    top_creators: Vec<Creator>,
    categories: Vec<Category>,
}

#[derive(Deserialize)]
struct OpenedInDay {
    date: String,
    count: usize,
}

#[derive(Deserialize)]
struct Creator {
    id: String,
    name: Option<String>,
    count: usize,
}

#[derive(Deserialize)]
struct Category {
    name: Option<String>,
    count: usize,
}

/// As `temp_voice_statistics` takes them.
#[derive(Serialize)]
pub struct Statistics {
    period: String,
    created: String,
    creators: String,
    average: String,
    voice: String,
    is_empty: bool,
    per_day: Chart,
    top: Vec<TopCreator>,
    categories: Vec<Bar>,
}

#[derive(Serialize)]
struct TopCreator {
    member: ShownMember,
    value_label: String,
    percent: f64,
}

#[derive(Serialize)]
struct Bar {
    label: String,
    value_label: String,
    percent: f64,
    /// That of the list.
    color: &'static str,
}

/// `45 min`, or `1 h 05`
fn duration(minutes: i64) -> String {
    if minutes < 60 {
        format!("{minutes} min")
    } else {
        format!("{} h {:02}", minutes / 60, minutes % 60)
    }
}

/// `2026-12-27` as `27/12`.
fn short_day(date: &str) -> String {
    let mut parts = date.rsplit('-');
    let day = parts.next().unwrap_or_default();
    format!("{day}/{}", parts.next().unwrap_or_default())
}

/// The width of a bar, the first one being the longest.
fn percent(count: usize, most: Option<usize>) -> f64 {
    count as f64 / most.unwrap_or(1).max(1) as f64 * 100.0
}

/// `None` when they can't be read.
pub(super) async fn statistics(visit: &Visit, members: &MemberFiles<'_>) -> Option<Statistics> {
    let answer = read_answer::<Answer>(temp_voice_statistics::read(
        visit.engine(),
        Own(visit.member.clone()),
    ))
    .await?;
    let ids: Vec<&str> = answer
        .top_creators
        .iter()
        .map(|one| one.id.as_str())
        .collect();
    let known = named_members::members(visit, &ids).await;
    let most_opened = answer.top_creators.first().map(|one| one.count);
    let most_held = answer.categories.first().map(|one| one.count);
    let top = answer.top_creators.iter().map(|creator| {
        let identity = known.get(&creator.id);
        let name = identity.map(|identity| identity.display_name.as_str());
        let avatar = identity.and_then(|identity| identity.avatar_url.as_deref());
        TopCreator {
            member: members.show(&creator.id, creator.name.as_deref().or(name), avatar),
            value_label: decimal(creator.count as f64, 0),
            percent: percent(creator.count, most_opened),
        }
    });
    let categories = answer.categories.into_iter().map(|category| Bar {
        label: category
            .name
            .unwrap_or_else(|| text("cm_tv_stats_no_category")),
        value_label: decimal(category.count as f64, 0),
        percent: percent(category.count, most_held),
        color: COLOR,
    });
    Some(Statistics {
        period: text_with("cm_tv_stats_period", &[("days", &answer.days.to_string())]),
        created: answer.created.to_string(),
        creators: answer.creators.to_string(),
        average: answer.avg_minutes.map_or_else(|| "-".to_string(), duration),
        voice: duration(answer.voice_minutes),
        is_empty: answer.created == 0,
        per_day: opened_by_day(&answer.per_day),
        top: top.collect(),
        categories: categories.collect(),
    })
}

fn opened_by_day(days: &[OpenedInDay]) -> Chart {
    Plot {
        color: COLOR,
        names: days.iter().map(|day| short_day(&day.date)).collect(),
        series: vec![Series {
            label: text("cm_tv_stats_created"),
            kind: Kind::Main,
            values: days.iter().map(|day| Some(day.count as f64)).collect(),
        }],
        range: None,
        has_bars: true,
        written: &|value| decimal(value, 0),
    }
    .draw()
}
