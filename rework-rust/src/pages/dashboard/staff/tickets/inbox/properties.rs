//! The panel beside the conversation: the state of the ticket, who has it, its
//! tags and its deadlines.
use std::{borrow::Cow, collections::BTreeSet};

use runique::{
    chrono_tz::Tz,
    prelude::{serde_json, *},
};

use super::{
    DEEDS, DISCORD_IMAGES, LONG, Reader,
    bot_answers::{Agents, Clock, Detail, Profile, Row, Sla},
    member_card::{Member, month_and_year, others_of},
    opened_ticket::written_at,
    side_answers::SideAnswers,
    wording::{default_avatar, span},
};
use base_settings::SETTINGS;
use list_pins::Pins;
use tools::writing::translated_texts::{date_and_time, text, text_with};

const PRIORITIES: [(&str, &str); 4] = [
    ("LOW", "th_priority_low"),
    ("NORMAL", "th_priority_normal"),
    ("HIGH", "th_priority_high"),
    ("URGENT", "th_priority_urgent"),
];

#[derive(Serialize)]
pub(super) struct Side {
    pub(super) name: String,
    handle: String,
    pub(super) avatar: String,
    assignee: Vec<Choice>,
    may_assign: bool,
    priorities: Vec<Choice>,
    pub(super) tags: Vec<Tag>,
    tags_json: String,
    known_tags: BTreeSet<String>,
    opened: Option<(String, String)>,
    deadlines: Vec<Deadline>,
    pub(super) kind: Option<String>,
    channel: Option<String>,
    pub(super) mode: Option<String>,
    description: Option<String>,
    is_long: bool,
    wellbeing: Option<Transfer>,
    pins: Option<Pins>,
    transcript: Option<String>,
    rename: Option<String>,
    pub(super) member: Member,
}

/// Into the confidential follow-up of the wellbeing team.
#[derive(Serialize)]
struct Transfer {
    /// The ticket still open, which then closes.
    closes: bool,
}

#[derive(Serialize)]
struct Choice {
    value: Cow<'static, str>,
    label: String,
    is_on: bool,
}

#[derive(Serialize)]
pub(super) struct Tag {
    tag: String,
    label: String,
}

#[derive(Serialize)]
struct Deadline {
    label: String,
    text: String,
    tone: &'static str,
}

impl Side {
    /// `list`: the address of the list.
    pub(super) fn of(
        reader: &Reader<'_>,
        detail: Detail,
        sla: Option<&Sla>,
        mut known_tags: BTreeSet<String>,
        list: &str,
        answers: SideAnswers,
    ) -> Self {
        let mode = shown_mode(&detail);
        let is_direct = detail.mode.as_deref() == Some("DM");
        let ticket = detail.row;
        let status = ticket.status.as_str();
        let case = answers.case.unwrap_or_default();
        let profile = case.profile.as_ref();
        let since = profile.and_then(|profile| profile.guild_joined_at);
        let handle = match since {
            Some(since) => {
                let since = month_and_year(&since, reader.zone);
                let since = text_with("tkt2_member_since", &[("date", &since)]);
                format!("@{} · {since}", ticket.username)
            }
            None => format!("@{}", ticket.username),
        };
        let description = detail.description;
        let description = description.filter(|description| !description.trim().is_empty());
        let wellbeing = answers.wellbeing;
        let transcript = ticket.transcript_id.as_ref();
        let rename = detail.channel_id.filter(|id| !id.is_empty() && !is_direct);
        let rename = rename.map(|_| detail.channel_name.clone().unwrap_or_default());
        for tag in &ticket.tags {
            known_tags.remove(tag);
        }
        Self {
            name: profile
                .and_then(shown_name)
                .unwrap_or(&ticket.username)
                .to_string(),
            handle,
            assignee: assignees(&ticket, answers.agents),
            may_assign: matches!(status, "OPEN" | "CLAIMED"),
            priorities: priorities(&ticket),
            tags_json: serde_json::to_string(&ticket.tags).unwrap_or_else(|_| "[]".into()),
            known_tags,
            opened: ticket.created_at.map(|at| opened_on(at, reader.zone)),
            deadlines: deadlines_of(sla),
            channel: detail.channel_name.filter(|name| !name.is_empty()),
            mode,
            is_long: description
                .as_ref()
                .is_some_and(|text| text.chars().count() > LONG),
            description,
            wellbeing: wellbeing
                .filter(|status| status.enabled && status.is_team_member)
                .map(|_| Transfer {
                    closes: status != "CLOSED",
                }),
            pins: answers.pins.map(|lists| {
                let pins = format!("{}/pins", written_at(reader.visit, &ticket.id));
                lists.pins_sent(&ticket.id, &pins, DEEDS)
            }),
            transcript: transcript.map(|id| format!("{}/transcripts/{id}", SETTINGS.dashboard_url)),
            rename,
            member: Member::of(
                reader,
                &ticket,
                case,
                answers.summary.map(|answer| answer.summary),
                others_of(answers.others, &ticket.id, reader.zone, list),
            ),
            avatar: ticket
                .user_avatar
                .filter(|url| url.starts_with(DISCORD_IMAGES))
                .unwrap_or_else(|| default_avatar(&ticket.user_id)),
            kind: ticket.ticket_type_label.filter(|label| !label.is_empty()),
            tags: ticket
                .tags
                .into_iter()
                .map(|tag| Tag {
                    label: text_with("th_remove_tag", &[("tag", &tag)]),
                    tag,
                })
                .collect(),
        }
    }
}

