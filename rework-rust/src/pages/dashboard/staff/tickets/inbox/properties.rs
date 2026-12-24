//! The panel beside the conversation: the state of the ticket, who has it, its
//! tags and its deadlines.
use chrono_tz::Tz;
use runique::prelude::{serde_json, *};

use super::{
    DEEDS, DISCORD_IMAGES, LONG, Reader, WELLBEING_MODULE,
    bot_answers::{
        Agent, Clock, Detail, MemberCase, Profile, Row, Sla, SummaryAnswer, WellbeingStatus,
        agents_of, list_at,
    },
    member_card::{Member, member_of, month_and_year},
    opened_ticket::written_at,
    wording::{default_avatar, span},
};
use base::settings::SETTINGS;
use guild_members::member_file::member_profile;
use guild_wellbeing as wellbeing;
use pages_core::dashboard::shared::{
    answers::route_answers::{path_with, query_in, read_answer},
    page::{
        list_pins::{PinLists, Pins},
        member_visit::Visit,
    },
    writing::translated_texts::{date_and_time, text, text_with},
};

/// Who opened a ticket: their other tickets shown.
pub(super) const OTHERS: usize = 6;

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
    known_tags: Vec<String>,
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
    value: String,
    label: String,
    is_on: bool,
}

#[derive(Serialize)]
pub(super) struct Tag {
    pub(super) tag: String,
    pub(super) label: String,
}

#[derive(Serialize)]
struct Deadline {
    label: String,
    text: String,
    tone: &'static str,
}

pub(super) async fn side_of(
    visit: &Visit,
    reader: &Reader<'_>,
    zone: &Tz,
    detail: &Detail,
    row: Option<&Row>,
    known_tags: Vec<String>,
    list: &str,
) -> Side {
    let ticket = &detail.row;
    let user_id = ticket.user_id.as_str();
    let timezone = zone.name();
    let case_path = format!("/members/{user_id}");
    let summary_path = format!(
        "/members/{user_id}/summary?days=90&tz={}",
        urlencoding::encode(timezone)
    );
    // The inbox's search takes the member's id: their tickets, whatever their status.
    let others_path = format!(
        "/tickets?view=all&q={}&limit=8",
        urlencoding::encode(user_id)
    );
    let status = ticket.status.as_str();
    // The bot refuses the cell's API while its module is off.
    let may_transfer =
        matches!(status, "OPEN" | "CLAIMED" | "CLOSED") && !reader.state.is_off(WELLBEING_MODULE);
    let (agents, case, summary, others, wellbeing, pins) = tokio::join!(
        agents_of(visit),
        async {
            if reader.sees_members {
                visit.ask_bot::<MemberCase>(&case_path).await
            } else {
                None
            }
        },
        read_answer::<SummaryAnswer>(async {
            member_profile::read_summary(
                visit.engine(),
                visit.member.clone(),
                path_with("user_id", user_id)?,
                query_in(&summary_path)?,
            )
            .await
        }),
        list_at(visit, &others_path),
        async {
            if may_transfer {
                wellbeing_status(visit).await
            } else {
                None
            }
        },
        PinLists::load(visit, reader.state, "tickets"),
    );
    let is_active = matches!(status, "OPEN" | "CLAIMED");
    let profile = case.as_ref().and_then(|case| case.profile.as_ref());
    let shown_name = profile.and_then(shown_name);
    let name = shown_name.unwrap_or_else(|| ticket.username.clone());
    let since = profile
        .and_then(|profile| profile.guild_joined_at)
        .map(|at| month_and_year(&at, zone));
    let handle = match since {
        Some(since) => format!(
            "@{} · {}",
            ticket.username,
            text_with("tkt2_member_since", &[("date", &since)])
        ),
        None => format!("@{}", ticket.username),
    };
    let avatar = ticket
        .user_avatar
        .clone()
        .filter(|url| url.starts_with(DISCORD_IMAGES))
        .unwrap_or_else(|| default_avatar(user_id));

    let agents = agents.map(|agents| agents.agents).unwrap_or_default();
    let tags = &ticket.tags;
    let deadlines = deadlines_of(row.and_then(|row| row.sla.as_ref()));
    let description = ticket_description(detail);
    let transcript = ticket
        .transcript_id
        .as_ref()
        .map(|id| format!("{}/transcripts/{id}", SETTINGS.dashboard_url));
    let wellbeing = wellbeing
        .filter(|status| status.enabled && status.is_team_member)
        .map(|_| Transfer {
            closes: status != "CLOSED",
        });
    let rename = detail
        .channel_id
        .as_deref()
        .filter(|id| !id.is_empty())
        .filter(|_| detail.mode.as_deref() != Some("DM"))
        .map(|_| detail.channel_name.clone().unwrap_or_default());

    Side {
        name,
        handle,
        avatar,
        assignee: assignees(ticket, &agents),
        may_assign: is_active,
        priorities: priorities(ticket),
        tags: tags
            .iter()
            .map(|tag| Tag {
                tag: tag.clone(),
                label: text_with("th_remove_tag", &[("tag", tag)]),
            })
            .collect(),
        tags_json: serde_json::to_string(tags).unwrap_or_else(|_| "[]".into()),
        known_tags: known_tags
            .into_iter()
            .filter(|tag| !tags.contains(tag))
            .collect(),
        opened: ticket.created_at.map(|at| opened_on(at, zone)),
        deadlines,
        kind: ticket
            .ticket_type_label
            .clone()
            .filter(|label| !label.is_empty()),
        channel: detail.channel_name.clone().filter(|name| !name.is_empty()),
        mode: shown_mode(detail),
        is_long: description
            .as_ref()
            .is_some_and(|text| text.chars().count() > LONG),
        description,
        wellbeing,
        pins: pins.map(|lists| {
            let pins = format!("{}/pins", written_at(visit, &ticket.id));
            lists.pins_sent(&ticket.id, &pins, DEEDS)
        }),
        transcript,
        rename,
        member: member_of(
            visit,
            reader,
            zone,
            user_id,
            &ticket.username,
            &ticket.id,
            case,
            summary,
            others,
            list,
        ),
    }
}

