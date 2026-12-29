//! Lifecycle of the members here: new, regular, casual, reactivated,
//! declining, dormant, silent. A bar shows the split, the tiles the change
//! since the end of the period before, the transitions say who changed box,
//! and the lists give the members to reach out to (the most present before
//! first). The list shown is in the address (`?list=`).
mod bot_answers;

use runique::chrono::{NaiveDate, Utc};
use runique::prelude::*;

use bot_answers::{Answer, Member};
use dashboard_frame::people::shown_members::{MemberFiles, ShownMember};
use guild_analytics::headcount::life_cycle;
use server_analytics_frame::{
    drawing::chart_card::{SERIES, SERIES_NEUTRAL, ServerTag, day_and_month, written_number},
    overview::Ask,
};
use tools::{
    answers::route_answers::{query_in, read_answer},
    page::filter_links::CountedFilter,
    writing::translated_texts::{labeled, percent, text, text_with},
};

/// The segments, in the order of the bar.
const ORDER: [&str; 7] = [
    "new",
    "regular",
    "casual",
    "reactivated",
    "declining",
    "dormant",
    "silent",
];

/// The lists the pills open.
const LISTS: [&str; 4] = ["declining", "dormant", "reactivated", "new"];

/// What the address asks.
#[derive(Deserialize, Default)]
pub struct Asked {
    list: Option<String>,
}

/// What `components/analytics/lifecycle.html` shows.
#[derive(Serialize)]
pub struct Lifecycle {
    channel_ignored: bool,
    description: String,
    /// Said by a reader instead of the bar.
    bar_label: String,
    parts: Vec<Part>,
    tiles: Vec<Tile>,
    list_description: String,
    pills: Vec<CountedFilter>,
    is_new_list: bool,
    members: Vec<Row>,
    transitions_description: String,
    transitions: Vec<Step>,
}

#[derive(Serialize)]
struct Part {
    grow: f64,
    color: &'static str,
    title: String,
}

#[derive(Serialize)]
struct Tile {
    label: String,
    hint: String,
    color: &'static str,
    value: String,
    share: String,
    /// The change, shown when compared.
    change: Option<Change>,
}

#[derive(Serialize)]
struct Change {
    text: String,
    is_good: bool,
}

#[derive(Serialize)]
struct Row {
    member: ShownMember,
    tag: Option<ServerTag>,
    meta: String,
    /// `before → now j`, apart from the new ones.
    days: String,
}

#[derive(Serialize)]
struct Step {
    from: String,
    from_color: &'static str,
    to: String,
    to_color: &'static str,
    count: String,
}

/// `None` when the statistics can't be read.
pub async fn load(ask: &Ask<'_>, asked: &Asked, members: &MemberFiles<'_>) -> Option<Lifecycle> {
    let settings = ask.settings;
    let path = format!("/analytics/audience/lifecycle?{}", settings.query());
    let answer = read_answer::<Answer>(async {
        life_cycle::read(
            ask.visit.engine(),
            ask.visit.member.clone(),
            query_in(&path)?,
        )
        .await
    })
    .await?;
    let count = |segment: &str| answer.counts.get(segment).copied().unwrap_or(0.0);
    let total: f64 = ORDER.iter().map(|segment| count(segment)).sum();
    let list = asked
        .list
        .as_deref()
        .and_then(|asked| LISTS.into_iter().find(|list| *list == asked))
        .unwrap_or(LISTS[0]);
    let is_new_list = list == "new";
    let today = Utc::now().date_naive();
    let shown_total = written_number(total);
    Some(Lifecycle {
        channel_ignored: answer.channel_ignored,
        description: text_with(
            "anx_seg_desc",
            &[
                ("date", &day_and_month(&answer.as_of)),
                ("total", &shown_total),
            ],
        ),
        bar_label: ORDER
            .iter()
            .map(|segment| format!("{} {}", label(segment), written_number(count(segment))))
            .collect::<Vec<_>>()
            .join(", "),
        parts: ORDER
            .iter()
            .filter(|segment| count(segment) > 0.0)
            .map(|segment| Part {
                grow: count(segment),
                color: color(segment),
                title: labeled(label(segment), written_number(count(segment))),
            })
            .collect(),
        tiles: ORDER
            .iter()
            .map(|segment| {
                let before = answer.prev_counts.get(*segment).copied().unwrap_or(0.0);
                tile(segment, count(segment), before, total, settings.compare)
            })
            .collect(),
        list_description: hint(list),
        pills: LISTS
            .iter()
            .map(|segment| CountedFilter {
                label: label(segment),
                count: Some(written_number(count(segment))),
                href: settings.href("lifecycle", &[("list", Some((*segment).to_string()))]),
                active: *segment == list,
            })
            .collect(),
        is_new_list,
        members: answer
            .lists
            .get(list)
            .map(Vec::as_slice)
            .unwrap_or_default()
            .iter()
            .map(|member| row(member, members, is_new_list, today))
            .collect(),
        transitions_description: text_with(
            "anx_seg_transitions_desc",
            &[("date", &day_and_month(&answer.prev_as_of))],
        ),
        transitions: answer
            .transitions
            .iter()
            .map(|step| Step {
                from: label(&step.from),
                from_color: color(&step.from),
                to: label(&step.to),
                to_color: color(&step.to),
                count: written_number(step.count),
            })
            .collect(),
    })
}

