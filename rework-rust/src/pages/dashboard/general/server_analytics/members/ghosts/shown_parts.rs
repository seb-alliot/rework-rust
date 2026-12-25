//! The parts of the view: the statuses, the settings, the members and the
//! cleanups done.
use chrono_tz::Tz;

use super::{
    bot_answers::{Config, Distribution, MemberAnswer, RunAnswer},
    page_parts::{Filter, NumberField, Row, Run, SettingsForm, Target, Tile},
    protection_label,
    statuses::{PRUNABLE, STATUSES},
    written_voice,
};
use dashboard_frame::people::shown_members::MemberFiles;
use server_analytics_frame::drawing::dates::{instant, written_day};
use tools::{
    forms::form_choices::Choice,
    writing::translated_texts::{number, text, text_with},
};

pub(super) fn day_or_never(iso: &Option<String>, zone: &Tz) -> String {
    iso.as_deref()
        .and_then(instant)
        .map_or_else(|| text("ghost_never"), |at| written_day(&at, zone))
}

/// How many members each status counts; picked, it filters the list.
pub(super) fn tiles(
    distribution: &Distribution,
    picked: Option<&str>,
    link: &dyn Fn(Option<&str>, i64) -> String,
) -> Vec<Tile> {
    STATUSES
        .iter()
        .map(|status| {
            let count = distribution.counts.get(status.id).copied().unwrap_or(0.0);
            Tile {
                label: text(status.label),
                description: text(status.description),
                color: status.color,
                icon: status.icon,
                count: number(count as i64),
                share: if distribution.total > 0.0 {
                    (count / distribution.total * 100.0).round() as i64
                } else {
                    0
                },
                // Picked again, a status frees the list.
                href: link((picked != Some(status.id)).then_some(status.id), 1),
                active: picked == Some(status.id),
            }
        })
        .collect()
}

pub(super) fn settings_form(config: &Config, roles: Option<Vec<Choice>>) -> SettingsForm {
    SettingsForm {
        enabled: config.enabled,
        numbers: vec![
            NumberField {
                name: "inactiveDays",
                label: text("ghost_inactive_days"),
                help: text("ghost_inactive_days_help"),
                min: 7,
                max: 730,
                value: config.inactive_days,
            },
            NumberField {
                name: "spectatorWindowDays",
                label: text("ghost_spectator_window"),
                help: text("ghost_spectator_window_help"),
                min: 1,
                max: 365,
                value: config.spectator_window_days,
            },
            NumberField {
                name: "gracePeriodDays",
                label: text("ghost_grace_period"),
                help: text("ghost_grace_period_help"),
                min: 0,
                max: 365,
                value: config.grace_period_days,
            },
            NumberField {
                name: "maxPruneBatch",
                label: text("ghost_max_batch"),
                help: text("ghost_max_batch_help"),
                min: 1,
                max: 500,
                value: config.max_prune_batch,
            },
        ],
        protect_staff: config.protect_staff,
        protect_boosters: config.protect_boosters,
        roles: roles
            .unwrap_or_default()
            .into_iter()
            .map(|role| Choice {
                name: format!("@{}", role.name),
                ..role
            })
            .collect(),
        protected_roles: config.protected_role_ids.clone(),
    }
}

pub(super) fn filters(
    picked: Option<&str>,
    link: &dyn Fn(Option<&str>, i64) -> String,
) -> Vec<Filter> {
    std::iter::once(Filter {
        label: text("ghost_filter_all"),
        href: link(None, 1),
        active: picked.is_none(),
        color: "",
    })
    .chain(STATUSES.iter().map(|status| Filter {
        label: text(status.label),
        href: link(Some(status.id), 1),
        active: picked == Some(status.id),
        color: status.color,
    }))
    .collect()
}

pub(super) fn rows(list: &[MemberAnswer], members: &MemberFiles<'_>, zone: &Tz) -> Vec<Row> {
    list.iter()
        .map(|member| {
            let status = STATUSES.iter().find(|status| status.id == member.status);
            Row {
                member: members.show(
                    &member.user_id,
                    Some(
                        member
                            .display_name
                            .as_deref()
                            .filter(|name| !name.is_empty())
                            .unwrap_or(&member.username),
                    ),
                    member.avatar_url.as_deref(),
                ),
                status: status.map_or_else(|| member.status.clone(), |status| text(status.label)),
                color: status.map_or("#747f8d", |status| status.color),
                last_message: day_or_never(&member.last_message_at, zone),
                last_silent: day_or_never(&member.last_silent_activity_at, zone),
                messages: number(member.message_count),
                voice: written_voice(member.voice_time_seconds),
                protections: member
                    .protections
                    .iter()
                    .map(|protection| protection_label(protection))
                    .collect(),
            }
        })
        .collect()
}

pub(super) fn runs(runs: &[RunAnswer], zone: &Tz) -> Vec<Run> {
    runs.iter()
        .map(|run| Run {
            tone: match run.status.as_str() {
                "COMPLETED" => "success",
                "PARTIAL" => "warning",
                _ => "error",
            },
            status: run.status.clone(),
            entry: text_with(
                "ghost_history_entry",
                &[
                    ("n", &run.success_count.to_string()),
                    ("t", &run.total_targeted.to_string()),
                ],
            ),
            by: format!(
                "{} · {}",
                run.executed_by_name,
                day_or_never(&Some(run.started_at.clone()), zone)
            ),
        })
        .collect()
}

/// The statuses a cleanup may take.
pub(super) fn targets() -> Vec<Target> {
    PRUNABLE
        .iter()
        .map(|at| {
            let status = &STATUSES[*at];
            Target {
                id: status.id,
                label: text(status.label),
                color: status.color,
                picked: status.id == "INACTIVE",
            }
        })
        .collect()
}
