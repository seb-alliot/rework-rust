//! An administrator permission given by hand, and taking it back.
use runique::{aliases::ADb, prelude::Arc, translation::Lang};
use twilight_model::guild::{
    Permissions,
    audit_log::{AffectedRole, AuditLogChange, AuditLogEntry, AuditLogEventType},
};

use super::{
    insisting::insisting,
    notices::{self, Undone},
    settings::Settings,
    trust::{Trust, trust_in},
};
use crate::refused;
use base_discord::{
    DiscordError,
    members::roles,
    rights::permissions::ADMINISTRATOR,
    server_content::{
        role_changes::{self, RoleSettings},
        server::{self, Role, Server},
    },
};
use discord_shared::failures::Failed;
use guild_core::language;
use guild_moderation::bot_texts::said;

pub enum Grant {
    /// A role made with it.
    NewRole { role_id: String },
    /// A role that didn't have it, with what it had.
    Role { role_id: String, had: Permissions },
    /// Roles given to a member, whether they hold it or not.
    ToMember {
        user_id: String,
        roles: Vec<AffectedRole>,
    },
}

/// What the entry may have given; `None` when it is something else.
pub fn made_by(entry: &AuditLogEntry) -> Option<Grant> {
    let target_id = entry.target_id?.to_string();
    let permissions = || {
        entry.changes.iter().find_map(|change| match change {
            AuditLogChange::Permissions { new, old } => {
                let none = Permissions::empty();
                Some((new.unwrap_or(none), old.unwrap_or(none)))
            }
            _ => None,
        })
    };
    let is_admin = |permissions: Permissions| permissions.contains(Permissions::ADMINISTRATOR);
    match entry.action_type {
        AuditLogEventType::RoleCreate => {
            let (new, _) = permissions()?;
            is_admin(new).then_some(Grant::NewRole { role_id: target_id })
        }
        AuditLogEventType::RoleUpdate => {
            let (new, had) = permissions()?;
            (is_admin(new) && !is_admin(had)).then_some(Grant::Role {
                role_id: target_id,
                had,
            })
        }
        AuditLogEventType::MemberRoleUpdate => {
            let added = entry.changes.iter().filter_map(|change| match change {
                AuditLogChange::RoleAdded { new, .. } => Some(new.iter().cloned()),
                _ => None,
            });
            let roles: Vec<AffectedRole> = added.flatten().collect();
            (!roles.is_empty()).then_some(Grant::ToMember {
                user_id: target_id,
                roles,
            })
        }
        _ => None,
    }
}

/// Takes back what `actor_id` gave, unless they are trusted, and tells of it. When Discord
/// doesn't say whether they are, it is taken back all the same.
pub async fn undo(
    db: &ADb,
    guild_id: &str,
    settings: &Settings,
    actor_id: &str,
    mut grant: Grant,
) -> Result<(), Failed> {
    let server = server_for(guild_id, &grant).await.map_err(refused)?;
    let Some(server) = (*server).as_ref() else {
        return Ok(());
    };
    if let Grant::ToMember { roles, .. } = &mut grant {
        roles.retain(|role| {
            let role = role_of(server, &role.id.to_string());
            role.is_some_and(|role| role.grants(ADMINISTRATOR))
        });
        if roles.is_empty() {
            return Ok(());
        }
    }
    if trust_in(server, settings, actor_id).await == Trust::Given {
        return Ok(());
    }
    let lang = language::spoken_on(db, guild_id).await;
    let undone = match grant {
        Grant::NewRole { role_id } => remove_role(server, &role_id, lang).await,
        Grant::Role { role_id, had } => restore_role(server, &role_id, had, lang).await,
        Grant::ToMember { user_id, roles } => take_roles(guild_id, &user_id, roles, lang).await,
    };
    if let Some(undone) = undone {
        notices::tell(db, server, settings, lang, actor_id, undone).await;
    }
    Ok(())
}

/// The server as it is now for a role that has just changed. For the roles given to a
/// member, which happens all the time, as it was a moment ago when it knows them.
async fn server_for(guild_id: &str, grant: &Grant) -> Result<Arc<Option<Server>>, DiscordError> {
    if let Grant::ToMember { roles, .. } = grant {
        let kept = insisting(|| server::server(guild_id)).await?;
        let knows_all = (*kept).as_ref().is_none_or(|server| {
            let mut ids = roles.iter().map(|role| role.id.to_string());
            ids.all(|id| role_of(server, &id).is_some())
        });
        if knows_all {
            return Ok(kept);
        }
    }
    let asked = insisting(|| server::ask_server(guild_id)).await?;
    Ok(Arc::new(asked))
}

fn role_of<'a>(server: &'a Server, role_id: &str) -> Option<&'a Role> {
    server.roles.iter().find(|role| role.id == role_id)
}

/// `None` when nothing is left to undo.
fn settled(done: Result<(), DiscordError>, title: &'static str, details: String) -> Option<Undone> {
    if matches!(done, Err(DiscordError::Refused(404))) {
        return None;
    }
    let failure = done.err();
    Some(Undone {
        title,
        details,
        failure,
    })
}

fn details_of(role: &Role, lang: Lang) -> String {
    let values = [("name", role.name.as_str()), ("roleId", role.id.as_str())];
    said(lang, "y1_adminlock_details_role", &values)
}

async fn remove_role(server: &Server, role_id: &str, lang: Lang) -> Option<Undone> {
    let role = role_of(server, role_id)?;
    let reason = said(lang, "y1_adminlock_reason_role_created", &[]);
    let done = insisting(|| role_changes::remove(server.id(), role_id, &reason)).await;
    settled(
        done,
        "y1_adminlock_role_created_title",
        details_of(role, lang),
    )
}

async fn restore_role(
    server: &Server,
    role_id: &str,
    had: Permissions,
    lang: Lang,
) -> Option<Undone> {
    let role = role_of(server, role_id)?;
    let reason = said(lang, "y1_adminlock_reason_restore", &[]);
    // The entry was read without the permissions newer than this library: they stay as
    // they are.
    let known = u128::from(Permissions::all().bits());
    let settings = RoleSettings {
        permissions: Some(u128::from(had.bits()) | (role.permissions() & !known)),
        ..RoleSettings::default()
    };
    let edit = || role_changes::edit(server.id(), role_id, &settings, &reason);
    settled(
        insisting(edit).await,
        "y1_adminlock_role_updated_title",
        details_of(role, lang),
    )
}

async fn take_roles(
    guild_id: &str,
    user_id: &str,
    given: Vec<AffectedRole>,
    lang: Lang,
) -> Option<Undone> {
    let reason = said(lang, "y1_adminlock_reason_member_grant", &[]);
    let (mut names, mut failure) = (Vec::new(), None);
    for role in given {
        let role_id = role.id.to_string();
        match insisting(|| roles::take(guild_id, user_id, &role_id, &reason)).await {
            // The member left, or the role is gone.
            Err(DiscordError::Refused(404)) => continue,
            Err(error) => failure = Some(error),
            Ok(()) => {}
        }
        names.push(role.name);
    }
    if names.is_empty() {
        return None;
    }
    let names = names.join(", ");
    let values = [("userId", user_id), ("roles", names.as_str())];
    Some(Undone {
        title: "y1_adminlock_member_grant_title",
        details: said(lang, "y1_adminlock_details_member", &values),
        failure,
    })
}
