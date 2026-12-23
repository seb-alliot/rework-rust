//! Who can do what: everybody, the roles, the channels, the administrators.
use runique::prelude::{HashSet, serde_json::json};

use super::{
    reading::{DORMANT_DAYS, Read},
    report::{Category, Entity, Fix, Report, Severity, listed},
};
use crate::discord::{
    permissions::{
        self, ADMINISTRATOR, BAN_MEMBERS, KICK_MEMBERS, MANAGE_CHANNELS, MANAGE_EVENTS,
        MANAGE_EXPRESSIONS, MANAGE_GUILD, MANAGE_MESSAGES, MANAGE_ROLES, MANAGE_THREADS,
        MANAGE_WEBHOOKS, MENTION_EVERYONE, MODERATE_MEMBERS, MOVE_MEMBERS,
    },
    server::{Member, Role},
};

/// The permissions that harm in the wrong hands, their text, and whether they
/// may destroy the server.
const DANGEROUS: [(u128, &str, bool); 14] = [
    (ADMINISTRATOR, "perm_administrator", true),
    (MANAGE_GUILD, "perm_manage_guild", true),
    (MANAGE_ROLES, "perm_manage_roles", true),
    (MANAGE_CHANNELS, "perm_manage_channels", true),
    (MANAGE_WEBHOOKS, "perm_manage_webhooks", true),
    (MANAGE_EXPRESSIONS, "perm_manage_expressions", false),
    (BAN_MEMBERS, "perm_ban_members", true),
    (KICK_MEMBERS, "perm_kick_members", true),
    (MODERATE_MEMBERS, "perm_moderate_members", false),
    (MANAGE_MESSAGES, "perm_manage_messages", false),
    (MANAGE_THREADS, "perm_manage_threads", false),
    (MENTION_EVERYONE, "perm_mention_everyone", false),
    (MANAGE_EVENTS, "perm_manage_events", false),
    (MOVE_MEMBERS, "perm_move_members", false),
];

const PERMISSIONS: Category = Category::Permissions;

/// The most entities a finding about people or a long list of roles shows.
const MOST_ENTITIES: usize = 10;

/// The most names in a text, for roles, then for members and for channels.
const MOST_ROLES: usize = 6;
pub const MOST_MEMBERS: usize = 5;
const MOST_CHANNELS: usize = 4;

/// Whether the role alone could destroy the server.
fn is_critical(role: &Role) -> bool {
    DANGEROUS
        .iter()
        .any(|&(flag, _, critical)| critical && role.grants(flag))
}

fn entities<'a>(roles: impl IntoIterator<Item = &'a Role>) -> Vec<Entity> {
    roles
        .into_iter()
        .map(|role| Entity::new("role", &role.id, &role.name))
        .collect()
}

fn names<'a>(roles: &[&'a Role]) -> impl Iterator<Item = &'a str> {
    roles.iter().map(|role| role.name.as_str())
}

/// How many members hold one of the `roles`.
fn holders(read: &Read, roles: &[&Role]) -> usize {
    read.members
        .iter()
        .filter(|member| roles.iter().any(|role| member.has_role(&role.id)))
        .count()
}

pub fn check(read: &Read, report: &mut Report) {
    check_everyone(read, report);
    check_admin_roles(read, report);
    check_mentionable(read, report);
    check_unused(read, report);
    check_channels(read, report);
    check_bot_place(read, report);
    check_admins(read, report);
}

