//! What the tags led to: the journal of the detections, the waves and what
//! still blocks a server's tag after one.
use chrono_tz::Tz;
use runique::prelude::*;

use super::{
    bot_answers::{Event, Rule, Stats, Wave},
    labels::{action_label, status_of, trigger_label},
    templates::WaveBlock,
};
use pages_core::dashboard::shared::{
    page::page_links::link_to,
    writing::translated_texts::{day_and_time, text, text_with},
};

#[derive(Serialize)]
pub(super) struct ShownEvent {
    pub(super) id: String,
    pub(super) user: String,
    pub(super) profile: String,
    pub(super) tag: String,
    pub(super) trigger: String,
    pub(super) action: String,
    pub(super) status: String,
    pub(super) tone: &'static str,
    pub(super) pending: String,
    pub(super) when: String,
}

#[derive(Serialize)]
pub(super) struct ShownWave {
    pub(super) id: String,
    pub(super) kind: String,
    pub(super) tag: String,
    pub(super) status: String,
    pub(super) when: String,
}

/// How many detections were applied, and how many only tried.
pub(super) fn events_hint(stats: &Stats) -> String {
    text_with(
        "tam_stat_events_hint",
        &[
            (
                "applied",
                &stats
                    .by_status
                    .get("APPLIED")
                    .copied()
                    .unwrap_or(0)
                    .to_string(),
            ),
            (
                "test",
                &stats
                    .by_status
                    .get("DRY_RUN")
                    .copied()
                    .unwrap_or(0)
                    .to_string(),
            ),
        ],
    )
}

pub(super) fn shown_events(events: Vec<Event>, guild_id: &str, zone: &Tz) -> Vec<ShownEvent> {
    events
        .into_iter()
        .map(|event| {
            let (status, tone) = status_of(&event.status);
            ShownEvent {
                user: event.user_tag.unwrap_or_else(|| event.user_id.clone()),
                profile: link_to(guild_id, &format!("/members/{}", event.user_id)),
                tag: event.tag.unwrap_or_else(|| "?".to_string()),
                trigger: trigger_label(&event.trigger),
                action: action_label(&event.action),
                pending: match (event.status.as_str(), event.due_at, event.escalate_action) {
                    ("PENDING", Some(due), Some(next)) => text_with(
                        "tam_pending_until",
                        &[
                            ("action", &action_label(&next)),
                            ("date", &day_and_time(&due, zone)),
                        ],
                    ),
                    _ => String::new(),
                },
                when: day_and_time(&event.created_at, zone),
                status,
                tone,
                id: event.id,
            }
        })
        .collect()
}

pub(super) fn shown_waves(waves: Vec<Wave>, zone: &Tz) -> Vec<ShownWave> {
    waves
        .into_iter()
        .map(|wave| ShownWave {
            kind: text_with(
                if wave.kind == "ARRIVALS" {
                    "tam_wave_arrivals"
                } else {
                    "tam_wave_adopt"
                },
                &[("count", &wave.user_ids.len().to_string())],
            ),
            tag: wave.tag.unwrap_or_else(|| "?".to_string()),
            status: text(match wave.status.as_str() {
                "OPEN" => "tam_wave_status_open",
                "SANCTIONED" => "tam_wave_status_sanctioned",
                "IGNORED" => "tam_wave_status_ignored",
                _ => "tam_wave_status_blocked",
            }),
            when: day_and_time(&wave.created_at, zone),
            id: wave.id,
        })
        .collect()
}

pub(super) fn wave_blocks(wave_rules: &[Rule], zone: &Tz) -> Vec<WaveBlock> {
    wave_rules
        .iter()
        .map(|rule| WaveBlock {
            id: rule.id.clone(),
            text: format!(
                "{} · {}",
                rule.target_name
                    .clone()
                    .or_else(|| rule.target_guild_id.clone())
                    .unwrap_or_default(),
                text_with(
                    "tam_until",
                    &[(
                        "date",
                        &rule
                            .expires_at
                            .map(|date| day_and_time(&date, zone))
                            .unwrap_or_default()
                    )]
                )
            ),
            delete_label: text_with("tam_delete_rule", &[("name", &rule.name)]),
        })
        .collect()
}
