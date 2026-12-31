//! A role made, changed or deleted.
use runique::{prelude::*, translation::Lang};
use twilight_model::guild::audit_log::AuditLogEventType::{RoleCreate, RoleDelete, RoleUpdate};

use super::{
    CHANGED, GONE, LONGEST_VALUE, MADE, Told, card_button, states::RoleState, text, undone,
    yes_or_no,
};
use crate::{audit_feed::who_did, changes_kept, messages::lang_of};
use base_discord::rights::permissions;
use discord_shared::language::said_with;
use guild_discord_logs::publishing::cut;

const KIND: &str = "role_lifecycle";
const MOST_PERMISSIONS: usize = 12;

pub(super) async fn tell_made(db: &ADb, guild: u64, id: u64, role: &RoleState) {
    let lang = lang_of(db, guild).await;
    let told = Told {
        kind: KIND,
        title: text(lang, "role_created"),
        color: MADE,
        fields: fields(lang, id, role, colour_line(lang, role)),
        by: who_did(guild, &[RoleCreate], id).await,
        button: Some(card_button("role", id, "Rôle")),
    };
    told.send(db, guild, lang).await;
}

/// `role` is `None` for one never heard of.
pub(super) async fn tell_gone(db: &ADb, guild: u64, id: u64, role: Option<RoleState>) {
    let role = match role {
        Some(role) => role,
        None => match undone::gone_role(guild, id).await {
            Some(role) => role,
            None => return,
        },
    };
    let lang = lang_of(db, guild).await;
    let told = Told {
        kind: KIND,
        title: text(lang, "role_deleted"),
        color: GONE,
        fields: fields(lang, id, &role, colour_line(lang, &role)),
        by: who_did(guild, &[RoleDelete], id).await,
        button: None,
    };
    told.send(db, guild, lang).await;
}

/// `before` is `None` for a role never heard of.
pub(super) async fn follow(
    db: &ADb,
    guild: u64,
    id: u64,
    before: Option<RoleState>,
    after: RoleState,
) {
    let before = match before {
        Some(before) => before,
        None => match undone::role(guild, id, &after).await {
            Some(before) => before,
            None => return,
        },
    };
    tokio::join!(
        tell_changed(db, guild, id, &before, &after),
        changes_kept::roles::keep(db, guild, id, &before, &after),
    );
}

async fn tell_changed(db: &ADb, guild: u64, id: u64, before: &RoleState, after: &RoleState) {
    // Its place alone isn't told.
    let is_same = before.name == after.name
        && before.color == after.color
        && before.is_hoisted == after.is_hoisted
        && before.is_mentionable == after.is_mentionable
        && before.permissions == after.permissions;
    if is_same {
        return;
    }
    let lang = lang_of(db, guild).await;
    let told = Told {
        kind: KIND,
        title: text(lang, "role_updated"),
        color: CHANGED,
        fields: fields(lang, id, after, differences(lang, before, after)),
        by: who_did(guild, &[RoleUpdate], id).await,
        button: Some(card_button("role", id, "Rôle")),
    };
    told.send(db, guild, lang).await;
}

fn differences(lang: Lang, before: &RoleState, after: &RoleState) -> String {
    let changed = |name: &str, old: &str, new: &str| {
        let name = format!("y5_advancedLogs_{name}_change");
        said_with(lang, &name, &[("before", old), ("after", new)])
    };
    let mut lines = Vec::new();
    if before.name != after.name {
        lines.push(changed("name", &before.name, &after.name));
    }
    if before.color != after.color {
        lines.push(changed("color", &colour(before), &colour(after)));
    }
    let answer = |is_so: bool| yes_or_no(lang, is_so);
    if before.is_hoisted != after.is_hoisted {
        let (old, new) = (answer(before.is_hoisted), answer(after.is_hoisted));
        lines.push(changed("hoist", &old, &new));
    }
    if before.is_mentionable != after.is_mentionable {
        let (old, new) = (answer(before.is_mentionable), answer(after.is_mentionable));
        lines.push(changed("mentionable", &old, &new));
    }
    if before.permissions != after.permissions {
        let named = |bits: u64| {
            let names = permissions::names(u128::from(bits));
            if names.is_empty() {
                text(lang, "none_f")
            } else {
                let shown = names.into_iter().take(MOST_PERMISSIONS);
                shown.collect::<Vec<_>>().join(", ")
            }
        };
        let (old, new) = (before.permissions.bits(), after.permissions.bits());
        let (added, removed) = (named(new & !old), named(old & !new));
        let values = [("added", added.as_str()), ("removed", removed.as_str())];
        lines.push(said_with(
            lang,
            "y5_advancedLogs_permission_changes",
            &values,
        ));
    }
    lines.join("\n")
}

fn colour(role: &RoleState) -> String {
    format!("{:06x}", role.color)
}

fn colour_line(lang: Lang, role: &RoleState) -> String {
    said_with(lang, "y5_advancedLogs_color", &[("color", &colour(role))])
}

fn fields(lang: Lang, id: u64, role: &RoleState, details: String) -> Vec<(String, String, bool)> {
    let named = format!("<@&{id}> ({})", role.name);
    let details = cut(&details, LONGEST_VALUE);
    vec![
        (text(lang, "role"), named, false),
        (text(lang, "details"), details, false),
    ]
}