fn check_everyone(read: &Read, report: &mut Report) {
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

fn check_admin_roles(read: &Read, report: &mut Report) {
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
fn check_mentionable(read: &Read, report: &mut Report) {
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
fn check_unused(read: &Read, report: &mut Report) {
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

/// The channels that give everybody a dangerous permission.
fn check_channels(read: &Read, report: &mut Report) {
    // Each channel, and what it gives.
    let leaks: Vec<(Entity, String)> = read
        .server
        .channels
        .iter()
        .filter_map(|channel| {
            let (allowed, _) = channel.rule_of(read.server.id());
            let given: Vec<String> = DANGEROUS
                .iter()
                .filter(|&&(flag, _, critical)| critical && permissions::include(allowed, flag))
                .map(|(_, name, _)| report.say(name))
                .collect();
            if given.is_empty() {
                return None;
            }
            let given = given.join(", ");
            let line = format!("#{} ({given})", channel.name);
            let mut entity = Entity::new("channel", &channel.id, &channel.name);
            entity.detail = Some(given);
            Some((entity, line))
        })
        .collect();
    let id = "permissions.channel_overwrites";
    if leaks.is_empty() {
        let detail = report.say("overwrites_ok_detail");
        report.approve(PERMISSIONS, id, report.say("overwrites_ok_title"), detail);
        return;
    }
    let lines = listed(leaks.iter().map(|(_, line)| line.as_str()), MOST_CHANNELS);
    let count = leaks.len().to_string();
    let found: Vec<Entity> = leaks.into_iter().map(|(entity, _)| entity).collect();
    report
        .flag(
            (PERMISSIONS, id),
            Severity::Critical,
            12,
            "overwrites",
            &[("count", &count), ("names", &lines)],
        )
        .entities = Some(found);
}

/// The roles above the bot's: it can do nothing to those who hold them.
fn check_bot_place(read: &Read, report: &mut Report) {
    let server = &read.server;
    let Some(bot) = read.bot() else {
        return;
    };
    let place = server
        .roles_of(bot)
        .map(|role| role.position)
        .max()
        .unwrap_or_default();
    let above: Vec<&Role> = server
        .roles
        .iter()
        .filter(|role| role.position > place && !server.is_everyone(role) && !role.managed)
        .collect();
    let id = "permissions.bot_hierarchy";
    if above.len() <= 5 {
        let detail = report.say("hierarchy_ok_detail");
        report.approve(PERMISSIONS, id, report.say("hierarchy_ok_title"), detail);
        return;
    }
    let unreachable = holders(read, &above);
    let (severity, weight) = if unreachable > 0 {
        (Severity::Warning, 6)
    } else {
        (Severity::Info, 2)
    };
    let count = above.len().to_string();
    let found = entities(above.into_iter().take(MOST_ENTITIES));
    report
        .flag(
            (PERMISSIONS, id),
            severity,
            weight,
            "hierarchy",
            &[("count", &count), ("members", &unreachable.to_string())],
        )
        .entities = Some(found);
}

/// The people who administer the server: those out of the staff, and those who
/// don't come any more.
fn check_admins(read: &Read, report: &mut Report) {
    if read.admins().next().is_none() {
        return;
    }
    let others = || {
        read.admins()
            .filter(move |admin| !read.server.is_owner(admin))
    };

    let staff_roles: Vec<&str> = read
        .settings
        .iter()
        .flat_map(|settings| {
            [
                &settings.moderator_role_id,
                &settings.base_staff_role_id,
                &settings.test_staff_role_id,
            ]
        })
        .filter_map(|role| role.as_deref())
        .filter(|role| !role.is_empty())
        .collect();
    if !staff_roles.is_empty() {
        let unknown: Vec<&Member> = others()
            .filter(|admin| !staff_roles.iter().any(|role| admin.has_role(role)))
            .collect();
        let id = "permissions.admins_outside_staff";
        flag_members(report, id, "outside_staff", &unknown);
    }

    let id = "permissions.dormant_admins";
    let Some(dormant) = &read.dormant else {
        report.skip("skip_dormant");
        return;
    };
    let dormant: Vec<&Member> = others()
        .filter(|admin| dormant.contains(admin.id()))
        .collect();
    if dormant.is_empty() {
        let detail = report.say("dormant_ok_detail");
        report.approve(PERMISSIONS, id, report.say("dormant_ok_title"), detail);
    } else {
        flag_members(report, id, "dormant", &dormant);
    }
}

/// Says nothing without members.
fn flag_members(report: &mut Report, id: &str, texts: &str, members: &[&Member]) {
    if members.is_empty() {
        return;
    }
    let names = members.iter().map(|member| member.user.username.as_str());
    report
        .flag(
            (PERMISSIONS, id),
            Severity::Warning,
            6,
            texts,
            &[
                ("count", &members.len().to_string()),
                ("days", &DORMANT_DAYS.to_string()),
                ("names", &listed(names, MOST_MEMBERS)),
            ],
        )
        .entities = Some(
        members
            .iter()
            .take(MOST_ENTITIES)
            .map(|member| Entity::new("member", member.id(), &member.user.username))
            .collect(),
    );
}
