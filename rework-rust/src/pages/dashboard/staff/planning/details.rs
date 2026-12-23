//! What opens from the planning: everything about one of its items, and what
//! can be done with it.
use runique::prelude::serde_json::json;
use runique::prelude::*;

use super::{
    Rights,
    answer::{Absence, Call, Extra, Meeting, Reminder, Task},
    clock::{Clock, duration, long_day},
    items::{Item, Layer, Source, coverage_threshold},
    views::{Answer, Face},
};
use crate::pages::dashboard::shared::{
    discord_text::{Piece, pieces_naming},
    form_choices::{Choice, channel_name},
    list_pins::{PinLists, Pins},
    page_links::link_to,
    translated_texts::{text, text_with},
};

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
struct Badge {
    label: String,
    tone: &'static str,
}

#[derive(Serialize)]
struct Fact {
    icon: &'static str,
    text: String,
}

#[derive(Serialize)]
struct Presences {
    present: usize,
    excused: usize,
    absent: usize,
    people: Vec<Coming>,
}

#[derive(Serialize)]
struct Coming {
    face: Face,
    /// To them in the list of members, for who may see it.
    href: Option<String>,
    note: String,
    status: Badge,
}

/// A button that moves it forward.
#[derive(Serialize)]
struct Step {
    label: String,
    icon: &'static str,
    variant: &'static str,
    writes: String,
    body: String,
}

#[derive(Serialize)]
struct Reminders {
    title: String,
    lines: Vec<ReminderLine>,
    writes: String,
    /// What the reminder is about, in JSON.
    body: String,
    /// The channel of a call, to be reminded there.
    channel: Option<String>,
}

#[derive(Serialize)]
struct ReminderLine {
    message: String,
    when: String,
    writes: String,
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
    writes: String,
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
    pub api: &'a str,
    /// The planning, to which `?edit=` is added.
    pub editing: &'a dyn Fn(&str) -> String,
}

impl Badge {
    fn of(name: &str, tone: &'static str) -> Self {
        Self {
            label: text(name),
            tone,
        }
    }
}

pub fn priority(value: &str) -> (&'static str, &'static str) {
    match value {
        "HIGH" => ("planning_priority_high", "danger"),
        "LOW" => ("planning_priority_low", "neutral"),
        _ => ("planning_priority_medium", "warning"),
    }
}

fn meeting_status(status: &str) -> Badge {
    match status {
        "SCHEDULED" => Badge::of("meetings_status_scheduled", "primary"),
        "IN_PROGRESS" => Badge::of("meetings_status_in_progress", "warning"),
        "COMPLETED" => Badge::of("meetings_status_completed", "success"),
        _ => Badge::of("meetings_status_cancelled", "danger"),
    }
}

fn presence_status(status: &str) -> Badge {
    match status {
        "PRESENT" => Badge::of("meetings_presence_present", "success"),
        "EXCUSED" => Badge::of("meetings_presence_excused", "warning"),
        "ABSENT_CHECKED" => Badge::of("planning_presence_excused_checked", "warning"),
        _ => Badge::of("meetings_presence_absent", "danger"),
    }
}

impl Step {
    fn status(
        label: &str,
        icon: &'static str,
        variant: &'static str,
        writes: String,
        to: &str,
    ) -> Self {
        Self {
            label: text(label),
            icon,
            variant,
            writes,
            body: json!({ "status": to }).to_string(),
        }
    }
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

    fn meeting(&self, meeting: &Meeting, details: Details) -> Details {
        let api = self.api;
        let writes = format!("PATCH {api}/meetings/{}", meeting.id);
        let step = match meeting.status.as_str() {
            _ if !self.rights.moderates_meetings => None,
            "SCHEDULED" => Some(Step::status(
                "meetings_start_btn",
                "play",
                "secondary",
                writes,
                "IN_PROGRESS",
            )),
            "IN_PROGRESS" => Some(Step::status(
                "meetings_finish_btn",
                "check",
                "secondary",
                writes,
                "COMPLETED",
            )),
            _ => None,
        };
        let count = |statuses: &[&str]| {
            meeting
                .presences
                .iter()
                .filter(|presence| statuses.contains(&presence.status.as_str()))
                .count()
        };
        let mine = self.me.and_then(|me| {
            let given = meeting
                .presences
                .iter()
                .find(|presence| presence.staff_user_id == me)?;
            Some(presence_status(&given.status).label)
        });
        Details {
            badges: vec![meeting_status(&meeting.status)],
            answer: Answer::to(meeting, self.me, api),
            answer_text: match &mine {
                Some(status) => text_with("planning_rsvp_current", &[("status", status)]),
                None => text("planning_rsvp_question"),
            },
            presences: (!meeting.presences.is_empty()).then(|| Presences {
                present: count(&["PRESENT"]),
                excused: count(&["EXCUSED", "ABSENT_CHECKED"]),
                absent: count(&["ABSENT"]),
                people: meeting
                    .presences
                    .iter()
                    .map(|presence| Coming {
                        face: Face::of(presence.staff_member.as_ref()),
                        href: presence
                            .staff_member
                            .as_ref()
                            .filter(|_| self.sees_members)
                            .map(|person| {
                                link_to(self.guild_id, &format!("/members?q={}", person.user_id))
                            }),
                        note: presence.note.clone().unwrap_or_default(),
                        status: presence_status(&presence.status),
                    })
                    .collect(),
            }),
            description: self.described(meeting.description.as_ref()),
            steps: step.into_iter().collect(),
            reminders: Some(self.reminders(&meeting.reminders, "meetingId", &meeting.id, None)),
            edit: self
                .rights
                .manages_meetings
                .then(|| (self.editing)(&meeting.id)),
            removal: Some(Removal {
                label: text("planning_detail_delete"),
                writes: format!("DELETE {api}/meetings/{}", meeting.id),
                question: None,
            }),
            ..details
        }
    }

