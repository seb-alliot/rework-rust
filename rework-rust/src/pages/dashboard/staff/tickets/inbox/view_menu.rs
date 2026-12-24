//! The menu of the views, by what they are for, each with its count.
use super::{
    PATH,
    bot_answers::ListAnswer,
    ticket_list::{ViewEntry, ViewGroup},
};
use pages_core::dashboard::shared::{
    page::page_links::{link_to, query_of},
    writing::translated_texts::text,
};

pub(super) fn view_groups(
    guild: &str,
    answer: Option<&ListAnswer>,
    view: &str,
    sort: &str,
    query: &str,
) -> Vec<ViewGroup> {
    let counts = answer.map(|answer| &answer.views);
    let count_of = |each: &str| counts.and_then(|counts| counts.get(each).copied());
    let config = answer.map(|answer| &answer.config);
    let sla_configured = config.is_some_and(|config| {
        config.ticket_sla_first_response_minutes.unwrap_or(0) != 0
            || config.ticket_sla_resolution_hours.unwrap_or(0) != 0
    });
    let entry = |value: &'static str, label: &str, count: Option<i64>| ViewEntry {
        value,
        label: text(label),
        count,
        link: link_to(
            guild,
            &format!(
                "{PATH}{}",
                query_of(&[
                    ("view", if value == "open" { "" } else { value }),
                    ("sort", if sort == "newest" { "" } else { sort }),
                    ("q", query),
                ])
            ),
        ),
        is_on: value == view,
    };
    let mut watch = Vec::new();
    if sla_configured {
        watch.push(entry("breached", "th_view_breached", count_of("breached")));
    }
    if count_of("pending").unwrap_or(0) > 0 || view == "pending" {
        watch.push(entry("pending", "th_view_pending", count_of("pending")));
    }
    [
        (
            "tkt2_group_queue",
            vec![
                entry("open", "th_view_open", count_of("open")),
                entry("unassigned", "th_view_unassigned", count_of("unassigned")),
                entry("mine", "th_view_mine", count_of("mine")),
                entry(
                    "waiting_staff",
                    "th_view_waiting",
                    count_of("waiting_staff"),
                ),
            ],
        ),
        ("tkt2_group_watch", watch),
        (
            "tkt2_group_archive",
            vec![
                entry("closed", "th_view_closed", None),
                entry("all", "th_view_all", None),
            ],
        ),
    ]
    .into_iter()
    .filter(|(_, entries)| !entries.is_empty())
    .map(|(title, entries)| ViewGroup {
        title: text(title),
        entries,
    })
    .collect()
}

/// The view chosen, for the button that opens the others.
pub(super) fn chosen_view(groups: &[ViewGroup], view: &'static str) -> ViewEntry {
    groups
        .iter()
        .flat_map(|group| group.entries.iter())
        .find(|entry| entry.is_on)
        .cloned()
        .unwrap_or_else(|| ViewEntry {
            value: view,
            label: text("th_views"),
            count: None,
            link: String::new(),
            is_on: true,
        })
}
