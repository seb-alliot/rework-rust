//! The channels, the place of the bot and the administrators.
use super::{DANGEROUS, MOST_ENTITIES, PERMISSIONS, entities, holders};
use crate::security_audit::{
    reading::{DORMANT_DAYS, Read},
    report::{Entity, Report, Severity, listed},
};
use base_discord::{
    rights::permissions,
    server_content::server::{Member, Role},
};

pub const MOST_MEMBERS: usize = 5;

const MOST_CHANNELS: usize = 4;

/// The channels that give everybody a dangerous permission.
pub(super) fn check_channels(read: &Read, report: &mut Report) {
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
pub(super) fn check_bot_place(read: &Read, report: &mut Report) {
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
pub(super) fn check_admins(read: &Read, report: &mut Report) {
    // None is known without all the members.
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
fn flag_members(report: &mut Report, id: &'static str, texts: &str, members: &[&Member]) {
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
