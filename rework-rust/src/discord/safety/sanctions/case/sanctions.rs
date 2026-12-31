//! The sanctions of a case, four at a time, each to be revoked while it runs.
// Bot: memberCaseService.ts, `buildSanctionsContainer`.
use base_discord::requests::messages::components::{Accessory, Button, Component, Style, Text};
use entities_sanctions::sanction::{SanctionStatus, SanctionType};

use super::{
    Section, elsewhere,
    frame::{foot, head},
    groups::Given,
    kinds,
    read::Case,
};
use crate::ink::{Ink, relative};
use base_writing::sent_values::shortened;

const COLOR: u32 = 0xef_476f;
const LONGEST_REASON: usize = 140;

pub fn drawn(case: &Case) -> Component {
    let ink = &case.ink;
    let mut parts = head(case, Section::Sanctions, false);
    if case.sanctions.is_empty() {
        let check = ink.icon("success");
        let none = ink.say("y4_memberCase_none_on_page", &[("emoji", &check)]);
        parts.push(Component::text(none));
    }
    for (place, given) in case.sanctions.iter().enumerate() {
        if place > 0 {
            parts.push(Component::separator(true));
        }
        parts.push(card(case, given));
    }
    parts.push(Component::separator(true));
    parts.push(Component::text(totals(case)));
    if let Some(elsewhere) = elsewhere::block(case) {
        parts.push(Component::separator(true));
        parts.push(Component::text(elsewhere));
    }
    parts.push(Component::separator(false));
    let (page, pages) = ((case.page + 1).to_string(), case.pages.to_string());
    let page = ink.say("y4_memberCase_page", &[("page", &page), ("pages", &pages)]);
    parts.push(Component::text(page));
    parts.extend(foot(case, Section::Sanctions));
    Component::container(Some(COLOR), parts)
}

fn card(case: &Case, given: &Given) -> Component {
    let (ink, sanction) = (&case.ink, &given.sanction);
    let kind = sanction.kind.db_value();
    let head = format!(
        "{} **{kind}**{} · {} · {}",
        ink.icon(kinds::emoji(kind)),
        elsewhere::lasting(ink, sanction.duration_seconds),
        status(ink, &sanction.status),
        relative(sanction.created_at),
    );
    let reason = shortened(&sanction.reason, LONGEST_REASON);
    let moderator = sanction.moderator_tag.clone();
    let moderator = moderator.unwrap_or_else(|| format!("<@{}>", sanction.moderator_user_id));
    let by = ink.say("y4_memberCase_by", &[("moderator", &moderator)]);
    let text = format!("{head}\n> {reason}\n{by}{}", group(ink, given));

    let runs = matches!(sanction.status, SanctionStatus::Active);
    if !runs || matches!(sanction.kind, SanctionType::Kick) {
        return Component::text(text);
    }
    let id = format!("case:revoke:{}:{}:{}", case.user_id, sanction.id, case.page);
    let revoke = Button::new(Style::Danger, id, ink.say("y4_memberCase_revoke", &[]))
        .with_emoji(&ink.icon("unlock"));
    Component::section(vec![Text::new(text)], Accessory::Button(revoke))
}

fn status(ink: &Ink, status: &SanctionStatus) -> String {
    let (text, emoji) = match status {
        SanctionStatus::Active => ("y4_memberCase_st_active", "dnd"),
        SanctionStatus::Resolved => ("y4_memberCase_st_resolved", "offline"),
        SanctionStatus::Failed => ("y4_memberCase_st_failed", "error"),
    };
    ink.say(text, &[("emoji", &ink.icon(emoji))])
}

/// One line for all the accounts it was given to, which are freed together.
fn group(ink: &Ink, given: &Given) -> String {
    if given.sanction.group_id.is_none() {
        return String::new();
    }
    if given.others == 0 {
        return ink.say("y4_memberCase_group", &[]);
    }
    let others = given.others.to_string();
    ink.say("y4_memberCase_group_linked", &[("count", &others)])
}

fn totals(case: &Case) -> String {
    let icon = |name: &str| case.ink.icon(name);
    let count = |kind: &str| kinds::count_of(&case.by_kind, kind);
    let bans = count("BAN") + count("TEMP_BAN") + count("SOFTBAN");
    format!(
        "**Total {}** · {} {} · {} {} · {} {} · {} {bans}",
        case.total,
        icon("warning"),
        count("WARN"),
        icon("mute"),
        count("TIMEOUT"),
        icon("kick"),
        count("KICK"),
        icon("ban"),
    )
}