    fn call(&self, call: &Call, details: Details) -> Details {
        let mode = if call.channel_mode == "CREATE_NEW" {
            text("planning_channel_temp")
        } else {
            text("planning_channel_existing")
        };
        let channel = call.discord_channel_id.clone();
        let place = match channel.as_deref() {
            Some(id) => format!("{mode} · {}", channel_name(id, self.channels)),
            None => mode,
        };
        Details {
            lines: vec![Fact {
                icon: "headphones",
                text: place,
            }],
            guests: call
                .invitees
                .iter()
                .map(|guest| Face::of(guest.staff_member.as_ref()))
                .collect(),
            description: self.described(call.description.as_ref()),
            reminders: Some(self.reminders(&call.reminders, "callId", &call.id, channel)),
            removal: Some(self.removal("calls", &call.id)),
            ..details
        }
    }

    fn absence(&self, absence: &Absence, details: Details) -> Details {
        let status = match absence.status.as_str() {
            "PENDING" => Badge::of("planning_absence_pending", "warning"),
            "ACKNOWLEDGED" => Badge::of("planning_absence_acknowledged", "primary"),
            "REJECTED" => Badge::of("planning_absence_rejected", "danger"),
            _ => Badge::of("planning_absence_approved", "success"),
        };
        let kind = absence.kind.as_deref().filter(|kind| !kind.is_empty());
        let kind = Badge {
            label: match kind {
                Some("Vacances") => text("planning_absence_type_holidays"),
                Some("Maladie") => text("planning_absence_type_sick"),
                Some("Examens") => text("planning_absence_type_exams"),
                None | Some("Autre") => text("planning_absence_type_default"),
                Some(own) => own.to_owned(),
            },
            tone: "neutral",
        };
        let writes = format!("PATCH {}/absences/{}", self.api, absence.id);
        Details {
            title: absence.reason.clone(),
            badges: vec![kind, status],
            person: Some(Face::of(absence.staff_member.as_ref())),
            steps: if self.rights.decides(absence) {
                vec![
                    Step::status(
                        "planning_absence_approve",
                        "check",
                        "primary",
                        writes.clone(),
                        "APPROVED",
                    ),
                    Step::status("planning_absence_reject", "x", "danger", writes, "REJECTED"),
                ]
            } else {
                Vec::new()
            },
            removal: Some(self.removal("absences", &absence.id)),
            ..details
        }
    }

    fn task(&self, task: &Task, details: Details) -> Details {
        let writes = format!("PATCH {}/tasks/{}", self.api, task.id);
        let (priority, tone) = priority(&task.priority);
        let (status, status_tone) = match task.status.as_str() {
            "COMPLETED" => ("planning_task_status_completed", "success"),
            "IN_PROGRESS" => ("planning_task_status_in_progress", "primary"),
            _ => ("planning_task_status_pending", "primary"),
        };
        let mut steps = vec![if task.status == "COMPLETED" {
            Step::status(
                "planning_task_mark_todo",
                "rotate-ccw",
                "secondary",
                writes.clone(),
                "PENDING",
            )
        } else {
            Step::status(
                "planning_task_mark_done",
                "check",
                "secondary",
                writes.clone(),
                "COMPLETED",
            )
        }];
        let may_move = self.rights.settings || self.me == Some(task.assignee_id.as_str());
        if task.due_date.is_some() && may_move {
            steps.push(Step {
                label: text("pln_m_back_to_todo"),
                icon: "inbox",
                variant: "ghost",
                writes: writes.clone(),
                body: json!({ "dueDate": null }).to_string(),
            });
        }
        Details {
            badges: vec![Badge::of(priority, tone), Badge::of(status, status_tone)],
            person: task
                .assignee
                .as_ref()
                .map(|assignee| Face::of(Some(assignee))),
            description: self.described(task.description.as_ref()),
            steps,
            places: (task.due_date.is_none() && may_move).then_some(writes),
            reminders: Some(self.reminders(&task.reminders, "taskId", &task.id, None)),
            pins: self.lists.map(|lists| lists.pins_of(&task.id)),
            removal: Some(self.removal("tasks", &task.id)),
            ..details
        }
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
            writes: format!("DELETE {}/{kind}/{id}", self.api),
            question: Some(text("planning_confirm_delete_item")),
        }
    }

    fn reminders(
        &self,
        reminders: &[Reminder],
        about: &str,
        id: &str,
        channel: Option<String>,
    ) -> Reminders {
        let mut sorted: Vec<_> = reminders.iter().collect();
        sorted.sort_by_key(|reminder| reminder.target_time);
        Reminders {
            title: text_with(
                "planning_reminders_title",
                &[("count", &reminders.len().to_string())],
            ),
            lines: sorted
                .into_iter()
                .map(|reminder| {
                    let clock = &self.clock;
                    let date = format!(
                        "{} {}",
                        long_day(clock.date(&reminder.target_time)),
                        clock.time(&reminder.target_time)
                    );
                    let sent = text(if reminder.fired {
                        "planning_reminder_sent"
                    } else {
                        "planning_reminder_scheduled"
                    });
                    let at = text_with("planning_reminder_at", &[("date", &date)]);
                    ReminderLine {
                        message: reminder.message.clone(),
                        when: format!("{at} {sent}"),
                        writes: format!("DELETE {}/reminders/{}", self.api, reminder.id),
                    }
                })
                .collect(),
            writes: format!("POST {}/reminders", self.api),
            body: json!({ about: id }).to_string(),
            channel,
        }
    }
}
