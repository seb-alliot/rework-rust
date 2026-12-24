//! What the members who wear the tag did, and what is done of it: the sanctions,
//! the rule of the tags' automod and its journal.
use runique::prelude::*;

use super::{
    Opened,
    answer::{Event, Moderation, Rule, Sanction},
};
use crate::drawing::{
    chart_card::written_number,
    parts::{Bar, bars},
};
use page_tag_automod::labels::{action_label, status_of, trigger_label};
use pages_core::dashboard::shared::{
    people::shown_members::ShownMember,
    writing::{
        local_dates::{DatedText, LocalDate, Written},
        translated_texts::{text, text_with},
    },
};

/// Blocked by that many servers, the tag is a danger.
const MANY_BLOCKS: i64 = 3;

#[derive(Serialize)]
pub struct ModerationTab {
    signal: Option<Signal>,
    rule: Option<ShownRule>,
    sanctions: Vec<Bar>,
    recent: Vec<ShownSanction>,
    journal_description: String,
    journal: Vec<ShownEvent>,
}

#[derive(Serialize)]
struct Signal {
    text: String,
    level: &'static str,
}

#[derive(Serialize)]
struct ShownRule {
    label: String,
    is_disabled: bool,
    until: Option<DatedText>,
}

#[derive(Serialize)]
struct ShownSanction {
    member: ShownMember,
    reason: String,
    kind: String,
    date: LocalDate,
}

#[derive(Serialize)]
struct ShownEvent {
    who: String,
    trigger: String,
    action: String,
    status: String,
    tone: &'static str,
    date: LocalDate,
}

impl ModerationTab {
    pub fn of(opened: &Opened<'_>, moderation: &Moderation) -> Self {
        let (fleet, by_kind) = (&moderation.fleet, &moderation.sanctions_by_type);
        let counts: Vec<f64> = by_kind.iter().map(|kind| kind.count).collect();
        Self {
            signal: (fleet.blocks > 0 || fleet.wave_reports > 0).then(|| Signal {
                text: text_with(
                    "svdx_fleet_signal",
                    &[
                        ("blocks", &fleet.blocks.to_string()),
                        ("waves", &fleet.wave_reports.to_string()),
                    ],
                ),
                level: if fleet.blocks >= MANY_BLOCKS {
                    "danger"
                } else {
                    "warning"
                },
            }),
            rule: moderation
                .rule
                .as_ref()
                .map(|rule| ShownRule::of(opened, rule)),
            sanctions: bars(
                by_kind
                    .iter()
                    .map(|kind| Bar {
                        label: sanction_label(&kind.kind),
                        value_label: written_number(kind.count),
                        ..Bar::default()
                    })
                    .collect(),
                &counts,
                None,
            ),
            recent: moderation
                .recent_sanctions
                .iter()
                .map(|sanction| ShownSanction::of(opened, sanction))
                .collect(),
            journal_description: text_with(
                "svdx_journal_desc",
                &[("waves", &moderation.waves.to_string())],
            ),
            journal: moderation
                .events
                .iter()
                .map(|event| ShownEvent::of(opened, event))
                .collect(),
        }
    }
}

fn sanction_label(kind: &str) -> String {
    text(match kind {
        "WARN" => "anx_mod_warn",
        "TIMEOUT" => "anx_mod_timeout",
        "KICK" => "anx_mod_kick",
        "SOFTBAN" => "anx_mod_softban",
        "TEMP_BAN" => "anx_mod_tempban",
        "BAN" => "anx_mod_ban",
        "JAIL" => "tam_action_jail",
        _ => return kind.to_string(),
    })
}

fn short_day(opened: &Opened<'_>, date: Option<&DateTime<Utc>>) -> LocalDate {
    LocalDate::or(date, Written::ShortDay, opened.zone, "chd_unknown")
}

impl ShownRule {
    fn of(opened: &Opened<'_>, rule: &Rule) -> Self {
        Self {
            label: if rule.effect == "ALLOW" {
                text("svdx_rule_allowed")
            } else {
                text_with(
                    "svdx_rule_blocked",
                    &[("action", &action_label(&rule.action))],
                )
            },
            is_disabled: !rule.enabled,
            until: rule.expires_at.as_ref().map(|date| {
                DatedText::of(
                    "tam_until",
                    LocalDate::of(date, Written::Moment, opened.zone),
                )
            }),
        }
    }
}

impl ShownSanction {
    fn of(opened: &Opened<'_>, sanction: &Sanction) -> Self {
        Self {
            member: opened.files.show(
                &sanction.target_user_id,
                sanction.target_tag.as_deref(),
                None,
            ),
            reason: sanction.reason.clone().unwrap_or_default(),
            kind: sanction_label(&sanction.kind),
            date: short_day(opened, sanction.created_at.as_ref()),
        }
    }
}

impl ShownEvent {
    fn of(opened: &Opened<'_>, event: &Event) -> Self {
        let (status, tone) = status_of(&event.status);
        Self {
            who: event
                .user_tag
                .clone()
                .unwrap_or_else(|| event.user_id.clone()),
            trigger: trigger_label(&event.trigger),
            action: action_label(&event.action),
            status,
            // The journal of the module calls it `error`, the badges `danger`.
            tone: if tone == "error" { "danger" } else { tone },
            date: short_day(opened, event.created_at.as_ref()),
        }
    }
}
