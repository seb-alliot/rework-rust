//! What something was, when it was never heard of: what it is now, without the changes its
//! entry in the audit log tells. discord.js had it in its cache.
use twilight_model::{
    channel::permission_overwrite::{PermissionOverwrite, PermissionOverwriteType},
    guild::{
        Permissions,
        audit_log::{
            AffectedRole, AuditLogChange,
            AuditLogEventType::{
                self, ChannelOverwriteCreate, ChannelOverwriteDelete, ChannelOverwriteUpdate,
                ChannelUpdate, MemberRoleUpdate, MemberUpdate, RoleDelete, RoleUpdate,
            },
        },
    },
    id::Id,
};

use super::states::{ChannelState, MemberState, RoleState};
use crate::audit_feed::{Noted, entry_about};

const OF_CHANNELS: &[AuditLogEventType] = &[
    ChannelUpdate,
    ChannelOverwriteCreate,
    ChannelOverwriteUpdate,
    ChannelOverwriteDelete,
];
const OF_MEMBERS: &[AuditLogEventType] = &[MemberRoleUpdate, MemberUpdate];

pub async fn channel(guild: u64, id: u64, now: &ChannelState) -> Option<ChannelState> {
    let entry = entry_about(guild, OF_CHANNELS, id).await?;
    let mut was = now.clone();
    if entry.kind != ChannelUpdate {
        undo_overwrite(&entry, &mut was.overwrites);
        return Some(was);
    }
    for change in &entry.changes {
        match change {
            AuditLogChange::Name { old: Some(old), .. } => was.name.clone_from(old),
            AuditLogChange::Topic { old, .. } => {
                was.topic = old.clone().filter(|topic| !topic.is_empty());
            }
            AuditLogChange::Nsfw { old: Some(old), .. } => was.nsfw = Some(*old),
            AuditLogChange::RateLimitPerUser { old: Some(old), .. } => was.slow_mode = Some(*old),
            AuditLogChange::Bitrate { old: Some(old), .. } => was.bitrate = Some(*old),
            AuditLogChange::UserLimit { old: Some(old), .. } => was.user_limit = Some(*old),
            _ => {}
        }
    }
    Some(was)
}

fn undo_overwrite(entry: &Noted, overwrites: &mut Vec<PermissionOverwrite>) {
    let Some((id, is_role)) = entry.overwrite else {
        return;
    };
    let place = overwrites.iter().position(|rule| rule.id.get() == id);
    if entry.kind == ChannelOverwriteCreate {
        if let Some(place) = place {
            overwrites.remove(place);
        }
        return;
    }
    let mut rule = match place {
        Some(place) => overwrites.remove(place),
        None => PermissionOverwrite {
            allow: Permissions::empty(),
            deny: Permissions::empty(),
            id: Id::new(id),
            kind: if is_role {
                PermissionOverwriteType::Role
            } else {
                PermissionOverwriteType::Member
            },
        },
    };
    for change in &entry.changes {
        match change {
            AuditLogChange::Allow { old: Some(old), .. } => rule.allow = *old,
            AuditLogChange::Deny { old: Some(old), .. } => rule.deny = *old,
            _ => {}
        }
    }
    overwrites.push(rule);
}

pub async fn role(guild: u64, id: u64, now: &RoleState) -> Option<RoleState> {
    let entry = entry_about(guild, &[RoleUpdate], id).await?;
    let mut was = now.clone();
    undo_role(&entry, &mut was);
    Some(was)
}

/// A role that is gone: Discord only says its number.
pub async fn gone_role(guild: u64, id: u64) -> Option<RoleState> {
    let entry = entry_about(guild, &[RoleDelete], id).await?;
    let mut was = RoleState {
        name: String::new(),
        color: 0,
        is_hoisted: false,
        is_mentionable: false,
        position: 0,
        permissions: Permissions::empty(),
    };
    undo_role(&entry, &mut was);
    (!was.name.is_empty()).then_some(was)
}

fn undo_role(entry: &Noted, was: &mut RoleState) {
    for change in &entry.changes {
        match change {
            AuditLogChange::Name { old: Some(old), .. } => was.name.clone_from(old),
            AuditLogChange::Color { old: Some(old), .. } => was.color = *old,
            AuditLogChange::Hoist { old: Some(old), .. } => was.is_hoisted = *old,
            AuditLogChange::Mentionable { old: Some(old), .. } => was.is_mentionable = *old,
            AuditLogChange::Permissions { old: Some(old), .. } => was.permissions = *old,
            AuditLogChange::Position { old: Some(old), .. } => {
                was.position = i64::try_from(*old).unwrap_or(was.position);
            }
            _ => {}
        }
    }
}

pub async fn member(guild: u64, id: u64, now: &MemberState) -> Option<MemberState> {
    let entry = entry_about(guild, OF_MEMBERS, id).await?;
    let mut was = now.clone();
    let ids =
        |roles: &[AffectedRole]| -> Vec<u64> { roles.iter().map(|role| role.id.get()).collect() };
    for change in &entry.changes {
        match change {
            AuditLogChange::RoleAdded { new, .. } => {
                let added = ids(new);
                was.roles.retain(|role| !added.contains(role));
            }
            AuditLogChange::RoleRemoved { new, .. } => {
                was.roles.extend(ids(new));
                was.roles.sort_unstable();
                was.roles.dedup();
            }
            AuditLogChange::Nick { old, .. } => was.nick.clone_from(old),
            AuditLogChange::CommunicationDisabledUntil { old, .. } => was.silenced_until = *old,
            _ => {}
        }
    }
    Some(was)
}
