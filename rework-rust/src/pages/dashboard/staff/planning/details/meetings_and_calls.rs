//! A meeting or a call opened.
use runique::prelude::*;

use super::{
    Details, Fact, Reader, Removal,
    absences_and_tasks::Step,
    badges::{Badge, meeting_status, presence_status},
};
use crate::{
    answer::{Call, Meeting},
    views::{Answer, Face},
};
use tools::{
    forms::form_choices::channel_name,
    page::page_links::link_to,
    writing::translated_texts::{text, text_with},
};

#[derive(Serialize)]
pub(super) struct Presences<'a> {
    present: usize,
    excused: usize,
    absent: usize,
    people: Vec<Coming<'a>>,
}

#[derive(Serialize)]
struct Coming<'a> {
    face: Face<'a>,
    /// To them in the list of members, for who may see it.
    href: Option<String>,
    note: &'a str,
    status: Badge,
}

impl<'a> Reader<'a> {
    pub(super) fn meeting(&self, meeting: &'a Meeting, details: Details<'a>) -> Details<'a> {
        let address = self.address;
        let to = |status: &str| address.to(&format!("/meetings/{}/status/{status}", meeting.id));
        let step = match meeting.status.as_str() {
            _ if !self.rights.moderates_meetings => None,
            "SCHEDULED" => Some(Step::of(
                "meetings_start_btn",
                "play",
                "secondary",
                to("IN_PROGRESS"),
            )),
            "IN_PROGRESS" => Some(Step::of(
                "meetings_finish_btn",
                "check",
                "secondary",
                to("COMPLETED"),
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
            answer: Answer::to(meeting, self.me, address),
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
                        note: presence.note.as_deref().unwrap_or_default(),
                        status: presence_status(&presence.status),
                    })
                    .collect(),
            }),
            description: self.described(meeting.description.as_ref()),
            steps: step.into_iter().collect(),
            reminders: Some(self.reminders(&meeting.reminders, "meetingId", &meeting.id, None)),
            renames: self
                .rights
                .manages_meetings
                .then(|| address.to(&format!("/meetings/{}/title", meeting.id))),
            edit: self
                .rights
                .manages_meetings
                .then(|| address.with(&[("edit", &meeting.id)])),
            removal: Some(Removal {
                label: text("planning_detail_delete"),
                sends: address.to(&format!("/meetings/{}/delete", meeting.id)),
                question: None,
            }),
            ..details
        }
    }

    pub(super) fn call(&self, call: &'a Call, details: Details<'a>) -> Details<'a> {
        let mode = if call.channel_mode == "CREATE_NEW" {
            text("planning_channel_temp")
        } else {
            text("planning_channel_existing")
        };
        let channel = call.discord_channel_id.as_deref();
        let place = match channel {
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
            renames: Some(self.address.to(&format!("/calls/{}/title", call.id))),
            removal: Some(self.removal("calls", &call.id)),
            ..details
        }
    }
}
