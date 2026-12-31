//! The first section of a case: the dates, the note and the latest sanctions.
// Bot: memberCaseService.ts, `buildSummaryContainer`.
use runique::chrono::{NaiveDateTime, TimeDelta};

use base_discord::{
    requests::messages::components::{Accessory, Button, Component, Style, Text},
    rights::permissions::{
        ADMINISTRATOR, BAN_MEMBERS, KICK_MEMBERS, MANAGE_CHANNELS, MANAGE_GUILD, MANAGE_MESSAGES,
        MANAGE_ROLES, MODERATE_MEMBERS,
    },
};
use base_writing::sent_values::{date_in, shortened};
use guild_moderation::applied_sanctions::duration;

use super::{
    Section, account, elsewhere,
    frame::{BANNED, foot, head, identifier},
    kinds,
    read::Case,
};
use crate::ink::{day, relative};

const PRESENT: u32 = 0x2a_9d8f;
const GONE: u32 = 0x58_65f2;

const SHOWN: usize = 3;
const LONGEST_REASON: usize = 60;

const OF_MODERATORS: [u128; 7] = [
    MANAGE_GUILD,
    BAN_MEMBERS,
    KICK_MEMBERS,
    MODERATE_MEMBERS,
    MANAGE_ROLES,
    MANAGE_CHANNELS,
    MANAGE_MESSAGES,
];

pub fn drawn(case: &Case) -> Component {
    let color = if case.is_banned {
        BANNED
    } else if case.member.is_some() {
        PRESENT
    } else {
        GONE
    };
    let mut parts = head(case, Section::Summary, true);
    parts.extend([
        Component::text(dates(case)),
        Component::separator(true),
        Component::text(messages_and_voice(case)),
        Component::separator(true),
        note(case),
        Component::separator(true),
        Component::text(latest(case)),
    ]);
    if !case.linked.is_empty() {
        parts.push(Component::separator(true));
        parts.extend(linked(case));
    }
    parts.push(Component::separator(true));
    parts.push(identifier(case));
    parts.extend(foot(case, Section::Summary));
    Component::container(Some(color), parts)
}

fn dates(case: &Case) -> String {
    let ink = &case.ink;
    let line = |emoji: &str, text: &str, date: Option<NaiveDateTime>| {
        let date = date.map_or_else(|| ink.say("y4_memberCase_unknown_f", &[]), day);
        format!("{} {}", ink.icon(emoji), ink.say(text, &[("date", &date)]))
    };
    let mut lines = vec![
        line("calendar", "y4_memberCase_created_at", case.created_at()),
        line("clock", "y4_memberCase_member_since", case.joined_at()),
    ];
    if case.member.is_none() && !case.is_banned {
        let left = case.profile.as_ref();
        let left = left.and_then(|profile| profile.guild_left_at);
        lines.push(line("arrow", "y4_memberCase_last_left", left));
    }
    let boosts = case.member.as_ref();
    let boosts = boosts.and_then(|member| date_in(member.premium_since.as_deref()?));
    if boosts.is_some() {
        lines.push(line("star", "y4_memberCase_boost_since", boosts));
    }
    lines.push(format!("{} {}", ink.icon("shield"), permissions(case)));
    let flags = account::flags(case);
    let flags = ink.say("y4_memberCase_flags_line", &[("flags", &flags)]);
    lines.push(format!("{} {flags}", ink.icon("dot")));
    lines.join("\n")
}

fn permissions(case: &Case) -> String {
    let member = case.member.as_ref();
    let label = match (&*case.server, member) {
        (Some(server), Some(member)) => {
            let grants = |needed: u128| server.grants(member, needed);
            if grants(ADMINISTRATOR) {
                "y4_memberCase_perm_admin"
            } else if OF_MODERATORS.into_iter().any(grants) {
                "y4_memberCase_perm_mod"
            } else {
                "y4_memberCase_perm_member"
            }
        }
        _ => "y4_memberCase_perm_unknown",
    };
    let roles = member.map_or(0, |member| member.role_ids().count());
    let text = if roles > 1 {
        "y4_memberCase_perms_many"
    } else {
        "y4_memberCase_perms_one"
    };
    let (label, roles) = (case.ink.say(label, &[]), roles.to_string());
    let values = [("label", label.as_str()), ("count", &roles)];
    case.ink.say(text, &values)
}

