//! The roles a member gets or loses, and their exclusions for a time.
use runique::{prelude::*, translation::Lang};
use twilight_model::{
    guild::audit_log::AuditLogEventType::{MemberRoleUpdate, MemberUpdate},
    util::Timestamp,
};

use super::{
    Member, Told, pronouns,
    states::{MemberState, missing_from},
    text, undone,
};
use crate::{
    audit_feed::who_did,
    changes_kept,
    messages::{case_button, lang_of},
};
use discord_shared::language::said_with;
use guild_staff::organisation::grades_from_discord;

const ROLES_COLOUR: u32 = 0x6d_597a;
const SILENCED_COLOUR: u32 = 0xe9_c46a;
const FREED_COLOUR: u32 = 0x2a_9d8f;
const MOST_ROLES: usize = 15;

impl Member {
    fn named(&self) -> String {
        format!("{} (<@{}>)", self.tag, self.id)
    }
}

/// `before` is `None` for a member never heard of.
pub(super) async fn follow(
    db: &ADb,
    guild: u64,
    member: &Member,
    before: Option<MemberState>,
    after: MemberState,
) {
    let before = match before {
        Some(before) => before,
        None => match undone::member(guild, member.id, &after).await {
            Some(before) => before,
            None => return,
        },
    };
    let before = before.without_ended_silence();
    let after = after.without_ended_silence();
    if before == after {
        return;
    }
    tokio::join!(
        tell_silence(db, guild, member, &before, &after),
        changes_kept::members::keep(db, guild, (member.id, &member.tag), &before, &after),
        follow_roles(db, guild, member, &before, &after),
    );
}

async fn follow_roles(
    db: &ADb,
    guild: u64,
    member: &Member,
    before: &MemberState,
    after: &MemberState,
) {
    if before.roles == after.roles {
        return;
    }
    let (guild_id, user_id) = (guild.to_string(), member.id.to_string());
    let held = after.roles.iter().map(ToString::to_string).collect();
    let ((), noted, graded) = tokio::join!(
        tell_roles(db, guild, member, &before.roles, &after.roles),
        pronouns::note(db, guild, member.id, &before.roles, &after.roles),
        grades_from_discord::follow_one(db, &guild_id, &user_id, held),
    );
    if let Err(error) = noted {
        tracing::warn!(%error, guild, member = member.id, "pronoms du membre non enregistrés");
    }
    if let Err(error) = graded {
        tracing::warn!(%error, guild, member = member.id, "grades du membre non relus");
    }
}

async fn tell_roles(db: &ADb, guild: u64, member: &Member, before: &[u64], after: &[u64]) {
    let lang = lang_of(db, guild).await;
    let added = mentions(lang, &missing_from(before, after));
    let removed = mentions(lang, &missing_from(after, before));
    let values = [("added", added.as_str()), ("removed", removed.as_str())];
    let changes = said_with(lang, "y5_advancedLogs_role_changes", &values);
    let told = Told {
        kind: "member_roles_update",
        title: text(lang, "member_roles_title"),
        color: ROLES_COLOUR,
        fields: vec![
            (text(lang, "member"), member.named(), false),
            (text(lang, "changes"), changes, false),
        ],
        // Their reason says where it comes from: a menu of roles, a sanction.
        by: who_did(guild, &[MemberRoleUpdate], member.id).await,
        button: Some(case_button(member.id, lang).await),
    };
    told.send(db, guild, lang).await;
}

fn mentions(lang: Lang, roles: &[u64]) -> String {
    if roles.is_empty() {
        return text(lang, "none_m");
    }
    let shown = roles.iter().take(MOST_ROLES).map(|id| format!("<@&{id}>"));
    let shown = shown.collect::<Vec<_>>().join(", ");
    let hidden = roles.len().saturating_sub(MOST_ROLES);
    let name = match hidden {
        0 => return shown,
        1 => "y5_advancedLogs_more_one",
        _ => "y5_advancedLogs_more_many",
    };
    let hidden = hidden.to_string();
    said_with(lang, name, &[("shown", &shown), ("count", &hidden)])
}

async fn tell_silence(
    db: &ADb,
    guild: u64,
    member: &Member,
    before: &MemberState,
    after: &MemberState,
) {
    let (old, new) = (before.silenced_until, after.silenced_until);
    if old == new {
        return;
    }
    let lang = lang_of(db, guild).await;
    let (title, color) = match (old, new) {
        (_, None) => ("timeout_removed", FREED_COLOUR),
        (None, Some(_)) => ("timeout_applied", SILENCED_COLOUR),
        (Some(_), Some(_)) => ("timeout_changed", SILENCED_COLOUR),
    };
    let told = Told {
        kind: "member_timeout",
        title: text(lang, title),
        color,
        fields: vec![
            (text(lang, "member"), member.named(), false),
            (text(lang, "old_deadline"), deadline(lang, old), true),
            (text(lang, "new_deadline"), deadline(lang, new), true),
        ],
        by: who_did(guild, &[MemberUpdate], member.id).await,
        button: Some(case_button(member.id, lang).await),
    };
    told.send(db, guild, lang).await;
}

pub fn deadline(lang: Lang, until: Option<Timestamp>) -> String {
    match until {
        Some(until) => {
            let until = until.as_secs();
            format!("<t:{until}:F> (<t:{until}:R>)")
        }
        None => text(lang, "no_duration"),
    }
}