fn describe(clock: &Clock) -> (String, &'static str) {
    if clock.status == "met" {
        return (text("th_sla_met"), "ok");
    }
    if let Some(done) = clock.completed_at {
        let late = span((done - clock.due_at).num_milliseconds());
        return (text_with("th_sla_late", &[("time", &late)]), "bad");
    }
    let left = (clock.due_at - Utc::now()).num_milliseconds();
    if left < 0 {
        return (text_with("th_sla_overdue", &[("time", &span(left))]), "bad");
    }
    let tone = if clock.status == "at_risk" {
        "warn"
    } else {
        ""
    };
    (text_with("th_sla_left", &[("time", &span(left))]), tone)
}

fn shown_name(profile: &Profile) -> Option<&str> {
    [
        profile.display_name.as_deref(),
        profile.global_name.as_deref(),
    ]
    .into_iter()
    .flatten()
    .find(|name| !name.is_empty())
}

/// Who may be in charge: nobody, whoever has it, the staff with their load.
fn assignees(ticket: &Row, agents: Option<Agents>) -> Vec<Choice> {
    let agents = agents.map(|answer| answer.agents).unwrap_or_default();
    let in_charge = ticket.claimed_by_id.as_ref();
    let nobody = Choice {
        value: "".into(),
        label: text("th_nobody"),
        is_on: in_charge.is_none(),
    };
    // Whoever has it and isn't of the staff any more.
    let gone = in_charge.filter(|id| !agents.iter().any(|agent| agent.id == **id));
    let gone = gone.map(|id| Choice {
        label: ticket.claimed_by_name.as_ref().unwrap_or(id).clone(),
        value: id.clone().into(),
        is_on: true,
    });
    let agents = agents.into_iter().map(|agent| {
        let load = agent.open_tickets;
        let label = if load > 0 {
            let load = text_with("th_agent_load", &[("count", &load.to_string())]);
            format!("{} · {load}", agent.name)
        } else {
            agent.name
        };
        Choice {
            label,
            is_on: in_charge == Some(&agent.id),
            value: agent.id.into(),
        }
    });
    std::iter::once(nobody).chain(gone).chain(agents).collect()
}

fn deadlines_of(sla: Option<&Sla>) -> Vec<Deadline> {
    [
        (
            "th_sla_first",
            sla.and_then(|sla| sla.first_response.as_ref()),
        ),
        (
            "th_sla_resolution",
            sla.and_then(|sla| sla.resolution.as_ref()),
        ),
    ]
    .into_iter()
    .filter_map(|(label, clock)| {
        clock.map(|clock| {
            let (shown, tone) = describe(clock);
            Deadline {
                label: text(label),
                text: shown,
                tone,
            }
        })
    })
    .collect()
}

fn priorities(ticket: &Row) -> Vec<Choice> {
    let priority = ticket.priority.as_deref().unwrap_or("NORMAL");
    PRIORITIES
        .into_iter()
        .map(|(value, label)| Choice {
            value: value.into(),
            label: text(label),
            is_on: value == priority,
        })
        .collect()
}

/// How long ago it was opened, and when.
fn opened_on(at: DateTime<Utc>, zone: &Tz) -> (String, String) {
    (
        text_with(
            "tkt2_ago",
            &[("time", &span((Utc::now() - at).num_milliseconds()))],
        ),
        date_and_time(&at, zone),
    )
}

/// How it is answered, when it isn't in a channel.
fn shown_mode(detail: &Detail) -> Option<String> {
    detail
        .mode
        .as_deref()
        .filter(|mode| *mode != "CHANNEL")
        .map(|mode| match mode {
            "DM" => text("e1_tickets_mode_dm"),
            "THREAD" => text("e1_tickets_mode_thread"),
            other => other.to_string(),
        })
}
