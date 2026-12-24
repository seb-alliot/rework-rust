//! What the roles give.
use runique::prelude::{HashSet, serde_json::json};

use super::{DANGEROUS, MOST_ROLES, PERMISSIONS, entities, holders, is_critical, names};
use crate::security_audit::{
    reading::Read,
    report::{Fix, Report, Severity, listed},
};
use base::discord::{
    rights::permissions::{ADMINISTRATOR, MANAGE_ROLES},
    server_content::server::{Member, Role},
};

pub(super) fn check_everyone(read: &Read, report: &mut Report) {
    let id = "permissions.everyone_dangerous";
    let given: Vec<(u128, &str, bool)> = read
        .server
        .roles
        .iter()
        .find(|role| read.server.is_everyone(role))
        .map(|everyone| {
            DANGEROUS
                .into_iter()
                .filter(|&(flag, ..)| everyone.grants(flag))
                .collect()
        })
        .unwrap_or_default();
    if given.is_empty() {
        let detail = report.say("everyone_ok_detail");
        report.approve(PERMISSIONS, id, report.say("everyone_ok_title"), detail);
        return;
    }
    let labels: Vec<String> = given.iter().map(|(_, name, _)| report.say(name)).collect();
    let bold: Vec<String> = labels.iter().map(|label| format!("**{label}**")).collect();
    let (severity, weight) = if given.iter().any(|&(.., critical)| critical) {
        (Severity::Critical, 18)
    } else {
        (Severity::Warning, 6)
    };
    let fix = Fix {
        action: "strip_everyone_permissions",
        label: report.say("everyone_fix"),
        payload: Some(json!({ "permissions": labels })),
        risky: Some(true),
    };
    report
        .flag(
            (PERMISSIONS, id),
            severity,
            weight,
            "everyone",
            &[("permissions", &bold.join(", "))],
        )
        .fix = Some(fix);
}

pub(super) fn check_admin_roles(read: &Read, report: &mut Report) {
    let server = &read.server;
    let admin_roles: Vec<&Role> = server
        .roles
        .iter()
        .filter(|role| role.grants(ADMINISTRATOR) && !role.managed && !server.is_everyone(role))
        .collect();
    let count = admin_roles.len().to_string();
    let holders = holders(read, &admin_roles).to_string();
    let values: [(&str, &str); 2] = [("count", &count), ("holders", &holders)];
    let id = "permissions.admin_roles";
    if admin_roles.len() > 3 {
        report
            .flag(
                (PERMISSIONS, id),
                Severity::Warning,
                8,
                "admin_roles",
                &values,
            )
            .entities = Some(entities(admin_roles));
    } else {
        let detail = report.say_with("admin_roles_ok_detail", &values);
        report.approve(PERMISSIONS, id, report.say("admin_roles_ok_title"), detail);
    }
}

/// The powerful roles everybody may mention.
pub(super) fn check_mentionable(read: &Read, report: &mut Report) {
    let server = &read.server;
    let roles: Vec<&Role> = server
        .roles
        .iter()
        .filter(|role| role.mentionable && !server.is_everyone(role) && is_critical(role))
        .collect();
    if roles.is_empty() {
        return;
    }
    // Only what the bot can change is offered: a role above its own would
    // make the fix fail.
    let (editable, out_of_reach): (Vec<&Role>, Vec<&Role>) =
        roles.iter().copied().partition(|role| can_edit(read, role));
    let note = if out_of_reach.is_empty() {
        String::new()
    } else {
        report.say_with(
            "reach_note",
            &[("names", &listed(names(&out_of_reach), MOST_ROLES))],
        )
    };
    let fix = (!editable.is_empty()).then(|| {
        let ids: Vec<&str> = editable.iter().map(|role| role.id.as_str()).collect();
        Fix {
            action: "unmention_roles",
            label: report.say("mentionable_fix"),
            payload: Some(json!({ "roleIds": ids })),
            risky: None,
        }
    });
    let finding = report.flag(
        (PERMISSIONS, "permissions.mentionable_privileged"),
        Severity::Warning,
        4,
        "mentionable",
        &[
            ("names", &listed(names(&roles), MOST_ROLES)),
            ("note", &note),
        ],
    );
    finding.entities = Some(entities(roles));
    finding.fix = fix;
}

/// Whether the bot may change the role: Discord only lets it touch those under
/// its highest one. At the same height, the oldest is above.
fn can_edit(read: &Read, role: &Role) -> bool {
    let Some(bot) = read.bot() else {
        return false;
    };
    let place = |role: &Role| {
        let age = role.id.parse::<u64>().unwrap_or(u64::MAX);
        (role.position, std::cmp::Reverse(age))
    };
    let highest = read.server.roles_of(bot).map(place).max();
    !role.managed
        && read.server.grants(bot, MANAGE_ROLES)
        && highest.is_some_and(|highest| highest > place(role))
}

/// A powerful role nobody holds: giving it often goes unnoticed.
pub(super) fn check_unused(read: &Read, report: &mut Report) {
    let held: HashSet<&str> = read.members.iter().flat_map(Member::role_ids).collect();
    let roles: Vec<&Role> = read
        .server
        .roles
        .iter()
        .filter(|role| {
            !role.managed
                && !read.server.is_everyone(role)
                && !held.contains(role.id.as_str())
                && is_critical(role)
        })
        .collect();
    if !roles.is_empty() {
        let names_line = listed(names(&roles), MOST_ROLES);
        let found = entities(roles);
        report
            .flag(
                (PERMISSIONS, "permissions.orphan_privileged_roles"),
                Severity::Info,
                3,
                "orphan",
                &[("names", &names_line)],
            )
            .entities = Some(found);
    }
}
