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

/// What a kind of item says of itself.
#[derive(Default)]
struct Told {
    badge: Option<Badge>,
    place: Option<String>,
    facts: Vec<String>,
}

/// The text of `name`, with how many `key` counts.
fn counted(extra: &Extra, name: &str, key: &str) -> String {
    let count = extra.count(key).unwrap_or_default().to_string();
    text_with(name, &[("count", &count)])
}

fn told_of_event(extra: &Extra, channel: Option<String>) -> Told {
    Told {
        badge: match extra.words("status").unwrap_or_default() {
            "SCHEDULED" => Some(Badge::of("planning_event_status_scheduled", "primary")),
            "ACTIVE" => Some(Badge::of("planning_event_status_active", "warning")),
            "COMPLETED" => Some(Badge::of("planning_event_status_completed", "success")),
            _ => None,
        },
        place: extra.words("location").map(str::to_owned).or(channel),
        facts: extra
            .count("interested")
            .map(|_| counted(extra, "planning_event_interested", "interested"))
            .into_iter()
            .collect(),
    }
}

fn told_of_giveaway(extra: &Extra) -> Told {
    let count = |key: &str| extra.count(key).unwrap_or_default().to_string();
    let (participants, winners) = (count("participants"), count("winnerCount"));
    Told {
        badge: Some(if extra.is("ended") {
            Badge::of("planning_giveaway_ended", "success")
        } else {
            Badge::of("planning_giveaway_ends", "primary")
        }),
        facts: vec![text_with(
            "planning_giveaway_participants",
            &[("count", &participants), ("winners", &winners)],
        )],
        ..Told::default()
    }
}

fn told_of_tournament(extra: &Extra) -> Told {
    Told {
        badge: match extra.words("status").unwrap_or_default() {
            "DRAFT" => Some(Badge::of("trn_status_draft", "neutral")),
            "REGISTRATION" => Some(Badge::of("trn_status_registration", "success")),
            "RUNNING" => Some(Badge::of("trn_status_running", "primary")),
            "FINISHED" => Some(Badge::of("trn_status_finished", "warning")),
            _ => None,
        },
        facts: vec![counted(extra, "planning_tournament_entrants", "entrants")],
        ..Told::default()
    }
}

fn told_of_lottery(extra: &Extra) -> Told {
    Told {
        badge: Some(match extra.words("status").unwrap_or_default() {
            "DRAWN" => Badge::of("lot_status_drawn", "success"),
            "DRAFT" => Badge::of("lot_status_draft", "neutral"),
            _ => Badge::of("planning_giveaway_ends", "primary"),
        }),
        facts: vec![counted(extra, "planning_lottery_tickets", "tickets")],
        ..Told::default()
    }
}

fn told_of_boost(extra: &Extra, channel: Option<String>) -> Told {
    let announced =
        channel.map(|name| text_with("planning_xp_boost_announced_in", &[("channel", &name)]));
    Told {
        badge: Some(Badge {
            label: extra.boost_title(),
            tone: "primary",
        }),
        facts: announced.into_iter().collect(),
        ..Told::default()
    }
}

fn told_of_schedule(extra: &Extra, channel: Option<String>) -> Told {
    let label = match extra.words("taskType").unwrap_or_default() {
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
    let place = channel.map(|name| {
        // The text has its own `#`.
        let name = name.trim_start_matches('#');
        text_with("planning_schedule_in_channel", &[("channel", name)])
    });
    Told {
        badge: Some(Badge {
            label,
            tone: "neutral",
        }),
        facts: place.into_iter().collect(),
        ..Told::default()
    }
}

fn told_of_testing(extra: &Extra) -> Told {
    let mut words = text("planning_testing_end_desc");
    if let Some(grade) = extra.words("targetGrade") {
        let target = text_with("planning_testing_target", &[("grade", grade)]);
        words = format!("{words} · {target}");
    }
    let mentor = extra.words("mentor");
    let mentor = mentor.map(|name| text_with("planning_testing_mentor", &[("name", name)]));
    Told {
        facts: std::iter::once(words).chain(mentor).collect(),
        ..Told::default()
    }
}

fn told_of_sanction(extra: &Extra) -> Told {
    Told {
        badge: Some(if extra.words("sanctionType") == Some("TEMP_BAN") {
            Badge::of("planning_sanction_tempban", "danger")
        } else {
            Badge::of("planning_sanction_timeout", "danger")
        }),
        facts: vec![text("planning_sanction_end_desc")],
        ..Told::default()
    }
}

/// The text of the link to the page of a kind.
fn page_label(layer: Layer) -> &'static str {
    match layer {
        Layer::ServerEvent => "planning_extra_open_events",
        Layer::Giveaway => "planning_extra_open_giveaways",
        Layer::Tournament => "planning_extra_open_tournaments",
        Layer::Lottery => "planning_extra_open_lotteries",
        Layer::XpBoost => "planning_extra_open_xp_boosts",
        Layer::Schedule => "planning_extra_open_schedules",
        Layer::TestingEnd => "planning_extra_open_tutoring",
        _ => "planning_extra_open_sanctions",
    }
}

impl<'a> Reader<'a> {
    fn reminder(&self, reminder: &'a Extra, details: Details<'a>) -> Details<'a> {
        Details {
            description: self.described(reminder.description.as_ref()),
            lines: repetition(reminder).into_iter().collect(),
            note: Some(text("planning_reminder_private")),
            removal: Some(Removal {
                label: text("planning_reminder_delete"),
                ..self.removal("reminders", &reminder.id)
            }),
            ..details
        }
    }

    pub(super) fn extra(
        &self,
        layer: Layer,
        extra: &'a Extra,
        details: Details<'a>,
    ) -> Details<'a> {
        if layer == Layer::Reminder {
            return self.reminder(extra, details);
        }
        let channel = extra
            .words("channelId")
            .map(|id| channel_name(id, self.channels));
        let told = match layer {
            Layer::ServerEvent => told_of_event(extra, channel),
            Layer::Giveaway => told_of_giveaway(extra),
            Layer::Tournament => told_of_tournament(extra),
            Layer::Lottery => told_of_lottery(extra),
            Layer::XpBoost => told_of_boost(extra, channel),
            Layer::Schedule => told_of_schedule(extra, channel),
            Layer::TestingEnd => told_of_testing(extra),
            Layer::SanctionEnd => told_of_sanction(extra),
            _ => Told::default(),
        };
        let place = told.place.map(|text| Fact {
            icon: "map-pin",
            text,
        });
        let facts = told.facts.into_iter();
        let facts = facts.map(|text| Fact { icon: "info", text });
        let page = Link {
            label: text(page_label(layer)),
            icon: "arrow-right",
            href: link_to(self.guild_id, &extra.href).into(),
            is_outside: false,
        };
        let outside = extra.external_url.as_deref().map(|href| Link {
            label: text("planning_extra_discord"),
            icon: "external-link",
            href: href.into(),
            is_outside: true,
        });
        Details {
            badges: told.badge.into_iter().collect(),
            lines: place.into_iter().chain(facts).collect(),
            description: self.described(extra.description.as_ref()),
            note: Some(text("planning_extra_readonly")),
            links: std::iter::once(page).chain(outside).collect(),
            ..details
        }
    }
}
