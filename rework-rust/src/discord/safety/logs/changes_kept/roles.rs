//! A role changed.
use runique::prelude::{
    serde_json::{Value, json},
    *,
};
use twilight_model::guild::audit_log::AuditLogEventType::RoleUpdate;

use super::{
    Compared, Target,
    differences::{of_fields, of_list, only_in, permission_names},
    settings::{Family, keeps},
    write,
};
use crate::{audit_feed::who_did, structure::states::RoleState};

const FIELDS: [(&str, &str); 5] = [
    ("name", "Nom"),
    ("color", "Couleur"),
    ("hoist", "Affiché séparément"),
    ("mentionable", "Mentionnable"),
    ("position", "Position"),
];

pub async fn keep(db: &ADb, guild: u64, id: u64, before: &RoleState, after: &RoleState) {
    if !keeps(db, guild, Family::Roles, None, None).await {
        return;
    }
    let (old, new) = (described(before), described(after));
    let mut changes = of_fields(&old, &new, &FIELDS);
    let names = |role: &RoleState| -> Vec<String> {
        let names = permission_names(role.permissions).into_iter();
        names.map(str::to_string).collect()
    };
    let (had, has) = (names(before), names(after));
    let (added, removed) = (only_in(&has, &had), only_in(&had, &has));
    changes.extend(of_list("permissions", "Permissions", added, removed));
    if changes.is_empty() {
        return;
    }
    let target = Target {
        kind: "ROLE",
        id,
        name: Some(after.name.clone()),
        channel: None,
    };
    let compared = Compared {
        before: old,
        after: new,
        changes,
    };
    let by = who_did(guild, &[RoleUpdate], id).await;
    write(db, guild, "ROLE_UPDATE", target, compared, by);
}

fn described(role: &RoleState) -> Value {
    json!({
        "name": role.name,
        "color": role.color,
        "hoist": role.is_hoisted,
        "mentionable": role.is_mentionable,
        "position": role.position,
        "permissions": permission_names(role.permissions),
    })
}
