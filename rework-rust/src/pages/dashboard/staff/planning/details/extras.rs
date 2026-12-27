//! Something of the rest of the server opened, only read here.
use super::{Details, Fact, Link, Reader, Removal, badges::Badge};
use crate::{answer::Extra, items::Layer};
use tools::{
    forms::form_choices::channel_name,
    page::page_links::link_to,
    writing::translated_texts::{text, text_with},
};

/// How often a reminder comes back.
fn repetition(reminder: &Extra) -> Option<Fact> {
    let label = match reminder.words("repeat")? {
        "daily" => "planning_repeat_daily",
        "weekly" => "planning_repeat_weekly",
        "monthly" => "planning_repeat_monthly",
        _ => return None,
    };
    Some(Fact {
        icon: "refresh-cw",
        text: text(label),
    })
}

impl Reader<'_> {
    pub(super) fn extra(&self, layer: Layer, extra: &Extra, details: Details) -> Details {
        if layer == Layer::Reminder {
            return Details {
                description: self.described(extra.description.as_ref()),
                lines: repetition(extra).into_iter().collect(),
                note: Some(text("planning_reminder_private")),
                removal: Some(Removal {
                    label: text("planning_reminder_delete"),
                    ..self.removal("reminders", &extra.id)
                }),
                ..details
            };
        }
        let channel = extra
            .words("channelId")
            .map(|id| channel_name(id, self.channels));
        let count = |key: &str| extra.count(key).unwrap_or_default().to_string();
        let status = extra.words("status").unwrap_or_default();
        let (mut badges, mut lines, mut facts) = (Vec::new(), Vec::new(), Vec::new());
        match layer {
            Layer::ServerEvent => {
                badges.extend(match status {
                    "SCHEDULED" => Some(Badge::of("planning_event_status_scheduled", "primary")),
                    "ACTIVE" => Some(Badge::of("planning_event_status_active", "warning")),
                    "COMPLETED" => Some(Badge::of("planning_event_status_completed", "success")),
                    _ => None,
                });
                if let Some(interested) = extra.count("interested") {
                    let count = interested.to_string();
                    facts.push(text_with("planning_event_interested", &[("count", &count)]));
                }
                let place = extra.words("location").map(str::to_owned).or(channel);
                lines.extend(place.map(|text| Fact {
                    icon: "map-pin",
                    text,
                }));
            }
            Layer::Giveaway => {
                badges.push(if extra.is("ended") {
                    Badge::of("planning_giveaway_ended", "success")
                } else {
                    Badge::of("planning_giveaway_ends", "primary")
                });
                facts.push(text_with(
                    "planning_giveaway_participants",
                    &[
                        ("count", &count("participants")),
                        ("winners", &count("winnerCount")),
                    ],
                ));
            }
            Layer::Tournament => {
                badges.extend(match status {
                    "DRAFT" => Some(Badge::of("trn_status_draft", "neutral")),
                    "REGISTRATION" => Some(Badge::of("trn_status_registration", "success")),
                    "RUNNING" => Some(Badge::of("trn_status_running", "primary")),
                    "FINISHED" => Some(Badge::of("trn_status_finished", "warning")),
                    _ => None,
                });
                facts.push(text_with(
                    "planning_tournament_entrants",
                    &[("count", &count("entrants"))],
                ));
            }
            Layer::Lottery => {
                badges.push(match status {
                    "DRAWN" => Badge::of("lot_status_drawn", "success"),
                    "DRAFT" => Badge::of("lot_status_draft", "neutral"),
                    _ => Badge::of("planning_giveaway_ends", "primary"),
                });
                facts.push(text_with(
                    "planning_lottery_tickets",
                    &[("count", &count("tickets"))],
                ));
            }
            Layer::XpBoost => {
                badges.push(Badge {
                    label: extra.boost_title(),
                    tone: "primary",
                });
                facts.extend(channel.map(|name| {
                    text_with("planning_xp_boost_announced_in", &[("channel", &name)])
                }));
            }
            Layer::Schedule => {
                let kind = match extra.words("taskType").unwrap_or_default() {
                    "SEND_MESSAGE" => text("planning_schedule_type_send_message"),
                    "CHANNEL_RESET" => text("planning_schedule_type_channel_reset"),
                    "SERVER_BACKUP" => text("planning_schedule_type_server_backup"),
                    "DATA_EXPORT" => text("planning_schedule_type_data_export"),
                    "LAUNCH_GIVEAWAY" => text("schedules_type_launch_giveaway"),
                    "CHANNEL_LOCK" => text("schedules_type_channel_lock"),
                    "CHANNEL_UNLOCK" => text("schedules_type_channel_unlock"),
                    "LAUNCH_XP_BOOST" => text("schedules_type_xp_boost"),
                    other => other.to_owned(),
                };
                badges.push(Badge {
                    label: kind,
                    tone: "neutral",
                });
                facts.extend(channel.map(|name| {
                    // The text has its own `#`.
                    let name = name.trim_start_matches('#');
                    text_with("planning_schedule_in_channel", &[("channel", name)])
                }));
            }
            Layer::TestingEnd => {
                let mut words = text("planning_testing_end_desc");
                if let Some(grade) = extra.words("targetGrade") {
                    let target = text_with("planning_testing_target", &[("grade", grade)]);
                    words = format!("{words} · {target}");
                }
                facts.push(words);
                facts.extend(
                    extra
                        .words("mentor")
                        .map(|name| text_with("planning_testing_mentor", &[("name", name)])),
                );
            }
            Layer::SanctionEnd => {
                badges.push(if extra.words("sanctionType") == Some("TEMP_BAN") {
                    Badge::of("planning_sanction_tempban", "danger")
                } else {
                    Badge::of("planning_sanction_timeout", "danger")
                });
                facts.push(text("planning_sanction_end_desc"));
            }
            _ => {}
        }
        lines.extend(facts.into_iter().map(|text| Fact { icon: "info", text }));
        let page = match layer {
            Layer::ServerEvent => "planning_extra_open_events",
            Layer::Giveaway => "planning_extra_open_giveaways",
            Layer::Tournament => "planning_extra_open_tournaments",
            Layer::Lottery => "planning_extra_open_lotteries",
            Layer::XpBoost => "planning_extra_open_xp_boosts",
            Layer::Schedule => "planning_extra_open_schedules",
            Layer::TestingEnd => "planning_extra_open_tutoring",
            _ => "planning_extra_open_sanctions",
        };
        let mut links = vec![Link {
            label: text(page),
            icon: "arrow-right",
            href: link_to(self.guild_id, &extra.href),
            is_outside: false,
        }];
        links.extend(extra.external_url.clone().map(|href| Link {
            label: text("planning_extra_discord"),
            icon: "external-link",
            href,
            is_outside: true,
        }));
        Details {
            badges,
            lines,
            description: self.described(extra.description.as_ref()),
            note: Some(text("planning_extra_readonly")),
            links,
            ..details
        }
    }
}
