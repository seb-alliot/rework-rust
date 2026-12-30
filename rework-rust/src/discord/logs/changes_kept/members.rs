//! A member changed on the server: their name, their picture, their roles, an exclusion.
use runique::{
    chrono::DateTime,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};
use twilight_model::guild::audit_log::AuditLogEventType::{MemberRoleUpdate, MemberUpdate};

use super::{
    Compared, Target,
    differences::{name_in, of_fields, of_list},
    settings::{Family, keeps},
    write,
};
use crate::{
    audit_feed::who_did,
    structure::{
        known::role_names,
        states::{MemberState, missing_from},
    },
};
use base_discord_people::identities::{IMAGES, image_format};
use base_writing::format::iso_date;

const FIELDS: [(&str, &str); 4] = [
    ("nickname", "Surnom"),
    ("avatarUrl", "Avatar de serveur"),
    ("timeoutUntil", "Exclusion temporaire jusqu'à"),
    ("pending", "En attente de l'écran d'accueil"),
];

pub async fn keep(
    db: &ADb,
    guild: u64,
    (id, tag): (u64, &str),
    before: &MemberState,
    after: &MemberState,
) {
    if !keeps(db, guild, Family::Members, None, Some(id)).await {
        return;
    }
    // Discord counts the role everybody has among theirs, under the number of the server.
    let roles = before.roles.iter().chain(&after.roles).copied();
    let roles: HashSet<u64> = roles.chain([guild]).collect();
    let names = role_names(guild, &roles).await;
    let old = described((guild, id), before, &names);
    let new = described((guild, id), after, &names);
    let mut changes = of_fields(&old, &new, &FIELDS);

    let named =
        |ids: Vec<u64>| -> Vec<String> { ids.into_iter().map(|id| name_in(&names, id)).collect() };
    let added = named(missing_from(&before.roles, &after.roles));
    let removed = named(missing_from(&after.roles, &before.roles));
    let roles = of_list("roles", "Rôles", added, removed);
    // Discord writes the two under different entries.
    let kinds = if roles.is_some() {
        &[MemberRoleUpdate]
    } else {
        &[MemberUpdate]
    };
    changes.extend(roles);
    if changes.is_empty() {
        return;
    }
    let target = Target {
        kind: "MEMBER",
        id,
        name: Some(tag.to_string()),
        channel: None,
    };
    let compared = Compared {
        before: old,
        after: new,
        changes,
    };
    let by = who_did(guild, kinds, id).await;
    write(db, guild, "MEMBER_UPDATE", target, compared, by);
}

fn described((guild, id): (u64, u64), member: &MemberState, names: &HashMap<u64, String>) -> Value {
    let picture = member.avatar.map(|hash| {
        let hash = hash.to_string();
        let kind = image_format(&hash);
        format!("{IMAGES}/guilds/{guild}/users/{id}/avatars/{hash}.{kind}")
    });
    let until = member.silenced_until.and_then(|until| {
        let until = DateTime::from_timestamp_micros(until.as_micros())?;
        Some(iso_date(&until.naive_utc()))
    });
    let roles = member.roles.iter().copied().chain([guild]);
    let roles = roles.map(|id| json!({ "id": id.to_string(), "name": name_in(names, id) }));
    json!({
        "nickname": member.nick,
        "avatarUrl": picture,
        "timeoutUntil": until,
        "pending": member.is_pending,
        "roles": roles.collect::<Vec<Value>>(),
    })
}
