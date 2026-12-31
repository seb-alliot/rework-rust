//! A channel changed, or who may do what in it.
use runique::prelude::{
    serde_json::{Value, json},
    *,
};
use twilight_model::{
    channel::permission_overwrite::{PermissionOverwrite, PermissionOverwriteType},
    guild::audit_log::AuditLogEventType::{
        self, ChannelOverwriteCreate, ChannelOverwriteDelete, ChannelOverwriteUpdate, ChannelUpdate,
    },
};

use super::{
    Compared, Target,
    differences::{name_in, of_fields, of_rules, permission_names},
    settings::{Family, keeps},
    write,
};
use crate::{
    audit_feed::who_did,
    known_names,
    structure::{known::role_names, states::ChannelState},
};
use base_redis::member_directory;

const FIELDS: [(&str, &str); 7] = [
    ("name", "Nom"),
    ("topic", "Sujet"),
    ("nsfw", "NSFW"),
    ("rateLimitPerUser", "Mode lent (s)"),
    ("parentName", "Catégorie"),
    ("bitrate", "Débit binaire"),
    ("userLimit", "Limite d'utilisateurs"),
];
const ITSELF: &[AuditLogEventType] = &[ChannelUpdate];
const RULES: &[AuditLogEventType] = &[
    ChannelOverwriteCreate,
    ChannelOverwriteUpdate,
    ChannelOverwriteDelete,
];

pub async fn keep(
    engine: &AEngine,
    guild: u64,
    id: u64,
    before: &ChannelState,
    after: &ChannelState,
) {
    let db = &engine.db;
    if !keeps(db, guild, Family::Channels, Some(id), None).await {
        return;
    }
    let names = names_in_rules(engine, guild, &[before, after]).await;
    let old = described(guild, before, &names).await;
    let new = described(guild, after, &names).await;
    let mut changes = of_fields(&old, &new, &FIELDS);
    let is_rules_only = changes.is_empty();
    changes.extend(of_rules(&before.overwrites, &after.overwrites, &names));
    if changes.is_empty() {
        return;
    }
    let (event, kinds) = if is_rules_only {
        ("CHANNEL_PERMISSIONS_UPDATE", RULES)
    } else {
        ("CHANNEL_UPDATE", ITSELF)
    };
    let target = Target {
        kind: "CHANNEL",
        id,
        name: Some(after.name.clone()),
        channel: Some((id, Some(after.name.clone()))),
    };
    let compared = Compared {
        before: old,
        after: new,
        changes,
    };
    let by = who_did(guild, kinds, id).await;
    write(db, guild, event, target, compared, by);
}

/// The names of the roles and of the members the rules are about.
async fn names_in_rules(
    engine: &AEngine,
    guild: u64,
    states: &[&ChannelState],
) -> HashMap<u64, String> {
    let rules = states.iter().flat_map(|state| &state.overwrites);
    let (members, roles): (Vec<&PermissionOverwrite>, Vec<&PermissionOverwrite>) =
        rules.partition(|rule| rule.kind == PermissionOverwriteType::Member);
    let roles: HashSet<u64> = roles.iter().map(|rule| rule.id.get()).collect();
    let members: HashSet<String> = members.iter().map(|rule| rule.id.to_string()).collect();
    let members: Vec<&str> = members.iter().map(String::as_str).collect();
    let guild_id = guild.to_string();
    let (mut names, members) = tokio::join!(
        role_names(guild, &roles),
        member_directory::members(engine, &guild_id, &members),
    );
    let members = members.into_iter();
    names.extend(members.filter_map(|(id, member)| Some((id.parse().ok()?, member.username))));
    names
}

async fn described(guild: u64, channel: &ChannelState, names: &HashMap<u64, String>) -> Value {
    let parent = match channel.parent {
        Some(parent) => known_names::of_channel(guild, parent).await,
        None => None,
    };
    let rules = channel.overwrites.iter().map(|rule| {
        let is_member = rule.kind == PermissionOverwriteType::Member;
        json!({
            "id": rule.id.to_string(),
            "type": if is_member { "member" } else { "role" },
            "name": name_in(names, rule.id.get()),
            "allow": permission_names(rule.allow),
            "deny": permission_names(rule.deny),
        })
    });
    json!({
        "name": channel.name,
        "topic": channel.topic,
        "nsfw": channel.nsfw,
        "rateLimitPerUser": channel.slow_mode,
        "parentName": parent.map(|parent| parent.name),
        "bitrate": channel.bitrate,
        "userLimit": channel.user_limit,
        "overwrites": rules.collect::<Vec<Value>>(),
    })
}