/// The description typed when it was opened, which the bot keeps in the detail.
fn ticket_description(detail: &Detail) -> Option<String> {
    detail
        .description
        .clone()
        .filter(|description| !description.trim().is_empty())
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

async fn wellbeing_status(visit: &Visit) -> Option<WellbeingStatus> {
    read_answer::<WellbeingStatus>(wellbeing::status::read(
        visit.engine(),
        visit.member.clone(),
    ))
    .await
}

fn shown_name(profile: &Profile) -> Option<String> {
    [
        profile.display_name.as_deref(),
        profile.global_name.as_deref(),
    ]
    .into_iter()
    .flatten()
    .find(|name| !name.is_empty())
    .map(str::to_string)
}

/// Who may be in charge: nobody, whoever has it, the staff with their load.
fn assignees(ticket: &Row, agents: &[Agent]) -> Vec<Choice> {
    let mut assignee = vec![Choice {
        value: String::new(),
        label: text("th_nobody"),
        is_on: ticket.claimed_by_id.is_none(),
    }];
    if let Some(id) = &ticket.claimed_by_id
        && !agents.iter().any(|agent| &agent.id == id)
    {
        assignee.push(Choice {
            value: id.clone(),
            label: ticket.claimed_by_name.clone().unwrap_or_else(|| id.clone()),
            is_on: true,
        });
    }
    for agent in agents {
        let load = if agent.open_tickets > 0 {
            format!(
                " · {}",
                text_with(
                    "th_agent_load",
                    &[("count", &agent.open_tickets.to_string())]
                )
            )
        } else {
            String::new()
        };
        assignee.push(Choice {
            value: agent.id.clone(),
            label: format!("{}{load}", agent.name),
            is_on: ticket.claimed_by_id.as_deref() == Some(agent.id.as_str()),
        });
    }
    assignee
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
            value: value.to_string(),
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