fn messages_and_voice(case: &Case) -> String {
    let (ink, profile) = (&case.ink, case.profile.as_ref());
    let none = || ink.say("y4_memberCase_none", &[]);
    let count = profile.map_or(0, |profile| profile.message_count);
    let last = profile.and_then(|profile| profile.last_message_at);
    let last = last.map_or_else(none, relative);
    let count = count.to_string();
    let values = [("count", count.as_str()), ("last", &last)];
    let messages = ink.say("y4_memberCase_msg_line", &values);

    let last = profile.and_then(|profile| profile.voice_last_channel_id.as_ref());
    let last = last.map_or_else(none, |channel| format!("<#{channel}>"));
    let time = voice_time(case);
    let values = [("time", time.as_str()), ("last", &last)];
    let voice = ink.say("y4_memberCase_voice_line", &values);
    let (written, spoken) = (ink.icon("messages"), ink.icon("voice"));
    format!("{written} {messages}\n{spoken} {voice}")
}

pub fn voice_time(case: &Case) -> String {
    let seconds = case.profile.as_ref();
    let seconds = seconds.map_or(0, |profile| profile.voice_time_seconds);
    duration::in_full(TimeDelta::seconds(i64::from(seconds)), case.ink.lang)
}

fn note(case: &Case) -> Component {
    let ink = &case.ink;
    let note = match case.note() {
        Some(note) => quoted(note),
        None => ink.say("y4_memberCase_note_none", &[]),
    };
    let text = ink.say("y4_memberCase_note_block", &[("note", &note)]);
    let edit = ink.say("y4_memberCase_note_edit", &[]);
    let id = format!("case:note:{}", case.user_id);
    let edit = Button::new(Style::Primary, id, edit).with_emoji("📝");
    Component::section(vec![Text::new(text)], Accessory::Button(edit))
}

pub fn quoted(text: &str) -> String {
    format!("> {}", text.replace('\n', "\n> "))
}

fn latest(case: &Case) -> String {
    let ink = &case.ink;
    let shown = case.sanctions.iter().take(SHOWN).map(|given| {
        let sanction = &given.sanction;
        let kind = sanction.kind.db_value();
        format!(
            "{} **{kind}** · {} · {}",
            ink.icon(kinds::emoji(kind)),
            shortened(&sanction.reason, LONGEST_REASON),
            relative(sanction.created_at),
        )
    });
    let shown: Vec<String> = shown.collect();
    let list = if shown.is_empty() {
        ink.say("y4_memberCase_no_sanctions", &[])
    } else {
        shown.join("\n")
    };
    let (count, total) = (shown.len().to_string(), case.total.to_string());
    let (emoji, elsewhere) = (ink.icon("moderation"), elsewhere::line(case));
    let values = [
        ("emoji", emoji.as_str()),
        ("shown", &count),
        ("total", &total),
        ("list", &list),
        ("cross", &elsewhere),
    ];
    ink.say("y4_memberCase_recent_title", &values)
}

/// The other accounts of the member, and the way to the case of the first ones.
fn linked(case: &Case) -> [Component; 2] {
    let ink = &case.ink;
    let shown = &case.linked[..case.linked.len().min(SHOWN)];
    let mentions: Vec<String> = shown.iter().map(|id| format!("<@{id}>")).collect();
    let more = match case.linked.len() - shown.len() {
        0 => String::new(),
        left => ink.say("y4_memberCase_linked_more", &[("count", &left.to_string())]),
    };
    let (emoji, count) = (ink.icon("link"), case.linked.len().to_string());
    let mentions = mentions.join(" · ");
    let values = [
        ("emoji", emoji.as_str()),
        ("count", &count),
        ("list", &mentions),
        ("more", &more),
    ];
    let text = ink.say("y4_memberCase_linked_title", &values);
    let buttons = shown.iter().enumerate().map(|(place, id)| {
        let number = (place + 1).to_string();
        let label = ink.say("y4_memberCase_linked_btn", &[("n", &number)]);
        Button::new(Style::Secondary, format!("case:open:{id}"), label).with_emoji(&emoji)
    });
    [Component::text(text), Component::buttons(buttons.collect())]
}