/// How many members `segment` holds, out of `total`, against `before`.
fn tile(segment: &str, now: f64, before: f64, total: f64, compare: bool) -> Tile {
    let change = now - before;
    let share = if total > 0.0 {
        now / total * 100.0
    } else {
        0.0
    };
    Tile {
        label: label(segment),
        hint: hint(segment),
        color: color(segment),
        value: written_number(now),
        share: percent(share, 1),
        change: (compare && change != 0.0).then(|| Change {
            text: format!(
                "{}{}",
                if change > 0.0 { '+' } else { '−' },
                written_number(change.abs())
            ),
            is_good: (change > 0.0) == !matches!(segment, "declining" | "dormant" | "silent"),
        }),
    }
}

fn row(member: &Member, members: &MemberFiles<'_>, is_new_list: bool, today: NaiveDate) -> Row {
    let days = if is_new_list {
        String::new()
    } else {
        let recent = text_with(
            "an_adv_duration_days",
            &[("n", &written_number(member.recent_days))],
        );
        format!("{} → {recent}", written_number(member.previous_days))
    };
    Row {
        member: members.show(
            &member.user_id,
            member.name.as_deref(),
            member.avatar_url.as_deref(),
        ),
        tag: member.server_tag.as_ref().map(|tag| ServerTag {
            text: tag.tag.clone(),
            badge_url: tag.badge_url.clone().unwrap_or_default(),
        }),
        meta: meta(member, is_new_list, today),
        days,
    }
}

/// When the member came, or was last seen.
fn meta(member: &Member, is_new_list: bool, today: NaiveDate) -> String {
    if is_new_list && let Some(joined_at) = &member.joined_at {
        let key: String = joined_at.chars().take(10).collect();
        return text_with("anx_seg_joined", &[("date", &day_and_month(&key))]);
    }
    match &member.last_active {
        Some(last_active) => {
            let days = NaiveDate::parse_from_str(
                &last_active.chars().take(10).collect::<String>(),
                "%Y-%m-%d",
            )
            .map_or(0, |date| (today - date).num_days());
            text_with(
                "anx_seg_last_seen",
                &[("days", &written_number(days as f64))],
            )
        }
        None => text("anx_seg_never_seen"),
    }
}

fn label(segment: &str) -> String {
    text(match segment {
        "new" => "anx_seg_new",
        "regular" => "anx_seg_regular",
        "casual" => "anx_seg_casual",
        "reactivated" => "anx_seg_reactivated",
        "declining" => "anx_seg_declining",
        "dormant" => "anx_seg_dormant",
        _ => "anx_seg_silent",
    })
}

fn hint(segment: &str) -> String {
    text(match segment {
        "new" => "anx_seg_new_hint",
        "regular" => "anx_seg_regular_hint",
        "casual" => "anx_seg_casual_hint",
        "reactivated" => "anx_seg_reactivated_hint",
        "declining" => "anx_seg_declining_hint",
        "dormant" => "anx_seg_dormant_hint",
        _ => "anx_seg_silent_hint",
    })
}

fn color(segment: &str) -> &'static str {
    match segment {
        "new" => SERIES[0],
        "regular" => SERIES[2],
        "casual" => SERIES[3],
        "reactivated" => SERIES[6],
        "declining" => SERIES[1],
        "dormant" => SERIES[4],
        _ => SERIES_NEUTRAL,
    }
}
