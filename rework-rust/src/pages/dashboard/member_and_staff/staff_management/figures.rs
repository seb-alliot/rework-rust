//! The figures over the tabs, each leading to the one that details it.
use runique::prelude::*;

use super::{Staff, Tab, link_of, polls};
use pages_core::dashboard::shared::writing::translated_texts::{number, text, text_with};

#[derive(Serialize)]
pub struct Figure {
    label: String,
    icon: &'static str,
    value: String,
    note: String,
    is_warning: bool,
    href: String,
}

pub fn staff_figures(staff: &Staff, guild_id: &str) -> Vec<Figure> {
    let counted = |name: &str, count: usize| {
        (count > 0).then(|| text_with(name, &[("n", &number(count as i64))]))
    };
    let figure = |tab: Tab, label: &str, icon, value: Option<usize>, note: String, is_warning| {
        staff.rights.sees(tab).then(|| Figure {
            label: text(label),
            icon,
            // The bot didn't answer.
            note: value.map_or_else(String::new, |_| note),
            value: value.map_or_else(|| "-".to_string(), |value| number(value as i64)),
            is_warning,
            href: link_of(guild_id, tab),
        })
    };
    let active: Vec<_> = staff.active().collect();
    let tutors = active.iter().filter(|member| member.is_tutor).count();
    let suspended = active
        .iter()
        .filter(|member| member.suspended_at.is_some())
        .count();
    let near = active
        .iter()
        .filter(|member| staff.config.is_near(member))
        .count();
    let team: Vec<String> = [
        counted("sx_kpi_tutors", tutors),
        counted("sx_kpi_suspended", suspended),
    ]
    .into_iter()
    .flatten()
    .collect();
    let inactive = staff.metrics.as_ref().map(|metrics| {
        metrics
            .iter()
            .filter(|metric| metric.has_inactivity_alert)
            .count()
    });
    let open = staff.polls.as_deref().map(polls::open);
    [
        figure(
            Tab::Members,
            "sx_kpi_team",
            "users",
            Some(active.len()),
            if team.is_empty() {
                text("sx_kpi_all_active")
            } else {
                team.join(" · ")
            },
            false,
        ),
        figure(
            Tab::Warnings,
            "sx_kpi_warnings",
            "alert-triangle",
            Some(staff.warnings_in_force()),
            counted("sx_kpi_near", near).unwrap_or_else(|| text("sx_kpi_no_risk")),
            near > 0,
        ),
        figure(
            Tab::Leadership,
            "sx_kpi_activity",
            "activity",
            inactive,
            text(if inactive.is_some_and(|count| count > 0) {
                "sx_kpi_in_decline"
            } else {
                "sx_kpi_all_steady"
            }),
            inactive.is_some_and(|count| count > 0),
        ),
        figure(
            Tab::Polls,
            "sx_kpi_polls",
            "bar-chart",
            open,
            counted("sx_kpi_to_vote", staff.votes_to_give())
                .unwrap_or_else(|| text("sx_kpi_up_to_date")),
            false,
        ),
    ]
    .into_iter()
    .flatten()
    .collect()
}
