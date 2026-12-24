//! What opens from the planning: everything about one of its items, and what
//! can be done with it.
mod absences_and_tasks;
mod badges;
mod meetings_and_calls;
mod reminders;

use runique::prelude::*;

use super::{
    Rights,
    address::Address,
    answer::{Extra, Task},
    clock::{Clock, duration, long_day},
    items::{Item, Layer, Source, coverage_threshold},
    views::{Answer, Face},
};
use absences_and_tasks::Step;
use badges::Badge;
use meetings_and_calls::Presences;
use pages_core::dashboard::shared::{
    discord::discord_text::{Piece, pieces_naming},
    forms::form_choices::{Choice, channel_name},
    page::{
        list_pins::{PinLists, Pins},
        page_links::link_to,
    },
    writing::translated_texts::{text, text_with},
};
use reminders::Reminders;

pub use badges::priority;

/// The form of the buttons that act at once: `_planning_content.html`.
pub const DEEDS: &str = "plan-deeds";

#[derive(Default, Serialize)]
pub struct Details {
    title: String,
    kind: String,
    layer: &'static str,
    icon: &'static str,
    when: String,
    badges: Vec<Badge>,
    lines: Vec<Fact>,
    /// Whose absence or task it is.
    person: Option<Face>,
    guests: Vec<Face>,
    names: Vec<String>,
    description: Vec<Piece>,
    answer: Option<Answer>,
    answer_text: String,
    presences: Option<Presences>,
    steps: Vec<Step>,
    /// A task with no day: the address its day is written to.
    places: Option<String>,
    reminders: Option<Reminders>,
    note: Option<String>,
    links: Vec<Link>,
    /// The doing lists a task is pinned in.
    pins: Option<Pins>,
    /// Everything about it, for its bubble; `None` when the bubble says it all.
    pub sheet: Option<String>,
    edit: Option<String>,
    removal: Option<Removal>,
}

#[derive(Serialize)]
struct Fact {
    icon: &'static str,
    text: String,
}

#[derive(Serialize)]
struct Link {
    label: String,
    icon: &'static str,
    href: String,
    is_outside: bool,
}

#[derive(Serialize)]
struct Removal {
    label: String,
    sends: String,
    /// `None` for a meeting: its own dialog asks what goes with it.
    question: Option<String>,
}

/// What the details are read with.
pub struct Reader<'a> {
    pub clock: Clock,
    pub rights: &'a Rights,
    pub me: Option<&'a str>,
    pub staff_count: usize,
    pub channels: &'a [Choice],
    pub sees_members: bool,
    /// `None` when the member can't see the doing lists.
    pub lists: Option<&'a PinLists>,
    pub guild_id: &'a str,
    pub address: &'a Address,
}

impl Reader<'_> {
    pub fn read(&self, item: &Item) -> Details {
        let about = item.layer.about();
        let details = Details {
            title: if item.title.is_empty() {
                text(about.label)
            } else {
                item.title.clone()
            },
            kind: text(about.label),
            layer: about.key,
            icon: about.icon,
            when: self.when(item),
            ..Details::default()
        };
        match &item.source {
            Source::Meeting(meeting) => self.meeting(meeting, details),
            Source::Call(call) => self.call(call, details),
            Source::Absence(absence) => self.absence(absence, details),
            Source::Task(task) => self.task(task, details),
            Source::Voice(session) => Details {
                person: Some(Face::of(session.staff_member.as_ref())),
                badges: session
                    .left_at
                    .is_none()
                    .then(|| Badge::of("planning_voice_live", "success"))
                    .into_iter()
                    .collect(),
                ..details
            },
            Source::Coverage(names) => {
                let count = coverage_threshold(self.staff_count).to_string();
                Details {
                    note: Some(text_with("planning_coverage_desc", &[("count", &count)])),
                    names: names.clone(),
                    ..details
                }
            }
            Source::Extra(extra) => self.extra(item.layer, extra, details),
        }
    }

    /// `Lundi 21 décembre · 18:00 – 19:00 · 1 h`
    fn when(&self, item: &Item) -> String {
        let clock = &self.clock;
        if let Source::Task(Task { due_date: None, .. }) = item.source {
            return text("pln_c_todo_title");
        }
        let (first, last) = (clock.date(&item.start), clock.date(&item.end));
        let day = long_day(first);
        if item.layer == Layer::Coverage {
            return day;
        }
        let start = clock.time(&item.start);
        if item.layer.is_instant() {
            return format!("{day} · {start}");
        }
        let end = clock.time(&item.end);
        if first != last {
            return format!("{day} {start} – {} {end}", long_day(last));
        }
        let length = duration(&item.start, &item.end);
        let length = if length.is_empty() {
            length
        } else {
            format!(" · {length}")
        };
        format!("{day} · {start} – {end}{length}")
    }

    fn described(&self, description: Option<&String>) -> Vec<Piece> {
        let names: HashMap<String, String> = self
            .channels
            .iter()
            .map(|channel| (channel.id.clone(), channel.name.clone()))
            .collect();
        description
            .filter(|words| !words.trim().is_empty())
            .map_or_else(Vec::new, |words| pieces_naming(words, &names))
    }

    fn extra(&self, layer: Layer, extra: &Extra, details: Details) -> Details {
        if layer == Layer::Reminder {
            return Details {
                description: self.described(extra.description.as_ref()),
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
            Layer::Schedule => {
                let kind = match extra.words("taskType").unwrap_or_default() {
                    "SEND_MESSAGE" => text("planning_schedule_type_send_message"),
                    "CHANNEL_RESET" => text("planning_schedule_type_channel_reset"),
                    "SERVER_BACKUP" => text("planning_schedule_type_server_backup"),
                    "DATA_EXPORT" => text("planning_schedule_type_data_export"),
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

    fn removal(&self, kind: &str, id: &str) -> Removal {
        Removal {
            label: text("planning_detail_delete"),
            sends: self.address.to(&format!("/{kind}/{id}/delete")),
            question: Some(text("planning_confirm_delete_item")),
        }
    }
}
