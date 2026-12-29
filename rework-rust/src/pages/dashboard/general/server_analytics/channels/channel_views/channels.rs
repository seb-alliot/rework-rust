//! Salons et catégories: each category with its channels, the written and the
//! voice on the same line. Sorted as on Discord, or by activity. It follows
//! the period alone.
use runique::chrono::NaiveDate;
use runique::prelude::*;

use guild_analytics::channels::channel_tree;
use server_analytics_frame::{
    drawing::chart_card::{relative_delta, written_minutes, written_number},
    overview::Ask,
};
use tools::{
    answers::route_answers::{query_in, read_answer},
    figures::measures::PageTab,
    page::page_links::{category_sheet, channel_sheet},
    writing::translated_texts::{change_in, percent, text, text_with},
};

/// What the address says of the views of Salons.
#[derive(Deserialize, Default)]
pub struct Asked {
    /// `activity`: the busiest first.
    sort: Option<String>,
    /// The health shown alone, as `dead`.
    pub status: Option<String>,
}

/// What the bot answers to `/analytics/channel-tree`.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Tree {
    totals: Totals,
    orphan: Option<Totals>,
    categories: Vec<Category>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Totals {
    messages: f64,
    voice_minutes: f64,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Category {
    id: Option<String>,
    name: Option<String>,
    messages: f64,
    voice_minutes: f64,
    prev_messages: f64,
    prev_voice_minutes: f64,
    authors: f64,
    channels: Vec<Channel>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Channel {
    id: String,
    name: String,
    /// `text`, `voice` or `forum`.
    kind: String,
    messages: f64,
    voice_minutes: f64,
    prev_messages: f64,
    prev_voice_minutes: f64,
    authors: f64,
    last_active_date: Option<String>,
}

/// What `components/analytics/channel_tree.html` shows.
#[derive(Serialize)]
pub struct ChannelTree {
    sorts: Vec<PageTab>,
    compare: bool,
    categories: Vec<Group>,
    /// Said under the table: the messages of channels deleted since.
    orphan: Option<String>,
}

#[derive(Serialize)]
struct Group {
    /// The key its rows are found by, to fold it.
    key: String,
    name: String,
    /// `None` for « Sans catégorie ».
    sheet: Option<String>,
    fold_label: String,
    unfold_label: String,
    line: Line,
    channels: Vec<Row>,
}

#[derive(Serialize)]
struct Row {
    name: String,
    sheet: Option<String>,
    /// `voice`, `forum` or empty, for its icon.
    kind: &'static str,
    quiet: Option<String>,
    line: Line,
}

/// The figures of a row.
#[derive(Serialize)]
struct Line {
    messages: String,
    voice: String,
    authors: String,
    share: String,
    change: String,
    /// `up`, `down` or empty.
    tone: &'static str,
}

/// `None` when it couldn't be read.
pub async fn load(ask: &Ask<'_>, asked: &Asked) -> Option<ChannelTree> {
    let address = format!("/analytics/channel-tree?{}", ask.settings.period_query());
    let tree = read_answer::<Tree>(async {
        channel_tree::read(
            ask.visit.engine(),
            ask.visit.member.clone(),
            query_in(&address)?,
        )
        .await
    })
    .await?;
    let by_activity = asked.sort.as_deref() == Some("activity");
    let today = runique::chrono::Utc::now()
        .with_timezone(ask.zone)
        .date_naive();
    let totals = &tree.totals;
    let mut categories = tree.categories;
    if by_activity {
        for category in &mut categories {
            category.channels.sort_by(|a, b| {
                activity(b.messages, b.voice_minutes)
                    .total_cmp(&activity(a.messages, a.voice_minutes))
            });
        }
        categories.sort_by(|a, b| {
            activity(b.messages, b.voice_minutes).total_cmp(&activity(a.messages, a.voice_minutes))
        });
    }
    let sort_tab = |id: Option<&str>, label: &str, active: bool| PageTab {
        label: text(label),
        icon: "",
        href: ask
            .settings
            .href("channels", &[("sort", id.map(str::to_string))]),
        active,
    };
    Some(ChannelTree {
        sorts: vec![
            sort_tab(None, "anx_channels_sort_discord", !by_activity),
            sort_tab(Some("activity"), "anx_channels_sort_activity", by_activity),
        ],
        compare: ask.settings.compare,
        categories: categories
            .iter()
            .map(|category| {
                let name = category
                    .name
                    .clone()
                    .unwrap_or_else(|| text("anx_channels_no_category"));
                Group {
                    key: category.id.clone().unwrap_or_else(|| "none".to_string()),
                    sheet: category
                        .id
                        .as_deref()
                        .and_then(|id| category_sheet(ask.visit.guild_id(), id))
                        .map(|sheet| ask.settings.over_period(&sheet)),
                    fold_label: text_with("anx_channels_collapse", &[("name", &name)]),
                    unfold_label: text_with("anx_channels_expand", &[("name", &name)]),
                    name,
                    line: Line {
                        messages: written_number(category.messages),
                        voice: minutes(category.voice_minutes),
                        authors: written_number(category.authors),
                        share: share(category.messages, totals.messages),
                        ..trend(category.messages, category.prev_messages)
                    },
                    channels: category
                        .channels
                        .iter()
                        .map(|channel| Row {
                            sheet: channel_sheet(ask.visit.guild_id(), &channel.id),
                            ..channel_row(channel, totals, today)
                        })
                        .collect(),
                }
            })
            .collect(),
        orphan: tree.orphan.map(|orphan| {
            text_with(
                "anx_channels_orphan",
                &[("count", &written_number(orphan.messages))],
            )
        }),
    })
}

fn channel_row(channel: &Channel, totals: &Totals, today: NaiveDate) -> Row {
    let voice = channel.kind == "voice";
    let (now, before) = if voice {
        (channel.voice_minutes, channel.prev_voice_minutes)
    } else {
        (channel.messages, channel.prev_messages)
    };
    Row {
        name: channel.name.clone(),
        sheet: None,
        kind: match channel.kind.as_str() {
            "voice" => "voice",
            "forum" => "forum",
            _ => "",
        },
        quiet: (!voice)
            .then(|| quiet(channel.last_active_date.as_deref(), today))
            .flatten(),
        line: Line {
            messages: if voice {
                "–".to_string()
            } else {
                written_number(channel.messages)
            },
            voice: minutes(channel.voice_minutes),
            authors: if voice {
                "–".to_string()
            } else {
                written_number(channel.authors)
            },
            share: if voice {
                share(channel.voice_minutes, totals.voice_minutes)
            } else {
                share(channel.messages, totals.messages)
            },
            ..trend(now, before)
        },
    }
}

/// What weighs a row when sorted by activity.
fn activity(messages: f64, voice_minutes: f64) -> f64 {
    messages + voice_minutes / 10.0
}

fn minutes(value: f64) -> String {
    if value > 0.0 {
        written_minutes(value)
    } else {
        "–".to_string()
    }
}

/// The part of the server: the messages for the written, the time for the voice.
fn share(part: f64, whole: f64) -> String {
    if whole > 0.0 {
        percent(part / whole * 100.0, 1)
    } else {
        "–".to_string()
    }
}

/// The change against the period before, the other figures left empty.
fn trend(now: f64, before: f64) -> Line {
    let delta = relative_delta(now, before);
    Line {
        messages: String::new(),
        voice: String::new(),
        authors: String::new(),
        share: String::new(),
        change: delta.map_or_else(
            || text("anx_delta_new"),
            |delta| change_in(delta, "percent", "n"),
        ),
        tone: match delta {
            Some(delta) if delta.abs() >= 0.05 && delta > 0.0 => "up",
            Some(delta) if delta.abs() >= 0.05 => "down",
            _ => "",
        },
    }
}

/// « Silencieux depuis N jours » after a week, or never active.
pub fn quiet(last_active_date: Option<&str>, today: NaiveDate) -> Option<String> {
    let Some(last) =
        last_active_date.and_then(|key| NaiveDate::parse_from_str(key.get(..10)?, "%Y-%m-%d").ok())
    else {
        return Some(text("anx_channel_never_active"));
    };
    let days = (today - last).num_days().max(0);
    (days >= 7).then(|| text_with("anx_channel_quiet", &[("days", &days.to_string())]))
}
